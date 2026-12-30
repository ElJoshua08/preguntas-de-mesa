//! Rooms for playing with several phones. Rooms live in memory: a restart ends the games in progress.

mod protocol;
mod room;

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use questions::{Pool, Question, Store, bundled};
use rand::RngExt;
use tokio::sync::mpsc;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

use protocol::{ClientMessage, ServerMessage};
use room::{Room, STEAL_WINDOW};

const MAX_ROOMS: usize = 500;
const ROOM_LIFETIME: Duration = Duration::from_secs(6 * 60 * 60);
const EMPTY_LOBBY_CHECK: Duration = Duration::from_secs(60);
const MAX_MESSAGE_BYTES: usize = 128 * 1024;
const OUTBOX_SIZE: usize = 32;
/// Phones ping every few seconds; one this quiet is gone.
const SILENCE_LIMIT: Duration = Duration::from_secs(45);
/// No vowels, so no words, and nothing that sounds or looks like something else.
const CODE_LETTERS: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ";
const CODE_LENGTH: usize = 6;

type SharedRoom = Arc<Mutex<Room>>;

pub struct Rooms {
    rooms: Mutex<HashMap<String, SharedRoom>>,
    content: Vec<Question>,
    pool: Pool,
    connections: AtomicU64,
}

/// A panic in one message must not take the room down with it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Rooms {
    pub fn new(pool: Pool) -> Arc<Self> {
        Arc::new(Rooms {
            rooms: Mutex::default(),
            content: bundled(),
            pool,
            connections: AtomicU64::new(0),
        })
    }

    fn find(&self, code: &str) -> Option<SharedRoom> {
        lock(&self.rooms).get(&code.trim().to_uppercase()).cloned()
    }

    fn create(&self, message: ClientMessage) -> Result<(SharedRoom, String), &'static str> {
        let ClientMessage::Create {
            setup,
            used,
            banned,
        } = message
        else {
            return Err("not_now");
        };
        let store = Store::in_memory(self.pool, &self.content).map_err(|_| "storage")?;
        let token = new_token();
        let mut rooms = lock(&self.rooms);
        if rooms.len() >= MAX_ROOMS {
            return Err("server_full");
        }
        let code = loop {
            let code = new_code();
            if !rooms.contains_key(&code) {
                break code;
            }
        };
        let room = Room::new(code.clone(), token.clone(), setup, store).map_err(|e| e.code())?;
        room.remember(&used, &banned).map_err(|e| e.code())?;
        let room = Arc::new(Mutex::new(room));
        rooms.insert(code, room.clone());
        Ok((room, token))
    }

    fn join(
        &self,
        code: &str,
        token: Option<String>,
    ) -> Result<(SharedRoom, String), &'static str> {
        let shared = self.find(code).ok_or("no_such_room")?;
        let mut room = lock(&shared);
        let token = match token {
            Some(token) if room.knows(&token) => token,
            _ => {
                let token = new_token();
                room.admit(token.clone())?;
                token
            }
        };
        drop(room);
        Ok((shared, token))
    }

    fn sweep(&self) {
        lock(&self.rooms).retain(|_, room| {
            let room = lock(room);
            !(room.is_empty() && room.last_activity.elapsed() > ROOM_LIFETIME)
        });
    }
}

fn new_token() -> String {
    format!("{:032x}", rand::rng().random::<u128>())
}

fn new_code() -> String {
    let mut rng = rand::rng();
    (0..CODE_LENGTH)
        .map(|_| CODE_LETTERS[rng.random_range(0..CODE_LETTERS.len())] as char)
        .collect()
}

/// `web` is the compiled interface, which guests open from their browser.
pub fn router(rooms: Arc<Rooms>, web: &Path) -> Router {
    let index = ServeFile::new(web.join("index.html"));
    let header =
        |name, value| SetResponseHeaderLayer::overriding(name, HeaderValue::from_static(value));
    Router::new()
        .route("/ws", get(upgrade))
        .route("/health", get(|| async { "ok" }))
        .fallback_service(ServeDir::new(web).fallback(index))
        .layer(header(header::REFERRER_POLICY, "no-referrer"))
        .layer(header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header(header::X_FRAME_OPTIONS, "DENY"))
        .with_state(rooms)
}

