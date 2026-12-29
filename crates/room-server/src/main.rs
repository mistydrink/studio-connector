use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    version,
    about = "Keeps the shared rooms of Studio Connector for people on different PCs"
)]
struct Cli {
    #[arg(
        long,
        env = "ROOM_SERVER_LISTEN",
        default_value = "127.0.0.1:8787",
        help = "Address and port to listen on"
    )]
    listen: String,
    #[arg(
        long,
        env = "ROOM_SERVER_DATA",
        default_value = "rooms",
        help = "Folder that keeps the rooms"
    )]
    data: PathBuf,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let listener = tokio::net::TcpListener::bind(&cli.listen)
        .await
        .with_context(|| format!("could not listen on {}", cli.listen))?;
    println!("Room server on {}", listener.local_addr()?);
    room_server::serve(listener, &cli.data).await
}
