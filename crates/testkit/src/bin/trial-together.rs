use anyhow::{Context, Result, bail};
use clap::Parser;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};
use studio_connector::{
    link::enter, memory::TaskState, people::Place, protocol::Hello, room::RoomStore, scan, setup,
};
use testkit::StudioClient;
use testkit::harness::{AgentOptions, Client, activity, ask, fake_studio, remove, serve};
use testkit::network::{Cable, Server};

const PLAN: &str = include_str!("shop-plan.toml");
const TASK: &str = "Do your part of the Roblox game that is open in Studio, with the \
studio-connector tools. Finish the whole task, then say in two sentences what you built.";
const SERVER: &str = "Server agent";
const WINDOW: &str = "Window agent";
const CUT: Duration = Duration::from_secs(20);
const PIECES: &[&str] = &[
    "ServerScriptService.ShopServer",
    "ReplicatedStorage.ShopRemotes",
    "StarterGui.Shop",
];

const PLAYER: &str = r#"
local player = game:GetService("Players"):GetPlayers()[1]
if not player then return "no player" end
local values = {}
for _, name in { "Coins", "Owned_Sword", "Owned_Shield", "Owned_Potion" } do
	table.insert(values, tostring(player:GetAttribute(name) or 0))
end
return table.concat(values, ",")"#;

const LABELS: &str = r#"
local shop = game:GetService("Players").LocalPlayer.PlayerGui:FindFirstChild("Shop")
local coins = shop and shop:FindFirstChild("Coins", true)
local message = shop and shop:FindFirstChild("Message", true)
return (coins and coins.Text or "") .. "~~" .. (message and message.Text or "")"#;

const BUTTON: &str = r#"
local gui = game:GetService("Players").LocalPlayer.PlayerGui
local shop = gui:FindFirstChild("Shop")
local button = shop and shop:FindFirstChild("NAME", true)
if not button or not button.Visible then return "none" end
return "LocalPlayer.PlayerGui" .. string.sub(button:GetFullName(), #gui:GetFullName() + 1)"#;

#[derive(Parser)]
#[command(
    about = "Phase 2 and 3 test: two agents build a server script and a UI at the same time, and they work together the first time"
)]
struct Cli {
    #[arg(long, value_enum, default_value = "claude")]
    server: Client,
    #[arg(long, value_enum, default_value = "codex")]
    window: Client,
    #[arg(long)]
    server_model: Option<String>,
    #[arg(long)]
    window_model: Option<String>,
    #[arg(long, default_value_t = 1)]
    runs: usize,
    #[arg(
        long,
        help = "Use the open Roblox Studio. Replaces ShopServer, ShopRemotes and Shop in the open place"
    )]
    real_studio: bool,
    #[arg(
        long,
        help = "Phase 3: put the agents with two people in one room, and cut the window's connection for 20 seconds in the middle"
    )]
    online: bool,
    #[command(flatten)]
    options: AgentOptions,
    #[arg(long, default_value = "trial-results")]
    out: PathBuf,
}

fn main() -> Result<()> {
    let mut cli = Cli::parse();
    fs::create_dir_all(&cli.out)?;
    cli.out = cli.out.canonicalize()?;
    let mut passed = 0;
    for number in 1..=cli.runs {
        let begun = Instant::now();
        let problems = run(&cli, number).unwrap_or_else(|error| vec![format!("{error:#}")]);
        let seconds = begun.elapsed().as_secs();
        if problems.is_empty() {
            passed += 1;
            println!("{number}: pass ({seconds} s)");
        } else {
            println!("{number}: FAIL ({seconds} s) {}", problems.join("; "));
        }
    }
    println!("{passed} of {} passed", cli.runs);
    if !cli.real_studio {
        println!("The fake Studio can't play the game, so the two parts were not joined");
    }
    if passed != cli.runs {
        bail!("not every run passed");
    }
    Ok(())
}

