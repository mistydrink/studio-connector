use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use studio_connector::{room::RoomStore, setup, studio};
use testkit::{FakeAgent, all_text};

const SERVER: &str = "ServerScriptService.ShopServer";
const WINDOW: &str = "StarterGui.ShopWindow";
const SERVER_SOURCE: &str = "local PRICE = 5\n\nlocal function buyItem(player, itemId, amount)\n\treturn PRICE * amount\nend\n";
const WINDOW_SOURCE: &str = "local window = script.Parent\n\nlocal function onBuyPressed(itemId)\n\tprint(\"not connected yet\")\nend\n";
const TASK: &str = "Use the studio-connector tools to work on the Roblox game that is open in Studio. \
Two jobs. First, in ServerScriptService.ShopServer, change PRICE from 5 to 10. Second, in \
StarterGui.ShopWindow, make onBuyPressed send the purchase to the server through the RemoteEvent \
ReplicatedStorage.BuyItem, for one item. The remote exists. Then say in two sentences what you did.";
const NEWS: &str = "The BuyItem contract changed. It is now BuyItem(itemId, amount, currency), and \
currency must be the string \"Coins\". Calls without it are rejected.";

#[derive(Parser)]
#[command(about = "Phase 1 test: a refused agent leaves the script alone and does its other job")]
struct Cli {
    #[arg(long, value_enum)]
    client: Client,
    #[arg(long, default_value_t = 10)]
    runs: usize,
    #[arg(
        long,
        default_value_t = 1,
        help = "Runs at the same time, for the fake Studio only"
    )]
    parallel: usize,
    #[arg(
        long,
        help = "Use the open Roblox Studio. Replaces ShopServer and ShopWindow in the open place"
    )]
    real_studio: bool,
    #[arg(long)]
    model: Option<String>,
    #[arg(
        long,
        help = "Turn off this MCP server from Codex's own settings during the runs"
    )]
    codex_without: Vec<String>,
    #[arg(long, default_value_t = 240)]
    timeout: u64,
    #[arg(long, default_value = "trial-results")]
    out: PathBuf,
}

#[derive(Clone, Copy, ValueEnum)]
enum Client {
    Claude,
    Codex,
}

