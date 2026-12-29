use crate::link::{Link, Pass};
use crate::memory::{Contract, MapEntry, Plan, PublishReport, Task, TaskState};
use crate::ops::Op;
use crate::path::InstancePath;
use crate::people::{Person, Place};
use anyhow::{Context, Result, bail};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claim {
    pub path: String,
    pub owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leased: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    pub id: u64,
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub text: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub place: Option<Place>,
    pub people: Vec<Person>,
    pub claims: Vec<Claim>,
    pub messages: Vec<Message>,
    pub seen: BTreeMap<String, u64>,
    pub read: BTreeMap<String, u64>,
    pub agents: BTreeMap<String, u64>,
    pub brief: String,
    pub rules: Vec<String>,
    pub tasks: Vec<Task>,
    pub contracts: Vec<Contract>,
    pub map: Vec<MapEntry>,
}

const KEPT_MESSAGES: usize = 500;
pub const LEASE: Duration = Duration::from_secs(120);

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

impl Room {
    pub fn is_connected(&self, agent: &str) -> bool {
        self.agents
            .get(agent)
            .is_some_and(|seen| now().saturating_sub(*seen) < LEASE.as_millis() as u64)
    }

    pub fn is_live(&self, claim: &Claim) -> bool {
        !claim.leased
            || self.is_connected(&claim.owner)
            || self.tasks.iter().any(|task| {
                task.state == TaskState::Review && claim.task.as_deref() == Some(&task.card.id)
            })
    }

    pub fn live_claims(&self) -> Vec<Claim> {
        let live = self.claims.iter().filter(|claim| self.is_live(claim));
        live.cloned().collect()
    }

    pub(crate) fn add_claim(&mut self, claim: Claim) -> Result<()> {
        let wanted = InstancePath::parse(&claim.path);
        if wanted.is_empty() {
            bail!("a claim needs a path, such as ServerScriptService.ShopServer");
        }
        let overlaps = |held: &Claim| {
            let area = InstancePath::parse(&held.path);
            held.owner != claim.owner && (area.contains(&wanted) || wanted.contains(&area))
        };
        if let Some(held) = self
            .claims
            .iter()
            .find(|held| overlaps(held) && self.is_live(held))
        {
            bail!("{} already holds {}", held.owner, held.path);
        }
        self.claims
            .retain(|held| !overlaps(held) && InstancePath::parse(&held.path) != wanted);
        self.claims.push(claim);
        Ok(())
    }

    pub(crate) fn post(&mut self, from: &str, to: Option<String>, text: &str) {
        let id = self.messages.last().map_or(1, |message| message.id + 1);
        self.messages.push(Message {
            id,
            from: from.to_string(),
            to,
            text: text.to_string(),
        });
        let old = self.messages.len().saturating_sub(KEPT_MESSAGES);
        self.messages.drain(..old);
    }

    pub(crate) fn release(&mut self, path: &str, owner: &str, person: Option<&str>) -> Result<()> {
        let wanted = InstancePath::parse(path);
        let at = self
            .claims
            .iter()
            .position(|held| held.owner == owner && InstancePath::parse(&held.path) == wanted)
            .with_context(|| format!("{owner} does not hold {path}"))?;
        if !self.may_release(&self.claims[at], person) {
            bail!("{owner} isn't your agent, so only its owner or the host can release {path}");
        }
        self.claims.remove(at);
        Ok(())
    }

    pub(crate) fn take_messages(&mut self, agent: &str) -> Vec<Message> {
        let messages = after(self, &self.seen, agent);
        if let Some(last) = self.messages.last() {
            self.seen.insert(agent.to_string(), last.id);
        }
        messages
    }

    pub(crate) fn open_updates(&mut self, agent: &str) -> Vec<Message> {
        self.open_messages(agent);
        let mut messages = after(self, &BTreeMap::new(), agent);
        messages.split_off(messages.len().saturating_sub(20))
    }
}

/// A room that is kept in a folder on this PC, or that a room server keeps for several people.
#[derive(Clone)]
pub struct RoomStore {
    dir: PathBuf,
    link: Option<Arc<Link>>,
}