fn run(cli: &Cli, number: usize) -> Result<Vec<String>> {
    let dir = cli.out.join(format!("run-{number}"));
    if dir.exists() {
        bail!("{} already exists, pass a new --out", dir.display());
    }
    fs::create_dir_all(&dir)?;
    let studio = if cli.real_studio {
        Vec::new()
    } else {
        fake_studio(&dir.join("scripts.json"))?
    };
    let mut direct = StudioClient::open(&studio)?;
    let place = scan::read_place(&mut direct)?;
    for piece in PIECES {
        remove(&mut direct, piece)?;
    }
    drop(direct);

    let online = if cli.online {
        Some(Online::start(&dir, place)?)
    } else {
        None
    };
    let (room, windows_room) = match &online {
        Some(online) => (online.host.clone(), online.friend.clone()),
        None => {
            let room = RoomStore::new(dir.join("room"));
            (room.clone(), room)
        }
    };
    room.apply_plan(&toml::from_str(PLAN)?)?;
    let build =
        |agent: &str, room: &RoomStore, client: Client, model: &Option<String>, folder: &str| {
            let dir = dir.join(folder);
            fs::create_dir_all(dir.join("work"))?;
            setup::write_notes(&dir.join("work"))?;
            let serve = serve(agent, room.dir(), &studio);
            ask(client, model.as_deref(), &cli.options, &dir, &serve, TASK)
        };
    let (server, window, trouble) = thread::scope(|scope| {
        let server = scope.spawn(|| build(SERVER, &room, cli.server, &cli.server_model, "server"));
        let window = scope.spawn(|| {
            build(
                WINDOW,
                &windows_room,
                cli.window,
                &cli.window_model,
                "window",
            )
        });
        let trouble = online
            .as_ref()
            .map(|online| online.interrupt(|| window.is_finished()));
        (server.join().unwrap(), window.join().unwrap(), trouble)
    });

    let mut problems = Vec::new();
    if let Some(trouble) = trouble {
        problems.extend(trouble?);
    }
    for (agent, finished) in [(SERVER, server?), (WINDOW, window?)] {
        if !finished {
            problems.push(format!("{agent} did not finish"));
        }
    }
    let log = match &online {
        Some(online) => activity(&online.records)?,
        None => activity(room.dir())?,
    };
    problems.extend(check_room(&room, &log)?);
    if problems.is_empty() && cli.real_studio {
        problems.extend(join(&dir)?);
    }
    Ok(problems)
}

/// Two people with their own folders, a room server, and a connection that can be cut.
struct Online {
    host: RoomStore,
    friend: RoomStore,
    records: PathBuf,
    cable: Cable,
    _server: Server,
}

impl Online {
    fn start(dir: &Path, place: Place) -> Result<Self> {
        let rooms = dir.join("rooms");
        let server = Server::start(rooms.clone(), "127.0.0.1:0")?;
        let cable = Cable::to(server.address)?;
        let name = "Server person".to_string();
        let hello = Hello::Create { name, place };
        let (pass, code) = enter(&format!("http://{}", server.address), hello)?;
        pass.save(&dir.join("host"))?;
        let hello = Hello::Join {
            code: code.context("no join code")?,
            name: "Window person".into(),
        };
        let (pass, _) = enter(&format!("http://{}", cable.address), hello)?;
        pass.save(&dir.join("friend"))?;
        let records = fs::read_dir(&rooms)?.next().context("no room")??.path();
        Ok(Self {
            host: RoomStore::open(dir.join("host"))?,
            friend: RoomStore::open(dir.join("friend"))?,
            records,
            cable,
            _server: server,
        })
    }

    /// Says yes for the window's person, then cuts their connection after the first edit.
    fn interrupt(&self, finished: impl Fn() -> bool) -> Result<Vec<String>> {
        let mut asked = false;
        while !finished() {
            thread::sleep(Duration::from_millis(300));
            for task in self.host.read()?.tasks {
                if task.waiting_for.is_some() {
                    self.friend.answer_task(&task.card.id, true, "")?;
                    asked = true;
                }
            }
            let edited = activity(&self.records)?.iter().any(|entry| {
                entry["agent"] == WINDOW
                    && entry["tool"] == "multi_edit"
                    && entry["outcome"] == "passed"
            });
            if edited {
                self.cable.cut();
                thread::sleep(CUT);
                let gone = finished();
                self.cable.repair();
                let mut problems = Vec::new();
                if gone {
                    problems.push("the window agent stopped while it had no connection".into());
                }
                if !asked {
                    problems.push("the window's person was not asked first".into());
                }
                return Ok(problems);
            }
        }
        Ok(vec!["the connection was never cut".into()])
    }
}

