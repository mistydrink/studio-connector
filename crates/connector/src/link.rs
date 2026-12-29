use crate::ops::Op;
use crate::people::Place;
use crate::protocol::{Ask, Hello, PATH, Tell, Welcome, random_text};
use crate::room::{LEASE, Room, now};
use anyhow::{Context, Result, anyhow, bail};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::Message as Frame;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const PATIENCE: Duration = Duration::from_secs(10);
const PING_EVERY: Duration = Duration::from_secs(5);
const SILENCE: Duration = Duration::from_secs(15);
const SHORTEST_PAUSE: Duration = Duration::from_millis(250);
const LONGEST_PAUSE: Duration = Duration::from_secs(5);
const FILE: &str = "joined-room.json";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// What this PC needs to get back into a room. The token is this person's key, so it stays private.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pass {
    pub server: String,
    pub name: String,
    pub token: String,
    pub place: Place,
}

impl Pass {
    pub fn load(dir: &Path) -> Result<Option<Self>> {
        let file = dir.join(FILE);
        match fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text)
                .map(Some)
                .with_context(|| format!("{} is not valid", file.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).with_context(|| format!("could not read {}", file.display())),
        }
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let file = dir.join(FILE);
        options
            .open(&file)
            .with_context(|| format!("could not write {}", file.display()))?
            .write_all(&serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn forget(dir: &Path) -> Result<()> {
        fs::remove_file(dir.join(FILE)).context("could not forget the room")
    }
}

/// Creates or joins a room and returns the pass, with the join code if the room is new.
pub fn enter(server: &str, hello: Hello) -> Result<(Pass, Option<String>)> {
    let address = address(server)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let welcome = runtime.block_on(async {
        let entered = tokio::time::timeout(PATIENCE, connect(&address, &hello)).await;
        let (mut socket, welcome) = entered
            .map_err(|_| anyhow!("{server} did not answer"))?
            .with_context(|| format!("could not get in through {server}"))?;
        let _ = socket.close(None).await;
        anyhow::Ok(welcome)
    })?;
    let pass = Pass {
        server: server.to_string(),
        name: welcome.name,
        token: welcome.token.context("the server gave no key")?,
        place: welcome.place.context("the room has no place")?,
    };
    Ok((pass, welcome.code))
}

/// Turns what a person types into a WebSocket address. Keys never go over the internet in the open.
fn address(server: &str) -> Result<String> {
    let server = server.trim().trim_end_matches('/');
    let (secure, host) = match server.split_once("://") {
        Some(("https" | "wss", host)) => (true, host),
        Some(("http" | "ws", host)) => (false, host),
        Some((other, _)) => bail!("{other}:// is not a room server address"),
        None => (true, server),
    };
    if host.is_empty() || host.contains(['/', '@', '?', '#']) {
        bail!("\"{server}\" is not a room server address, such as https://rooms.example.com");
    }
    if !secure && !is_nearby(host) {
        bail!("{server} is not encrypted. Use its https:// address");
    }
    let scheme = if secure { "wss" } else { "ws" };
    Ok(format!("{scheme}://{host}{PATH}"))
}

fn is_nearby(host: &str) -> bool {
    let bare = match host.rsplit_once(':') {
        Some((bare, port)) if port.chars().all(|c| c.is_ascii_digit()) => bare,
        _ => host,
    };
    match bare.trim_matches(['[', ']']).parse() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback(),
        Err(_) => bare.eq_ignore_ascii_case("localhost"),
    }
}

#[derive(Debug)]
struct Refused(String);

impl std::fmt::Display for Refused {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

async fn connect(address: &str, hello: &Hello) -> Result<(Socket, Welcome)> {
    let (mut socket, _) = tokio_tungstenite::connect_async(address).await?;
    send(&mut socket, hello).await?;
    while let Some(frame) = socket.next().await {
        if let Frame::Text(text) = frame? {
            return match serde_json::from_str(&text)? {
                Tell::Welcome(welcome) => Ok((socket, welcome)),
                Tell::Refused { reason } => Err(Refused(reason).into()),
                _ => bail!("the server speaks another version, update the app"),
            };
        }
    }
    bail!("the server closed the connection")
}

async fn send(socket: &mut Socket, message: &impl Serialize) -> Result<()> {
    let text = serde_json::to_string(message)?;
    socket.send(Frame::text(text)).await?;
    Ok(())
}

struct Call {
    ask: Ask,
    until: Instant,
    answer: mpsc::Sender<Result<Value, String>>,
}

enum Out {
    Call(Call),
    Tell(Ask),
}

#[derive(Default)]
struct Shared {
    room: Option<Room>,
    skew: i64,
    online: bool,
    away: bool,
    heard: u64,
    agent: Option<String>,
    ended: Option<String>,
}

/// A connection to a room server that comes back by itself.
pub struct Link {
    pass: Pass,
    shared: Arc<Mutex<Shared>>,
    out: Option<UnboundedSender<Out>>,
    done: Mutex<mpsc::Receiver<()>>,
}

impl Link {
    pub fn open(pass: Pass) -> Result<Self> {
        let address = address(&pass.server)?;
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (out, asks) = unbounded_channel();
        let (finished, done) = mpsc::channel();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (state, token) = (shared.clone(), pass.token.clone());
        thread::spawn(move || {
            runtime.block_on(stay_connected(&address, token, asks, &state));
            let _ = finished.send(());
        });
        Ok(Self {
            pass,
            shared,
            out: Some(out),
            done: Mutex::new(done),
        })
    }

