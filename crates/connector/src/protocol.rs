//! What an app and a room server send each other, as JSON text over one WebSocket.
//! The app sends a `Hello` first. After that it sends `Ask`s and the server sends `Tell`s.

use crate::ops::Op;
use crate::people::Place;
use crate::room::Room;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PATH: &str = "/v1/room";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hello {
    Create { name: String, place: Place },
    Join { code: String, name: String },
    Resume { token: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// The same id can arrive twice after a reconnect. The server runs it once.
    Do {
        id: String,
        op: Op,
    },
    /// Returns the join code. `fresh` replaces it, so the old one stops working.
    Invite {
        id: String,
        fresh: bool,
    },
    /// Takes someone out of the room. Without a name it is the person who asks.
    Remove {
        id: String,
        name: Option<String>,
    },
    Log {
        entry: Value,
    },
}

impl Ask {
    pub fn id(&self) -> &str {
        match self {
            Ask::Do { id, .. } | Ask::Invite { id, .. } | Ask::Remove { id, .. } => id,
            Ask::Log { .. } => "",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Welcome {
    pub name: String,
    pub place: Option<Place>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tell {
    Welcome(Welcome),
    /// The hello was not accepted, or this person is no longer in the room.
    Refused {
        reason: String,
    },
    Answer {
        id: String,
        result: Result<Value, String>,
    },
    /// The whole room, after every change. `now` is the server's clock in milliseconds.
    Room {
        now: u64,
        room: Box<Room>,
    },
    Activity {
        entry: Value,
    },
}

/// A random text without letters and digits that look alike.
pub fn random_text(length: usize) -> String {
    const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).expect("the system gives no random numbers");
    bytes
        .into_iter()
        .map(|byte| char::from(LETTERS[usize::from(byte) % LETTERS.len()]))
        .collect()
}
