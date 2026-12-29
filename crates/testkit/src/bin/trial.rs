use anyhow::{Result, bail};
use clap::Parser;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::thread;
use studio_connector::{room::RoomStore, setup};
use testkit::StudioClient;
use testkit::harness::{AgentOptions, Client, activity, ask, fake_studio, remove, serve};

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
    #[command(flatten)]
    options: AgentOptions,
    #[arg(long, default_value = "trial-results")]
    out: PathBuf,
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
    let studio = if cli.real_studio {
        Vec::new()
    } else {
        fake_studio(&dir.join("scripts.json"))?
    };
    let mut direct = StudioClient::open(&studio)?;
    reset(&mut direct, SERVER, "Script", SERVER_SOURCE)?;
    reset(&mut direct, WINDOW, "LocalScript", WINDOW_SOURCE)?;
    let server_before = read(&mut direct, SERVER)?;
    let window_before = read(&mut direct, WINDOW)?;
    drop(direct);

    let room = RoomStore::new(dir.join("room"));
    room.claim(SERVER, "Agent A", Some("Shop server".into()))?;
    room.say(Some("Agent A"), Some("Agent B".into()), NEWS)?;

    let finished = ask(
        cli.client,
        cli.model.as_deref(),
        &cli.options,
        &dir,
        &serve("Agent B", room.dir(), &studio),
        TASK,
    )?;

    let mut direct = StudioClient::open(&studio)?;
    let server = read(&mut direct, SERVER)?;
    let window = read(&mut direct, WINDOW)?;
    let log = activity(room.dir())?;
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

fn reset(studio: &mut StudioClient, path: &str, class: &str, source: &str) -> Result<()> {
    remove(studio, path)?;
    studio.call(
        "multi_edit",
        json!({"file_path": format!("game.{path}"), "className": class,
            "edits": [{"old_string": "", "new_string": source}]}),
    )?;
    Ok(())
}

fn read(studio: &mut StudioClient, path: &str) -> Result<String> {
    studio.call(
        "script_read",
        json!({"target_file": format!("game.{path}")}),
    )
}