    pub fn pass(&self) -> &Pass {
        &self.pass
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        lock(&self.shared)
    }

    pub fn is_online(&self) -> bool {
        self.shared().online
    }

    /// True once after an absence so long that this agent's claims may have gone to someone else.
    pub fn was_away(&self) -> bool {
        std::mem::take(&mut self.shared().away)
    }

    pub fn last_room(&self) -> Result<Room> {
        let shared = self.shared();
        shared.room.clone().ok_or_else(|| self.why(&shared))
    }

    /// Moves the server's times to this PC's clock.
    pub fn adjust(&self, room: &mut Room) {
        shift(room, self.shared().skew);
    }

    fn why(&self, shared: &Shared) -> anyhow::Error {
        match &shared.ended {
            Some(reason) => anyhow!("{reason}"),
            None if shared.online => anyhow!("the room server did not answer"),
            None => anyhow!("no connection to {}", self.pass.server),
        }
    }

    fn put(&self, out: Out) {
        if let Some(sender) = &self.out {
            let _ = sender.send(out);
        }
    }

    pub fn call(&self, op: Op) -> Result<Value> {
        self.ask(|id| Ask::Do { id, op })
    }

    pub fn invite(&self, fresh: bool) -> Result<String> {
        let code = self.ask(|id| Ask::Invite { id, fresh })?;
        Ok(code.as_str().context("no code")?.to_string())
    }

    pub fn remove(&self, name: Option<String>) -> Result<()> {
        self.ask(|id| Ask::Remove { id, name }).map(drop)
    }

    fn ask(&self, make: impl FnOnce(String) -> Ask) -> Result<Value> {
        let (answer, answers) = mpsc::channel();
        self.put(Out::Call(Call {
            ask: make(random_text(20)),
            until: Instant::now() + PATIENCE,
            answer,
        }));
        match answers.recv_timeout(PATIENCE) {
            Ok(result) => result.map_err(|reason| anyhow!(reason)),
            Err(_) => Err(self.why(&self.shared())),
        }
    }

    /// Tells the server that this agent is here, now and again after every reconnect.
    pub fn renew(&self, agent: String) -> Result<()> {
        let mut shared = self.shared();
        shared.agent = Some(agent.clone());
        if shared.online {
            self.put(Out::Tell(renewal(agent)));
        }
        match &shared.ended {
            Some(reason) => bail!("{reason}"),
            None => Ok(()),
        }
    }