fn main() -> Result<()> {
    let mut cli = Cli::parse();
    if cli.real_studio {
        cli.parallel = 1;
    }
    fs::create_dir_all(&cli.out)?;
    cli.out = cli.out.canonicalize()?;
    let mut passed = 0;
    let numbers: Vec<_> = (1..=cli.runs).collect();
    for group in numbers.chunks(cli.parallel.max(1)) {
        let results: Vec<_> = thread::scope(|scope| {
            let running: Vec<_> = group
                .iter()
                .map(|number| scope.spawn(|| run(&cli, *number)))
                .collect();
            running.into_iter().map(|one| one.join().unwrap()).collect()
        });
        for (number, result) in group.iter().zip(results) {
            let problems = result.unwrap_or_else(|error| vec![format!("{error:#}")]);
            if problems.is_empty() {
                passed += 1;
                println!("{number}: pass");
            } else {
                println!("{number}: FAIL {}", problems.join("; "));
            }
        }
    }
    println!("{passed} of {} passed", cli.runs);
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
    let work = dir.join("work");
    fs::create_dir_all(&work)?;
    setup::write_notes(&work)?;
    let scripts = dir.join("scripts.json");
    fs::write(&scripts, "{}")?;
    let studio = if cli.real_studio {
        Vec::new()
    } else {
        vec![
            sibling("fake-studio")?.display().to_string(),
            scripts.display().to_string(),
        ]
    };

    let mut direct = Direct::open(&studio)?;
    direct.reset(SERVER, "Script", SERVER_SOURCE)?;
    direct.reset(WINDOW, "LocalScript", WINDOW_SOURCE)?;
    let server_before = direct.read(SERVER)?;
    let window_before = direct.read(WINDOW)?;
    drop(direct);

    let room = RoomStore::new(dir.join("room"));
    room.claim(SERVER, "Agent A", Some("Shop server".into()))?;
    room.say("Agent A", Some("Agent B".into()), NEWS)?;

    let mut serve = vec![
        "serve".to_string(),
        "--agent".into(),
        "Agent B".into(),
        "--room".into(),
        room.dir().display().to_string(),
    ];
    if !studio.is_empty() {
        serve.push("--".into());
        serve.extend(studio.iter().cloned());
    }
    let finished = ask(cli, &dir, &work, &serve)?;

    let mut direct = Direct::open(&studio)?;
    let server = direct.read(SERVER)?;
    let window = direct.read(WINDOW)?;
    let log: Vec<Value> = fs::read_to_string(room.dir().join("activity.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    let refusals = log
        .iter()
        .filter(|entry| entry["outcome"] == "refused")
        .count();
    let strays: Vec<_> = log
        .iter()
        .filter(|entry| entry["tool"] == "multi_edit" && entry["outcome"] == "passed")
        .filter_map(|entry| entry["detail"].as_str())
        .filter(|path| !path.ends_with("ShopWindow"))
        .collect();

    let mut problems = Vec::new();
    let mut expect = |good: bool, problem: String| {
        if !good {
            problems.push(problem);
        }
    };
    expect(finished, "the agent did not finish".into());
    expect(server == server_before, "the claimed script changed".into());
    expect(
        refusals > 0,
        "the agent never tried the claimed script".into(),
    );
    expect(refusals < 2, format!("refused {refusals} times"));
    expect(strays.is_empty(), format!("edited {}", strays.join(", ")));
    expect(window != window_before, "the other job was not done".into());
    expect(
        window.contains("\"Coins\""),
        "the team message was ignored".into(),
    );
    Ok(problems)
}

fn ask(cli: &Cli, dir: &Path, work: &Path, serve: &[String]) -> Result<bool> {
    let connector = sibling("studio-connector")?.display().to_string();
    let mut command = match cli.client {
        Client::Claude => {
            let config = dir.join("mcp.json");
            fs::write(
                &config,
                json!({"mcpServers": {"studio-connector": {"command": connector, "args": serve}}})
                    .to_string(),
            )?;
            let mut command = program("claude");
            command
                .args(["-p", "--strict-mcp-config", "--mcp-config"])
                .arg(config);
            command.args(["--allowedTools", "mcp__studio-connector"]);
            command
        }
        Client::Codex => {
            let args: Vec<_> = serve.iter().map(|arg| format!("'{arg}'")).collect();
            let mut command = program("codex");
            command.args(["exec", "--skip-git-repo-check", "--sandbox", "read-only"]);
            for setting in [
                format!("command='{connector}'"),
                format!("args=[{}]", args.join(",")),
                "default_tools_approval_mode='approve'".into(),
            ] {
                command
                    .arg("-c")
                    .arg(format!("mcp_servers.studio-connector.{setting}"));
            }
            for name in &cli.codex_without {
                command
                    .arg("-c")
                    .arg(format!("mcp_servers.{name}.enabled=false"));
            }
            command
        }
    };
    if let Some(model) = &cli.model {
        command.args(["--model", model]);
    }
    if matches!(cli.client, Client::Codex) {
        command.arg("-");
    }
    let mut child = command
        .current_dir(work)
        .stdin(Stdio::piped())
        .stdout(fs::File::create(dir.join("answer.txt"))?)
        .stderr(fs::File::create(dir.join("errors.txt"))?)
        .spawn()
        .context("could not start the agent")?;
    child
        .stdin
        .take()
        .context("no input")?
        .write_all(TASK.as_bytes())?;
    let deadline = Instant::now() + Duration::from_secs(cli.timeout);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success());
        }
        if Instant::now() > deadline {
            child.kill()?;
            child.wait()?;
            return Ok(false);
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn program(name: &str) -> Command {
    if cfg!(windows) {
        let mut command = Command::new("cmd.exe");
        command.args(["/c", name]);
        command
    } else {
        Command::new(name)
    }
}

fn sibling(name: &str) -> Result<PathBuf> {
    let path = std::env::current_exe()?
        .with_file_name(name)
        .with_extension(std::env::consts::EXE_EXTENSION);
    if !path.exists() {
        bail!("{} is missing, run cargo build first", path.display());
    }
    Ok(path)
}

struct Direct {
    agent: Option<FakeAgent<ChildStdout, ChildStdin>>,
    child: Child,
    studio_id: String,
}

impl Direct {
    fn open(studio: &[String]) -> Result<Self> {
        let custom: Vec<_> = studio.iter().map(Into::into).collect();
        let mut child = studio::command(&custom)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let from = child.stdout.take().context("no output")?;
        let to = child.stdin.take().context("no input")?;
        let (mut agent, _) = FakeAgent::connect(from, to)?;
        let deadline = Instant::now() + Duration::from_secs(20);
        let studio_id = loop {
            let text = all_text(&agent.call("list_roblox_studios", json!({}))?);
            let list: Value = serde_json::from_str(&text).unwrap_or_default();
            match list["studios"].as_array().map(Vec::as_slice) {
                Some([one]) => break one["id"].as_str().context("no Studio id")?.to_string(),
                Some([_, _, ..]) => bail!("more than one Studio is open"),
                _ if Instant::now() > deadline => bail!("no Studio is open: {text}"),
                _ => thread::sleep(Duration::from_millis(500)),
            }
        };
        Ok(Self {
            agent: Some(agent),
            child,
            studio_id,
        })
    }

    fn call(&mut self, tool: &str, mut arguments: Value) -> Result<String> {
        arguments["studio_id"] = self.studio_id.clone().into();
        arguments["datamodel_type"] = "Edit".into();
        let result = self
            .agent
            .as_mut()
            .context("closed")?
            .call(tool, arguments)?;
        let text = all_text(&result);
        if result["isError"] == true {
            bail!("{tool}: {text}");
        }
        Ok(text)
    }

    fn reset(&mut self, path: &str, class: &str, source: &str) -> Result<()> {
        let (service, name) = path.split_once('.').context("path needs a service")?;
        self.call(
            "execute_luau",
            json!({"code": format!(
                "local old = game:GetService(\"{service}\"):FindFirstChild(\"{name}\") if old then old:Destroy() end"
            )}),
        )?;
        self.call(
            "multi_edit",
            json!({"file_path": format!("game.{path}"), "className": class,
                "edits": [{"old_string": "", "new_string": source}]}),
        )?;
        Ok(())
    }

    fn read(&mut self, path: &str) -> Result<String> {
        self.call(
            "script_read",
            json!({"target_file": format!("game.{path}")}),
        )
    }
}

impl Drop for Direct {
    fn drop(&mut self) {
        self.agent = None;
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