impl RoomStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            link: None,
        }
    }

    /// Connects to the room server if this folder joined a room there.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self> {
        let mut store = Self::new(dir);
        if let Some(pass) = Pass::load(&store.dir)? {
            store.link = Some(Arc::new(Link::open(pass)?));
        }
        Ok(store)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn link(&self) -> Option<&Link> {
        self.link.as_deref()
    }

    pub fn place(&self) -> Option<&Place> {
        self.link().map(|link| &link.pass().place)
    }

    fn file(&self) -> PathBuf {
        self.dir.join("room.json")
    }

    fn load(&self) -> Result<Room> {
        let file = self.file();
        match fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not valid", file.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Room::default()),
            Err(error) => Err(error).with_context(|| format!("could not read {}", file.display())),
        }
    }

    /// Changes a room that is kept in a folder.
    pub fn update<T>(&self, change: impl FnOnce(&mut Room) -> Result<T>) -> Result<T> {
        if self.link.is_some() {
            bail!("the room server keeps this room");
        }
        fs::create_dir_all(&self.dir)?;
        let lock = File::create(self.dir.join("room.lock"))?;
        lock.lock()?;
        let mut room = self.load()?;
        let result = change(&mut room)?;
        let draft = self.dir.join("room.json.tmp");
        fs::write(&draft, serde_json::to_vec_pretty(&room)?)?;
        fs::rename(&draft, self.file())?;
        Ok(result)
    }

    fn run<T: DeserializeOwned>(&self, op: Op) -> Result<T> {
        let answer = match &self.link {
            Some(link) => link.call(op)?,
            None => self.update(|room| room.apply(op, None))?,
        };
        serde_json::from_value(answer).context("the room gave an answer this app can't read")
    }

    /// The room as it is now. With a room server this asks the server.
    pub fn read(&self) -> Result<Room> {
        match &self.link {
            Some(link) => {
                let mut room = self.run(Op::Read)?;
                link.adjust(&mut room);
                Ok(room)
            }
            None => self.load(),
        }
    }

    /// The room as last heard, without waiting for the room server.
    pub fn peek(&self) -> Result<Room> {
        match &self.link {
            Some(link) => link.last_room(),
            None => self.load(),
        }
    }

    pub fn renew(&self, agent: &str) -> Result<()> {
        let agent = agent.to_string();
        match &self.link {
            Some(link) => link.renew(agent),
            None => self.run::<Option<u64>>(Op::Renew { agent }).map(drop),
        }
    }

    pub fn claim(&self, path: &str, agent: &str, task: Option<String>) -> Result<()> {
        self.run(Op::Claim {
            agent: agent.into(),
            path: path.into(),
            task,
        })
    }

    pub fn release(&self, path: &str, agent: &str) -> Result<()> {
        self.run(Op::Release {
            agent: agent.into(),
            path: path.into(),
        })
    }

    pub fn say(&self, from: Option<&str>, to: Option<String>, text: &str) -> Result<()> {
        self.run(Op::Say {
            from: from.map(str::to_string),
            to,
            text: text.into(),
        })
    }

    pub fn take_messages(&self, agent: &str) -> Result<Vec<Message>> {
        let room = self.peek()?;
        let offline = self.link().is_some_and(|link| !link.is_online());
        if offline || after(&room, &room.seen, agent).is_empty() {
            return Ok(Vec::new());
        }
        self.run(Op::TakeMessages {
            agent: agent.into(),
        })
    }

    pub fn has_unread(&self, agent: &str) -> Result<bool> {
        let room = self.read()?;
        Ok(!after(&room, &room.read, agent).is_empty())
    }

    pub fn open_updates(&self, agent: &str) -> Result<Vec<Message>> {
        self.run(Op::OpenUpdates {
            agent: agent.into(),
        })
    }

    pub fn brief_agent(&self, agent: &str) -> Result<(Room, Vec<Message>, Option<String>)> {
        let (mut room, news, lost) = self.run(Op::BriefAgent {
            agent: agent.into(),
        })?;
        if let Some(link) = &self.link {
            link.adjust(&mut room);
        }
        Ok((room, news, lost))
    }

    pub fn start_task(&self, agent: &str, task: &str, words: &str) -> Result<Vec<Message>> {
        self.run(Op::StartTask {
            agent: agent.into(),
            task: task.into(),
            in_own_words: words.into(),
        })
    }

    pub fn claim_more(&self, agent: &str, path: &str) -> Result<()> {
        self.run(Op::ClaimMore {
            agent: agent.into(),
            path: path.into(),
        })
    }

    pub fn give_back(&self, agent: &str) -> Result<String> {
        self.run(Op::GiveBack {
            agent: agent.into(),
        })
    }

    pub fn publish_contract(&self, agent: &str, name: &str, text: &str) -> Result<PublishReport> {
        self.run(Op::PublishContract {
            agent: agent.into(),
            name: name.into(),
            text: text.into(),
        })
    }

    pub fn message(&self, agent: &str, to: Option<&str>, text: &str) -> Result<()> {
        self.run(Op::Message {
            agent: agent.into(),
            to: to.map(str::to_string),
            text: text.into(),
        })
    }

    pub fn save_progress(&self, agent: &str, note: &str) -> Result<()> {
        self.run(Op::SaveProgress {
            agent: agent.into(),
            note: note.into(),
        })
    }

    pub fn finish_task(
        &self,
        agent: &str,
        proof: &str,
        pieces: &[(String, String)],
    ) -> Result<String> {
        self.run(Op::FinishTask {
            agent: agent.into(),
            proof: proof.into(),
            pieces: pieces.to_vec(),
        })
    }

    pub fn note_on_map(&self, agent: &str, path: &str, class: &str) -> Result<()> {
        self.run(Op::NoteOnMap {
            agent: agent.into(),
            path: path.into(),
            class: class.into(),
        })
    }

    pub fn apply_plan(&self, plan: &Plan) -> Result<Vec<String>> {
        self.run(Op::ApplyPlan { plan: plan.clone() })
    }

    pub fn replace_map(&self, found: Vec<MapEntry>) -> Result<usize> {
        self.run(Op::ReplaceMap { found })
    }

    pub fn accept(&self, task: &str) -> Result<()> {
        self.run(Op::Accept { task: task.into() })
    }

    pub fn send_back(&self, task: &str, reason: &str, reopen: bool) -> Result<()> {
        self.run(Op::SendBack {
            task: task.into(),
            reason: reason.into(),
            reopen,
        })
    }

    pub fn answer_task(&self, task: &str, yes: bool, reason: &str) -> Result<()> {
        self.run(Op::AnswerTask {
            task: task.into(),
            yes,
            reason: reason.into(),
        })
    }

    pub fn auto_accept(&self, on: bool) -> Result<()> {
        self.run(Op::AutoAccept { on })
    }

    pub fn log(&self, agent: &str, tool: &str, outcome: &str, detail: &str) -> Result<()> {
        let entry = json!({
            "time": now(), "agent": agent, "tool": tool, "outcome": outcome, "detail": detail,
        });
        if let Some(link) = &self.link {
            link.log(entry.clone());
        }
        self.write_log(&entry)
    }

    pub fn write_log(&self, entry: &Value) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let mut line = serde_json::to_vec(entry)?;
        line.push(b'\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("activity.jsonl"))?
            .write_all(&line)?;
        Ok(())
    }
}

