use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::ffi::OsString;
use std::path::PathBuf;
use studio_connector::{
    briefing, client::StudioClient, memory::Plan, proxy, room::RoomStore, scan, setup, studio,
};

const EXAMPLE: &str = include_str!("example-plan.toml");

#[derive(Parser)]
#[command(
    version,
    about = "Lets several AI agents build one Roblox game together"
)]
struct Cli {
    #[arg(
        long,
        global = true,
        env = "STUDIO_CONNECTOR_ROOM",
        help = "Folder that holds the shared room"
    )]
    room: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    #[command(about = "Run as an agent's MCP server, in front of Roblox Studio")]
    Serve {
        #[arg(long)]
        agent: String,
        #[arg(last = true, help = "Start this instead of Studio's own MCP server")]
        studio: Vec<OsString>,
    },
    #[command(about = "Claim a script or folder for an agent")]
    Claim {
        path: String,
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: Option<String>,
    },
    #[command(about = "Give a claim back")]
    Release {
        path: String,
        #[arg(long)]
        agent: String,
    },
    #[command(about = "Send a message that arrives with an agent's next tool result")]
    Say {
        text: String,
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: Option<String>,
    },
    #[command(about = "Tell the agents in a project folder to follow team updates")]
    Setup {
        #[arg(default_value = ".")]
        folder: PathBuf,
    },
    #[command(
        about = "Load the brief, rules and task cards from a file, or load it again after a change"
    )]
    Plan {
        #[arg(required_unless_present = "example")]
        file: Option<PathBuf>,
        #[arg(long, help = "Print a plan to start from")]
        example: bool,
    },
    #[command(about = "Read the open place and list what already exists for the agents")]
    Scan {
        #[arg(last = true, help = "Start this instead of Studio's own MCP server")]
        studio: Vec<OsString>,
    },
    #[command(about = "Accept a task that was handed in and free its area")]
    Accept { task: String },
    #[command(about = "Send a task back to its agent with a reason")]
    SendBack {
        task: String,
        reason: String,
        #[arg(long, help = "Take it from the agent so anyone can start it")]
        reopen: bool,
    },
    #[command(about = "Show tasks, contracts and claims")]
    Status,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let room = RoomStore::new(match cli.room {
        Some(dir) => dir,
        None => default_room()?,
    });
    match cli.action {
        Action::Serve { agent, studio } => proxy::run(
            &agent,
            room,
            std::io::stdin(),
            std::io::stdout(),
            studio::command(&studio),
        ),
        Action::Claim { path, agent, task } => room.claim(&path, &agent, task),
        Action::Release { path, agent } => room.release(&path, &agent),
        Action::Say { text, from, to } => room.say(&from, to, &text),
        Action::Setup { folder } => {
            for file in setup::write_notes(&folder)? {
                println!("Updated {}", file.display());
            }
            Ok(())
        }
        Action::Plan { example: true, .. } => {
            print!("{EXAMPLE}");
            Ok(())
        }
        Action::Plan { file, .. } => {
            let file = file.context("pass the plan's file")?;
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("could not read {}", file.display()))?;
            let plan: Plan = toml::from_str(&text)?;
            for line in room.apply_plan(&plan)? {
                println!("{line}");
            }
            println!("Plan loaded with {} tasks", plan.task.len());
            Ok(())
        }
        Action::Scan { studio } => {
            let found = scan::scan(&mut StudioClient::open(&studio)?)?;
            println!("{} pieces on the map", room.replace_map(found)?);
            Ok(())
        }
        Action::Accept { task } => room.accept(&task),
        Action::SendBack {
            task,
            reason,
            reopen,
        } => room.send_back(&task, &reason, reopen),
        Action::Status => {
            println!("Room: {}", room.dir().display());
            println!("{}", briefing::status(&room.read()?));
            Ok(())
        }
    }
}

fn default_room() -> Result<PathBuf> {
    std::env::home_dir()
        .map(|home| home.join(".studio-connector"))
        .context("no home folder found, pass --room")
}
