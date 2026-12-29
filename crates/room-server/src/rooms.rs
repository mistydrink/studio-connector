use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use studio_connector::people::Place;
use studio_connector::protocol::{Ask, Hello, Tell, Welcome, random_text};
use studio_connector::room::{Room, RoomStore, now};
use tokio::sync::{broadcast, watch};

const MOST_ROOMS: usize = 10_000;
const LARGEST_ROOM: usize = 2 * 1024 * 1024;
const KEPT_ANSWERS: usize = 200;
const LONGEST_DETAIL: usize = 500;

/// Who may enter a room. Only hashes of the keys are kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Guests {
    code: String,
    keys: HashMap<String, String>,
}

pub struct Live {
    id: String,
    store: RoomStore,
    place: Place,
    changed: watch::Sender<Arc<str>>,
    activity: broadcast::Sender<Arc<str>>,
    /// Answers already given, so an ask that arrives again after a reconnect isn't done twice.
    given: Mutex<VecDeque<(String, String, String)>>,
    /// Keeps changes and the pictures sent of them in the same order.
    order: Mutex<()>,
}

pub struct Seat {
    pub room: Arc<Live>,
    pub name: String,
    key: String,
}

#[derive(Default)]
struct Registry {
    rooms: HashMap<String, (Arc<Live>, Guests)>,
}

pub struct Rooms {
    dir: PathBuf,
    registry: Mutex<Registry>,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn hash(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn new_code() -> String {
    let text = random_text(12);
    format!("{}-{}-{}", &text[..4], &text[4..8], &text[8..])
}

fn plain(code: &str) -> String {
    let letters = code.chars().filter(char::is_ascii_alphanumeric);
    letters.map(|c| c.to_ascii_uppercase()).collect()
}

fn picture(room: Room) -> Result<String> {
    Ok(serde_json::to_string(&Tell::Room {
        now: now(),
        room: Box::new(room),
    })?)
}

impl Live {
    fn new(id: String, store: RoomStore, place: Place) -> Self {
        Self {
            id,
            store,
            place,
            changed: watch::Sender::new("".into()),
            activity: broadcast::Sender::new(256),
            given: Mutex::default(),
            order: Mutex::default(),
        }
    }

    pub fn changes(&self) -> watch::Receiver<Arc<str>> {
        self.changed.subscribe()
    }

    pub fn activity(&self) -> broadcast::Receiver<Arc<str>> {
        self.activity.subscribe()
    }

    pub fn picture(&self) -> Result<String> {
        picture(self.store.read()?)
    }

    fn change(&self, change: impl FnOnce(&mut Room) -> Result<Value>) -> Result<Value> {
        let _order = lock(&self.order);
        let (answer, room) = self.store.update(|room| {
            let answer = change(room)?;
            if serde_json::to_vec(room)?.len() > LARGEST_ROOM {
                bail!("the room is full, it can't hold more text");
            }
            Ok((answer, room.clone()))
        })?;
        self.changed.send_replace(picture(room)?.into());
        Ok(answer)
    }

    pub fn log(&self, person: &str, entry: Value) {
        let word = |key: &str| -> String {
            let text = entry[key].as_str().unwrap_or("");
            text.chars().take(LONGEST_DETAIL).collect()
        };
        let entry = json!({
            "time": now(), "person": person, "agent": word("agent"), "tool": word("tool"),
            "outcome": word("outcome"), "detail": word("detail"),
        });
        if let Err(error) = self.store.write_log(&entry) {
            eprintln!("room {}: could not write the log: {error:#}", self.id);
        }
        if let Ok(text) = serde_json::to_string(&Tell::Activity { entry }) {
            let _ = self.activity.send(text.into());
        }
    }
}

impl Rooms {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let mut registry = Registry::default();
        for entry in fs::read_dir(dir)? {
            let folder = entry?.path();
            let guests = folder.join("guests.json");
            if !guests.exists() {
                continue;
            }
            let guests: Guests = serde_json::from_slice(&fs::read(&guests)?)
                .with_context(|| format!("{} is not valid", guests.display()))?;
            let store = RoomStore::new(&folder);
            let place = store.read()?.place;
            let place = place.with_context(|| format!("{} has no place", folder.display()))?;
            let id = folder.file_name().unwrap_or_default().to_string_lossy();
            let live = Live::new(id.to_string(), store, place);
            registry
                .rooms
                .insert(id.to_string(), (Arc::new(live), guests));
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            registry: Mutex::new(registry),
        })
    }

    pub fn enter(&self, hello: Hello) -> Result<(Seat, Welcome)> {
        let mut registry = lock(&self.registry);
        match hello {
            Hello::Resume { token } => {
                let key = hash(&token);
                let found = registry.rooms.values().find_map(|(room, guests)| {
                    let name = guests.keys.get(&key)?;
                    Some((room.clone(), name.clone()))
                });
                let (room, name) = found.context(
                    "this room is gone or you are not in it any more. Run leave, then join again with a code",
                )?;
                let welcome = Welcome {
                    name: name.clone(),
                    place: Some(room.place.clone()),
                    ..Default::default()
                };
                Ok((Seat { room, name, key }, welcome))
            }
            Hello::Create { name, place } => {
                if registry.rooms.len() >= MOST_ROOMS {
                    bail!("this server has no space for another room");
                }
                let id = random_text(16).to_lowercase();
                let folder = self.dir.join(&id);
                let live = Live::new(id.clone(), RoomStore::new(&folder), place.clone());
                let guests = Guests {
                    code: new_code(),
                    keys: HashMap::new(),
                };
                live.change(|room| {
                    room.join(&name)?;
                    room.place = Some(place);
                    Ok(Value::Null)
                })?;
                registry.rooms.insert(id.clone(), (Arc::new(live), guests));
                self.seat(&mut registry, &id, name, true)
            }
            Hello::Join { code, name } => {
                let code = plain(&code);
                let found = registry
                    .rooms
                    .iter()
                    .find(|(_, (_, guests))| plain(&guests.code) == code);
                let (id, (live, _)) = found.context("no room has that code")?;
                let id = id.clone();
                live.change(|room| room.join(&name).map(|()| Value::Null))?;
                self.seat(&mut registry, &id, name, false)
            }
        }
    }

