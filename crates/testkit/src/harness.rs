use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use studio_connector::client::StudioClient;

#[derive(Clone, Copy, ValueEnum)]
pub enum Client {
    Claude,
    Codex,
}

#[derive(Args)]
pub struct AgentOptions {
    #[arg(
        long,
        help = "Turn off this MCP server from Codex's own settings during the runs"
    )]
    pub codex_without: Vec<String>,
    #[arg(
        long,
        default_value_t = 240,
        help = "Seconds before an agent is stopped"
    )]
    pub timeout: u64,
}

pub fn ask(
    client: Client,
    model: Option<&str>,
    options: &AgentOptions,
    dir: &Path,
    serve: &[String],
    task: &str,
) -> Result<bool> {
    let work = dir.join("work");
    let connector = sibling("studio-connector")?.display().to_string();
    let mut command = match client {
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
            for name in &options.codex_without {
                command
                    .arg("-c")
                    .arg(format!("mcp_servers.{name}.enabled=false"));
            }
            command
        }
    };
    if let Some(model) = model {
        command.args(["--model", model]);
    }
    if matches!(client, Client::Codex) {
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
        .write_all(task.as_bytes())?;
    let deadline = Instant::now() + Duration::from_secs(options.timeout);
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

pub fn fake_studio(scripts: &Path) -> Result<Vec<OsString>> {
    fs::write(scripts, "{}")?;
    Ok(vec![sibling("fake-studio")?.into(), scripts.into()])
}

pub fn serve(agent: &str, room: &Path, studio: &[OsString]) -> Vec<String> {
    let mut args = vec![
        "serve".to_string(),
        "--agent".into(),
        agent.into(),
        "--room".into(),
        room.display().to_string(),
    ];
    if !studio.is_empty() {
        args.push("--".into());
        args.extend(studio.iter().map(|part| part.display().to_string()));
    }
    args
}

pub fn remove(studio: &mut StudioClient, path: &str) -> Result<()> {
    let (service, name) = path.split_once('.').context("path needs a service")?;
    studio.call(
        "execute_luau",
        json!({"code": format!(
            "local old = game:GetService(\"{service}\"):FindFirstChild(\"{name}\") if old then old:Destroy() end"
        )}),
    )?;
    Ok(())
}

pub fn activity(room: &Path) -> Result<Vec<Value>> {
    fs::read_to_string(room.join("activity.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}