pub(crate) fn after(room: &Room, marks: &BTreeMap<String, u64>, agent: &str) -> Vec<Message> {
    let seen = marks.get(agent).copied().unwrap_or(0);
    room.messages
        .iter()
        .filter(|message| message.id > seen && message.from != agent)
        .filter(|message| message.to.as_deref().is_none_or(|to| to == agent))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, RoomStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = RoomStore::new(dir.path());
        (dir, store)
    }

    #[test]
    fn first_claim_wins_until_released() {
        let (_dir, store) = store();
        store.claim("StarterGui.Shop", "a", None).unwrap();
        assert!(
            store
                .claim("game.StarterGui.Shop.Window", "b", None)
                .is_err()
        );
        assert!(store.claim("StarterGui", "b", None).is_err());
        assert!(store.release("StarterGui.Shop", "b").is_err());
        store.release("StarterGui.Shop", "a").unwrap();
        store.claim("StarterGui.Shop.Window", "b", None).unwrap();
    }

    #[test]
    fn a_message_arrives_once_at_the_right_agent() {
        let (_dir, store) = store();
        store.say(Some("a"), Some("b".into()), "hello").unwrap();
        assert!(store.take_messages("a").unwrap().is_empty());
        assert!(store.take_messages("c").unwrap().is_empty());
        assert_eq!(store.take_messages("b").unwrap().len(), 1);
        assert!(store.take_messages("b").unwrap().is_empty());
    }

    #[test]
    fn updates_stay_unread_until_opened() {
        let (_dir, store) = store();
        store.say(Some("a"), None, "hello").unwrap();
        store.take_messages("b").unwrap();
        assert!(store.has_unread("b").unwrap());
        assert!(!store.has_unread("a").unwrap());
        assert_eq!(store.open_updates("b").unwrap().len(), 1);
        assert!(!store.has_unread("b").unwrap());
    }

    #[test]
    fn simultaneous_claims_give_one_winner() {
        let (_dir, store) = store();
        let winners: usize = std::thread::scope(|scope| {
            let tries: Vec<_> = (0..8)
                .map(|n| {
                    let store = &store;
                    scope.spawn(move || store.claim("Workspace.Shop", &n.to_string(), None).is_ok())
                })
                .collect();
            tries.into_iter().map(|t| t.join().unwrap() as usize).sum()
        });
        assert_eq!(winners, 1);
    }
}
