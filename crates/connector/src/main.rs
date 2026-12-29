use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::ffi::OsString;
use std::path::PathBuf;
use studio_connector::{proxy, room::RoomStore, setup, studio};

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
    #[command(about = "Show claims")]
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
        Action::Status => {
            println!("Room: {}", room.dir().display());
            for claim in room.read()?.claims {
                println!(
                    "{}  {}  {}",
                    claim.path,
                    claim.owner,
                    claim.task.unwrap_or_default()
                );
            }
            Ok(())
        }
    }
}

fn default_room() -> Result<PathBuf> {
    std::env::home_dir()
        .map(|home| home.join(".studio-connector"))
        .context("no home folder found, pass --room")
}
