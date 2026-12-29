mod rooms;

use anyhow::Result;
use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message as Frame, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use rooms::{Rooms, Seat};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use studio_connector::protocol::{Ask, Hello, PATH, Tell};
use tokio::net::TcpListener;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::timeout;

const LARGEST_MESSAGE: usize = 512 * 1024;
const FIRST_WORDS: Duration = Duration::from_secs(10);
const SILENCE: Duration = Duration::from_secs(30);

pub async fn serve(listener: TcpListener, data: &Path) -> Result<()> {
    let rooms = Arc::new(Rooms::open(data)?);
    let app = Router::new()
        .route("/", get("Studio Connector room server\n"))
        .route(PATH, get(upgrade))
        .with_state(rooms);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn upgrade(State(rooms): State<Arc<Rooms>>, upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .max_message_size(LARGEST_MESSAGE)
        .on_upgrade(async move |mut socket| {
            // An error here means the connection is gone, and the app comes back by itself.
            let _ = attend(&mut socket, &rooms).await;
        })
}

async fn attend(socket: &mut WebSocket, rooms: &Rooms) -> Result<()> {
    let Some(text) = timeout(FIRST_WORDS, next_text(socket)).await?? else {
        return Ok(());
    };
    let entered = match serde_json::from_str::<Hello>(&text) {
        Ok(hello) => rooms.enter(hello),
        Err(_) => Err(anyhow::anyhow!(
            "this app is too old or too new for the server"
        )),
    };
    let (seat, welcome) = match entered {
        Ok(entered) => entered,
        Err(error) => {
            let reason = format!("{error:#}");
            return tell(socket, &Tell::Refused { reason }).await;
        }
    };
    tell(socket, &Tell::Welcome(welcome)).await?;
    converse(socket, rooms, &seat).await
}

async fn converse(socket: &mut WebSocket, rooms: &Rooms, seat: &Seat) -> Result<()> {
    let mut changes = seat.room.changes();
    let mut activity = seat.room.activity();
    socket.send(Frame::text(seat.room.picture()?)).await?;
    loop {
        tokio::select! {
            frame = timeout(SILENCE, socket.recv()) => {
                let text = match frame? {
                    Some(Ok(Frame::Text(text))) => text,
                    Some(Ok(Frame::Ping(_) | Frame::Pong(_) | Frame::Binary(_))) => continue,
                    _ => return Ok(()),
                };
                let ask = serde_json::from_str(&text)?;
                if !rooms.is_seated(seat) {
                    return dismiss(socket).await;
                }
                if let Ask::Log { entry } = ask {
                    seat.room.log(&seat.name, entry);
                } else {
                    let answer = rooms.answer(seat, ask);
                    socket.send(Frame::text(answer)).await?;
                }
            }
            changed = changes.changed() => {
                changed?;
                if !rooms.is_seated(seat) {
                    return dismiss(socket).await;
                }
                let picture = changes.borrow_and_update().clone();
                socket.send(Frame::text(&*picture)).await?;
            }
            entry = activity.recv() => match entry {
                Ok(entry) => socket.send(Frame::text(&*entry)).await?,
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return Ok(()),
            },
        }
    }
}

async fn next_text(socket: &mut WebSocket) -> Result<Option<String>> {
    while let Some(frame) = socket.recv().await {
        match frame? {
            Frame::Text(text) => return Ok(Some(text.to_string())),
            Frame::Close(_) => return Ok(None),
            _ => {}
        }
    }
    Ok(None)
}

async fn dismiss(socket: &mut WebSocket) -> Result<()> {
    let reason = "you are not in this room any more".into();
    tell(socket, &Tell::Refused { reason }).await
}

async fn tell(socket: &mut WebSocket, message: &Tell) -> Result<()> {
    socket
        .send(Frame::text(serde_json::to_string(message)?))
        .await?;
    Ok(())
}
