use crate::path::InstancePath;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Claim {
    pub path: String,
    pub owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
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
    pub claims: Vec<Claim>,
    pub messages: Vec<Message>,
    pub seen: BTreeMap<String, u64>,
    pub read: BTreeMap<String, u64>,
}

#[derive(Debug, Clone)]
pub struct RoomStore {
    dir: PathBuf,
}

impl RoomStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self) -> PathBuf {
        self.dir.join("room.json")
    }

    pub fn read(&self) -> Result<Room> {
        let file = self.file();
        match fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not valid", file.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Room::default()),
            Err(error) => Err(error).with_context(|| format!("could not read {}", file.display())),
        }
    }

    fn update<T>(&self, change: impl FnOnce(&mut Room) -> Result<T>) -> Result<T> {
        fs::create_dir_all(&self.dir)?;
        let lock = File::create(self.dir.join("room.lock"))?;
        lock.lock()?;
        let mut room = self.read()?;
        let result = change(&mut room)?;
        let draft = self.dir.join("room.json.tmp");
        fs::write(&draft, serde_json::to_vec_pretty(&room)?)?;
        fs::rename(&draft, self.file())?;
        Ok(result)
    }

    pub fn claim(&self, path: &str, owner: &str, task: Option<String>) -> Result<()> {
        let wanted = InstancePath::parse(path);
        if wanted.is_empty() {
            bail!("a claim needs a path, such as ServerScriptService.ShopServer");
        }
        self.update(|room| {
            for held in room.claims.iter().filter(|held| held.owner != owner) {
                let area = InstancePath::parse(&held.path);
                if area.contains(&wanted) || wanted.contains(&area) {
                    bail!("{} already holds {}", held.owner, held.path);
                }
            }
            room.claims
                .retain(|held| InstancePath::parse(&held.path) != wanted);
            room.claims.push(Claim {
                path: path.trim().to_string(),
                owner: owner.to_string(),
                task,
            });
            Ok(())
        })
    }

    pub fn release(&self, path: &str, owner: &str) -> Result<()> {
        let wanted = InstancePath::parse(path);
        self.update(|room| {
            let before = room.claims.len();
            room.claims
                .retain(|held| held.owner != owner || InstancePath::parse(&held.path) != wanted);
            if room.claims.len() == before {
                bail!("{owner} does not hold {path}");
            }
            Ok(())
        })
    }

    pub fn say(&self, from: &str, to: Option<String>, text: &str) -> Result<()> {
        self.update(|room| {
            let id = room.messages.last().map_or(1, |message| message.id + 1);
            room.messages.push(Message {
                id,
                from: from.to_string(),
                to,
                text: text.to_string(),
            });
            Ok(())
        })
    }

    pub fn take_messages(&self, agent: &str) -> Result<Vec<Message>> {
        let room = self.read()?;
        if after(&room, &room.seen, agent).is_empty() {
            return Ok(Vec::new());
        }
        self.update(|room| {
            let messages = after(room, &room.seen, agent);
            if let Some(last) = room.messages.last() {
                room.seen.insert(agent.to_string(), last.id);
            }
            Ok(messages)
        })
    }

    pub fn has_unread(&self, agent: &str) -> Result<bool> {
        let room = self.read()?;
        Ok(!after(&room, &room.read, agent).is_empty())
    }

    pub fn open_updates(&self, agent: &str) -> Result<Vec<Message>> {
        self.update(|room| {
            if let Some(last) = room.messages.last() {
                room.seen.insert(agent.to_string(), last.id);
                room.read.insert(agent.to_string(), last.id);
            }
            let mut messages = after(room, &BTreeMap::new(), agent);
            let older = messages.len().saturating_sub(20);
            Ok(messages.split_off(older))
        })
    }

    pub fn log(&self, agent: &str, tool: &str, outcome: &str, detail: &str) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
        let mut line = serde_json::to_vec(&json!({
            "time": time, "agent": agent, "tool": tool, "outcome": outcome, "detail": detail,
        }))?;
        line.push(b'\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("activity.jsonl"))?
            .write_all(&line)?;
        Ok(())
    }
}

fn after(room: &Room, marks: &BTreeMap<String, u64>, agent: &str) -> Vec<Message> {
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
        store.say("a", Some("b".into()), "hello").unwrap();
        assert!(store.take_messages("a").unwrap().is_empty());
        assert!(store.take_messages("c").unwrap().is_empty());
        assert_eq!(store.take_messages("b").unwrap().len(), 1);
        assert!(store.take_messages("b").unwrap().is_empty());
    }

    #[test]
    fn updates_stay_unread_until_opened() {
        let (_dir, store) = store();
        store.say("a", None, "hello").unwrap();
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
