use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use studio_connector::{
    briefing,
    client::StudioClient,
    link::{Link, Pass, enter},
    memory::Plan,
    protocol::Hello,
    proxy,
    room::RoomStore,
    scan, setup, studio,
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
        #[arg(
            long,
            help = "Your name. In a room with other people it is already known"
        )]
        from: Option<String>,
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
    #[command(about = "Show people, tasks, contracts and claims")]
    Status,
    #[command(about = "Create a room for the place that is open in Studio, and get a join code")]
    CreateRoom {
        #[arg(long, help = "What the others see you as")]
        name: String,
        #[arg(
            long,
            env = "STUDIO_CONNECTOR_SERVER",
            help = "Address of the room server"
        )]
        server: String,
        #[arg(last = true, help = "Start this instead of Studio's own MCP server")]
        studio: Vec<OsString>,
    },
    #[command(about = "Join a room with the code its host sent you")]
    Join {
        code: String,
        #[arg(long, help = "What the others see you as")]
        name: String,
        #[arg(
            long,
            env = "STUDIO_CONNECTOR_SERVER",
            help = "Address of the room server"
        )]
        server: String,
    },
    #[command(about = "Show the room's join code")]
    Invite {
        #[arg(long, help = "Make a new code, so the old one stops working")]
        new: bool,
    },
    #[command(about = "Leave the room. Your agents' unfinished tasks become free")]
    Leave,
    #[command(about = "Take someone out of your room")]
    Remove { name: String },
    #[command(about = "Choose what happens when your agent takes a task someone else wrote")]
    Incoming { choice: Incoming },
    #[command(about = "Say yes to a task your agent wants to start")]
    Approve { task: String },
    #[command(about = "Say no to a task your agent wants to start")]
    Decline { task: String, reason: String },
}

#[derive(Clone, Copy, ValueEnum)]
enum Incoming {
    /// Your agent waits until you approve the task
    AskFirst,
    /// Your agent starts right away
    AutoAccept,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let dir = match cli.room {
        Some(dir) => dir,
        None => default_room()?,
    };
    match cli.action {
        Action::CreateRoom {
            name,
            server,
            studio,
        } => return create_room(&dir, name, &server, &studio),
        Action::Join { code, name, server } => {
            check_free(&dir)?;
            let (pass, _) = enter(&server, Hello::Join { code, name })?;
            pass.save(&dir)?;
            println!(
                "You are in the room for \"{}\" as {}.",
                pass.place.name, pass.name
            );
            println!("Restart your agent so it joins too.");
            return Ok(());
        }
        _ => {}
    }
    let room = RoomStore::open(&dir)?;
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
        Action::Say { text, from, to } => room.say(from.as_deref(), to, &text),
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
            match room.link() {
                Some(link) => println!(
                    "Room on {}, you are {}",
                    link.pass().server,
                    link.pass().name
                ),
                None => println!("Room: {}", room.dir().display()),
            }
            println!("{}", briefing::status(&room.read()?));
            Ok(())
        }
        Action::Invite { new } => {
            let link = joined(&room)?;
            let code = link.invite(new)?;
            print_invite(&code, &link.pass().server);
            Ok(())
        }
        Action::Leave => {
            let gone = joined(&room)?.remove(None);
            Pass::forget(&dir)?;
            if let Err(error) = gone {
                println!("This PC forgot the room, but the server wasn't told: {error:#}");
            }
            Ok(())
        }
        Action::Remove { name } => {
            joined(&room)?.remove(Some(name))?;
            println!("They can come back with the old code. To stop that, run invite --new.");
            Ok(())
        }
        Action::Incoming { choice } => room.auto_accept(matches!(choice, Incoming::AutoAccept)),
        Action::Approve { task } => room.answer_task(&task, true, ""),
        Action::Decline { task, reason } => room.answer_task(&task, false, &reason),
        Action::CreateRoom { .. } | Action::Join { .. } => Ok(()),
    }
}

fn create_room(dir: &Path, name: String, server: &str, studio: &[OsString]) -> Result<()> {
    check_free(dir)?;
    let place = scan::read_place(&mut StudioClient::open(studio)?)?;
    if place.id == 0 {
        bail!(
            "the place that is open was never published. Publish it to Roblox and turn on Team Create, so the others can open it too"
        );
    }
    let (pass, code) = enter(server, Hello::Create { name, place })?;
    pass.save(dir)?;
    println!("Room created for \"{}\".", pass.place.name);
    print_invite(&code.context("the server gave no code")?, server);
    println!("Restart your agent so it joins too.");
    Ok(())
}

fn print_invite(code: &str, server: &str) {
    println!("Join code: {code}");
    println!(
        "The others run: studio-connector join {code} --server {server} --name \"Their name\""
    );
}

fn check_free(dir: &Path) -> Result<()> {
    if let Some(pass) = Pass::load(dir)? {
        bail!(
            "you are already in a room, for \"{}\". Run leave first",
            pass.place.name
        );
    }
    Ok(())
}

fn joined(room: &RoomStore) -> Result<&Link> {
    room.link()
        .context("this only works in a room with other people. Create or join one first")
}

fn default_room() -> Result<PathBuf> {
    std::env::home_dir()
        .map(|home| home.join(".studio-connector"))
        .context("no home folder found, pass --room")
}
