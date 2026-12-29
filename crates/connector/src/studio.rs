use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

pub fn default_command() -> Command {
    if cfg!(windows) {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(|home| PathBuf::from(home).join("AppData").join("Local"))
            })
            .unwrap_or_default();
        let mut command = Command::new("cmd.exe");
        command.arg("/c").arg(local.join("Roblox").join("mcp.bat"));
        command
    } else {
        Command::new("/Applications/RobloxStudio.app/Contents/MacOS/StudioMCP")
    }
}

pub fn command(custom: &[OsString]) -> Command {
    match custom.split_first() {
        Some((program, args)) => {
            let mut command = Command::new(program);
            command.args(args);
            command
        }
        None => default_command(),
    }
}

pub fn stop(child: &mut Child) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
}