pub async fn sweep_forever(rooms: Arc<Rooms>) {
    let mut clock = tokio::time::interval(EMPTY_LOBBY_CHECK);
    loop {
        clock.tick().await;
        rooms.sweep();
    }
}

async fn upgrade(State(rooms): State<Arc<Rooms>>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve(rooms, socket))
}

fn encode(message: &ServerMessage) -> Message {
    Message::Text(
        serde_json::to_string(message)
            .expect("messages are plain data")
            .into(),
    )
}

async fn serve(rooms: Arc<Rooms>, socket: WebSocket) {
    let connection = rooms.connections.fetch_add(1, Ordering::Relaxed);
    let (mut sink, mut stream) = socket.split();
    let (outbox, mut inbox) = mpsc::channel::<ServerMessage>(OUTBOX_SIZE);
    let mut seat: Option<(SharedRoom, String)> = None;
    let mut own_outbox = Some(outbox);
    let mut last_heard = Instant::now();

    loop {
        tokio::select! {
            outgoing = inbox.recv() => {
                // None: the room let go of this connection, because it fell behind or was replaced.
                let Some(message) = outgoing else { break };
                if sink.send(encode(&message)).await.is_err() { break }
            }
            incoming = stream.next() => {
                let Some(Ok(message)) = incoming else { break };
                last_heard = Instant::now();
                let text = match message {
                    Message::Text(text) => text,
                    Message::Close(_) => break,
                    _ => continue,
                };
                let reply = match serde_json::from_str(&text) {
                    Ok(message) => handle(&rooms, &mut seat, &mut own_outbox, connection, message),
                    Err(_) => Some(ServerMessage::Error { code: "bad_message" }),
                };
                if let Some(reply) = reply
                    && sink.send(encode(&reply)).await.is_err() { break }
            }
            () = tokio::time::sleep_until((last_heard + SILENCE_LIMIT).into()) => break,
        }
    }
    if let Some((room, token)) = seat {
        lock(&room).disconnect(&token, connection);
    }
    let _ = sink.close().await;
}

/// Answers one message. The outbox moves into the room on entering it, so that the room can close
/// the connection by dropping it.
fn handle(
    rooms: &Arc<Rooms>,
    seat: &mut Option<(SharedRoom, String)>,
    own_outbox: &mut Option<mpsc::Sender<ServerMessage>>,
    connection: u64,
    message: ClientMessage,
) -> Option<ServerMessage> {
    if matches!(message, ClientMessage::Ping) {
        return Some(ServerMessage::Pong);
    }
    let Some((room, token)) = seat else {
        let entered = match message {
            ClientMessage::Join { code, token } => rooms.join(&code, token),
            other => rooms.create(other),
        };
        return match entered {
            Ok((room, token)) => {
                if let Some(outbox) = own_outbox.take() {
                    lock(&room).connect(&token, connection, outbox);
                }
                *seat = Some((room, token));
                None
            }
            Err(code) => Some(ServerMessage::Error { code }),
        };
    };

    let mut table = lock(room);
    let result = match message {
        ClientMessage::AddPlayer { name, difficulty } => table.add_player(token, &name, difficulty),
        ClientMessage::RemovePlayer { player } => table.remove_player(token, player),
        ClientMessage::Claim { players } => table.claim(token, players),
        ClientMessage::Start => table.start(token),
        ClientMessage::Report => table.report(token),
        ClientMessage::Act { action } => table.act(token, &action).map(|stealing| {
            if stealing {
                let room = room.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(STEAL_WINDOW).await;
                    lock(&room).close_expired_steal();
                });
            }
        }),
        ClientMessage::Create { .. } | ClientMessage::Join { .. } | ClientMessage::Ping => {
            Err("not_now")
        }
    };
    result.err().map(|code| ServerMessage::Error { code })
}