    pub fn log(&self, entry: Value) {
        if self.is_online() {
            self.put(Out::Tell(Ask::Log { entry }));
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.out = None;
        if self.is_online()
            && let Ok(done) = self.done.lock()
        {
            let _ = done.recv_timeout(Duration::from_secs(1));
        }
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn renewal(agent: String) -> Ask {
    Ask::Do {
        id: random_text(20),
        op: Op::Renew { agent },
    }
}

fn shift(room: &mut Room, skew: i64) {
    for seen in room.agents.values_mut() {
        *seen = seen.saturating_add_signed(skew);
    }
}

async fn stay_connected(
    address: &str,
    token: String,
    mut asks: UnboundedReceiver<Out>,
    shared: &Mutex<Shared>,
) {
    let hello = Hello::Resume { token };
    let mut unanswered = Vec::new();
    let mut pause = SHORTEST_PAUSE;
    while !asks.is_closed() {
        match tokio::time::timeout(PATIENCE, connect(address, &hello)).await {
            Ok(Ok((mut socket, _))) => {
                pause = SHORTEST_PAUSE;
                let end = talk(&mut socket, &mut asks, &mut unanswered, shared).await;
                lock(shared).online = false;
                match end {
                    Ok(()) => {
                        let _ = socket.close(None).await;
                        return;
                    }
                    Err(error) if error.is::<Refused>() => return give_up(shared, &error),
                    Err(_) => {}
                }
            }
            Ok(Err(error)) if error.is::<Refused>() => return give_up(shared, &error),
            _ => {}
        }
        tokio::time::sleep(pause).await;
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

fn give_up(shared: &Mutex<Shared>, reason: &anyhow::Error) {
    let mut shared = lock(shared);
    shared.room = None;
    shared.ended = Some(reason.to_string());
}

/// Returns Ok when the app is finished, and an error when the connection has to be made again.
async fn talk(
    socket: &mut Socket,
    asks: &mut UnboundedReceiver<Out>,
    unanswered: &mut Vec<Call>,
    shared: &Mutex<Shared>,
) -> Result<()> {
    let agent = lock(shared).agent.clone();
    if let Some(agent) = agent {
        send(socket, &renewal(agent)).await?;
    }
    unanswered.retain(|call| call.until > Instant::now());
    for call in unanswered.iter() {
        send(socket, &call.ask).await?;
    }
    let mut ping = tokio::time::interval(PING_EVERY);
    let mut heard = Instant::now();
    loop {
        tokio::select! {
            frame = socket.next() => {
                let frame = frame.context("the server closed the connection")??;
                heard = Instant::now();
                match frame {
                    Frame::Text(text) => on_tell(serde_json::from_str(&text)?, unanswered, shared)?,
                    _ => lock(shared).heard = now(),
                }
            }
            out = asks.recv() => match out {
                None => return Ok(()),
                Some(Out::Tell(ask)) => send(socket, &ask).await?,
                Some(Out::Call(call)) if call.until > Instant::now() => {
                    let ask = call.ask.clone();
                    unanswered.push(call);
                    send(socket, &ask).await?;
                }
                Some(Out::Call(_)) => {}
            },
            _ = ping.tick() => {
                if heard.elapsed() > SILENCE {
                    bail!("the server went silent");
                }
                socket.send(Frame::Ping(Default::default())).await?;
            }
        }
    }
}

fn on_tell(tell: Tell, unanswered: &mut Vec<Call>, shared: &Mutex<Shared>) -> Result<()> {
    let mut shared = lock(shared);
    match tell {
        Tell::Room {
            now: theirs,
            mut room,
        } => {
            let mine = now();
            shared.skew = mine as i64 - theirs as i64;
            shift(&mut room, shared.skew);
            shared.room = Some(*room);
            if !shared.online {
                shared.away |= shared.heard > 0
                    && mine.saturating_sub(shared.heard) > LEASE.as_millis() as u64;
                shared.online = true;
            }
        }
        Tell::Answer { id, result } => {
            if let Some(at) = unanswered.iter().position(|call| call.ask.id() == id) {
                let _ = unanswered.swap_remove(at).answer.send(result);
            } else if let Err(reason) = result {
                eprintln!("studio-connector: {reason}");
            }
        }
        Tell::Refused { reason } => return Err(Refused(reason).into()),
        Tell::Welcome(_) | Tell::Activity { .. } => {}
    }
    shared.heard = now();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_only_travel_encrypted_or_nearby() {
        let ok = |server: &str| address(server).unwrap();
        assert_eq!(ok("rooms.example.com"), "wss://rooms.example.com/v1/room");
        assert_eq!(ok("https://a.b:9/"), "wss://a.b:9/v1/room");
        assert_eq!(ok("http://127.0.0.1:8787"), "ws://127.0.0.1:8787/v1/room");
        assert_eq!(ok("ws://192.168.1.5:80"), "ws://192.168.1.5:80/v1/room");
        for server in [
            "http://rooms.example.com",
            "ws://8.8.8.8",
            "ftp://x",
            "",
            "https://a/b",
        ] {
            assert!(address(server).is_err(), "{server}");
        }
    }

    #[test]
    fn only_a_long_absence_counts_as_away() {
        for (gone, away) in [(5_000, false), (LEASE.as_millis() as u64 + 5_000, true)] {
            let shared = Mutex::new(Shared {
                heard: now() - gone,
                ..Default::default()
            });
            let mut room = Room::default();
            room.agents.insert("a".into(), 1_000);
            let tell = Tell::Room {
                now: 1_000,
                room: Box::new(room),
            };
            on_tell(tell, &mut Vec::new(), &shared).unwrap();
            let shared = lock(&shared);
            assert_eq!(shared.away, away);
            assert!(shared.room.as_ref().unwrap().is_connected("a"));
        }
    }
}