    fn seat(
        &self,
        registry: &mut Registry,
        id: &str,
        name: String,
        with_code: bool,
    ) -> Result<(Seat, Welcome)> {
        let (room, guests) = registry.rooms.get_mut(id).context("the room is gone")?;
        let token = random_text(40);
        let key = hash(&token);
        guests.keys.insert(key.clone(), name.clone());
        self.save(id, guests)?;
        let welcome = Welcome {
            name: name.clone(),
            place: Some(room.place.clone()),
            token: Some(token),
            code: with_code.then(|| guests.code.clone()),
        };
        let room = room.clone();
        Ok((Seat { room, name, key }, welcome))
    }

    fn save(&self, id: &str, guests: &Guests) -> Result<()> {
        let file = self.dir.join(id).join("guests.json");
        let draft = file.with_extension("tmp");
        fs::write(&draft, serde_json::to_vec_pretty(guests)?)?;
        fs::rename(&draft, &file)?;
        Ok(())
    }

    pub fn is_seated(&self, seat: &Seat) -> bool {
        lock(&self.registry)
            .rooms
            .get(&seat.room.id)
            .is_some_and(|(_, guests)| guests.keys.contains_key(&seat.key))
    }

    pub fn answer(&self, seat: &Seat, ask: Ask) -> String {
        let id = ask.id().to_string();
        let mut given = lock(&seat.room.given);
        if let Some((_, _, answer)) = given
            .iter()
            .find(|(key, old, _)| *key == seat.key && *old == id)
        {
            return answer.clone();
        }
        let result = self.run(seat, ask).map_err(|error| format!("{error:#}"));
        let answer = Tell::Answer {
            id: id.clone(),
            result,
        };
        let answer = serde_json::to_string(&answer).unwrap_or_default();
        given.push_back((seat.key.clone(), id, answer.clone()));
        if given.len() > KEPT_ANSWERS {
            given.pop_front();
        }
        answer
    }

    fn run(&self, seat: &Seat, ask: Ask) -> Result<Value> {
        let live = &seat.room;
        match ask {
            Ask::Do { op, .. } if op.only_reads() => live.store.read()?.apply(op, Some(&seat.name)),
            Ask::Do { op, .. } => live.change(|room| room.apply(op, Some(&seat.name))),
            Ask::Invite { fresh, .. } => {
                self.check_host(seat)?;
                let mut registry = lock(&self.registry);
                let (_, guests) = registry
                    .rooms
                    .get_mut(&live.id)
                    .context("the room is gone")?;
                if fresh {
                    guests.code = new_code();
                    self.save(&live.id, guests)?;
                }
                Ok(guests.code.clone().into())
            }
            Ask::Remove { name, .. } => {
                let name = name.unwrap_or_else(|| seat.name.clone());
                if name != seat.name {
                    self.check_host(seat)?;
                }
                // The key goes first, so nobody is left with a key to a room they were taken out of.
                let mut registry = lock(&self.registry);
                let (_, guests) = registry
                    .rooms
                    .get_mut(&live.id)
                    .context("the room is gone")?;
                let name = guests
                    .keys
                    .values()
                    .find(|one| one.to_lowercase() == name.to_lowercase())
                    .with_context(|| format!("nobody in the room is called {name}"))?
                    .clone();
                guests.keys.retain(|_, one| *one != name);
                self.save(&live.id, guests)?;
                live.change(|room| room.leave(&name).map(|()| Value::Null))
            }
            Ask::Log { .. } => Ok(Value::Null),
        }
    }

    fn check_host(&self, seat: &Seat) -> Result<()> {
        let room = seat.room.store.read()?;
        if !room.person(&seat.name).is_some_and(|person| person.host) {
            bail!("only the host can do that");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_connector::ops::Op;

    #[test]
    fn an_ask_that_arrives_twice_is_done_once() {
        let dir = tempfile::tempdir().unwrap();
        let rooms = Rooms::open(dir.path()).unwrap();
        let place = Place {
            id: 1,
            name: "Shop".into(),
        };
        let name = "Mo".into();
        let (seat, _) = rooms.enter(Hello::Create { name, place }).unwrap();
        let ask = |id: &str| Ask::Do {
            id: id.into(),
            op: Op::Say {
                from: None,
                to: None,
                text: "hello".into(),
            },
        };
        assert_eq!(rooms.answer(&seat, ask("1")), rooms.answer(&seat, ask("1")));
        rooms.answer(&seat, ask("2"));
        assert_eq!(seat.room.store.read().unwrap().messages.len(), 2);
    }
}