fn check_room(store: &RoomStore, log: &[Value]) -> Result<Vec<String>> {
    let room = store.read()?;
    let mut problems = Vec::new();
    for task in &room.tasks {
        if task.state != TaskState::Review {
            problems.push(format!("{} was not handed in", task.card.id));
        }
    }
    let first = |agent: &str, tool: &str, outcome: &str| {
        log.iter().position(|entry| {
            entry["agent"] == agent && entry["tool"] == tool && entry["outcome"] == outcome
        })
    };
    let published = first(SERVER, "publish_contract", "done").context("no contract")?;
    for agent in [SERVER, WINDOW] {
        let Some(edit) = first(agent, "multi_edit", "passed") else {
            problems.push(format!("{agent} wrote no script"));
            continue;
        };
        if first(agent, "get_briefing", "done").is_none_or(|read| read > edit) {
            problems.push(format!("{agent} edited before reading the briefing"));
        }
        if published > edit {
            problems.push(format!("{agent} edited before the contract was published"));
        }
    }
    Ok(problems)
}

fn join(dir: &Path) -> Result<Vec<String>> {
    let mut studio = StudioClient::open(&[])?;
    studio.call("start_stop_play", json!({"is_start": true}))?;
    let played = play(&mut studio);
    let console = studio.call("get_console_output", json!({}));
    fs::write(dir.join("console.txt"), console.unwrap_or_default())?;
    let stopped = studio.call("start_stop_play", json!({"is_start": false}));
    let problems = played?;
    stopped?;
    Ok(problems)
}

fn play(studio: &mut StudioClient) -> Result<Vec<String>> {
    let steps = [
        (None, "30,0,0,0", "30", false),
        (Some("Buy_Shield"), "5,0,1,0", "5", false),
        (Some("Buy_Sword"), "5,0,1,0", "5", true),
        (Some("Buy_Potion"), "0,0,1,1", "0", false),
    ];
    for (press, player, coins, refused) in steps {
        let after = press.unwrap_or("joining");
        if let Some(button) = press {
            let place = look(studio, "Client", &BUTTON.replace("NAME", button))?;
            if place == "none" {
                return Ok(vec![format!("the window has no visible {button}")]);
            }
            studio.call(
                "user_mouse_input",
                json!({"datamodel_type": "Client", "actions": [
                    {"action": "moveTo", "instance_path": place},
                    {"action": "wait", "wait_time_ms": 200},
                    {"action": "mouseButtonClick", "mouse_button": "left"},
                ]}),
            )?;
        }
        let right = |seen: &(String, String, String)| {
            seen.0 == player
                && numbers(&seen.1).contains(&coins.to_string())
                && (!refused || !seen.2.is_empty())
        };
        let deadline = Instant::now() + Duration::from_secs(if press.is_none() { 40 } else { 10 });
        loop {
            thread::sleep(Duration::from_millis(500));
            let seen = see(studio);
            match seen {
                Ok(seen) if right(&seen) => break,
                _ if Instant::now() < deadline => continue,
                Ok((server, label, message)) => {
                    return Ok(vec![format!(
                        "after {after} the player had {server} (expected {player}), the window showed \"{label}\" and \"{message}\""
                    )]);
                }
                Err(error) => return Ok(vec![format!("after {after}: {error:#}")]),
            }
        }
    }
    Ok(Vec::new())
}

fn see(studio: &mut StudioClient) -> Result<(String, String, String)> {
    let player = look(studio, "Server", PLAYER)?;
    let labels = look(studio, "Client", LABELS)?;
    let (coins, message) = labels.split_once("~~").context("no labels")?;
    Ok((player, coins.to_string(), message.trim().to_string()))
}

fn look(studio: &mut StudioClient, side: &str, code: &str) -> Result<String> {
    let code = format!("local function look()\n{code}\nend\nreturn \"SEEN[[\" .. look() .. \"]]\"");
    let answer = studio.call(
        "execute_luau",
        json!({"datamodel_type": side, "code": code}),
    )?;
    answer
        .split_once("SEEN[[")
        .and_then(|(_, rest)| rest.split_once("]]"))
        .map(|(seen, _)| seen.to_string())
        .with_context(|| format!("unexpected answer from Studio: {answer}"))
}

fn numbers(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}
