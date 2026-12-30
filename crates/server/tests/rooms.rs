use std::path::Path;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use questions::Pool;
use serde_json::{Value, json};
use server::{Rooms, router};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

struct Phone {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    token: String,
}

async fn serve() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = router(
        Rooms::new(Pool::IncludingDrafts),
        Path::new("does-not-exist"),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("ws://{address}/ws")
}

impl Phone {
    async fn open(url: &str) -> Self {
        let (socket, _) = connect_async(url).await.unwrap();
        Phone {
            socket,
            token: String::new(),
        }
    }

    async fn send(&mut self, message: Value) {
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }

    async fn act(&mut self, action: Value) {
        self.send(json!({ "type": "act", "action": action })).await;
    }

    /// The next message of one type, skipping the others.
    async fn next(&mut self, kind: &str) -> Value {
        let wait = async {
            loop {
                let message = self
                    .socket
                    .next()
                    .await
                    .expect("the server hung up")
                    .unwrap();
                if let Message::Text(text) = message {
                    let value: Value = serde_json::from_str(&text).unwrap();
                    if value["type"] == kind {
                        return value;
                    }
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(10), wait)
            .await
            .unwrap_or_else(|_| panic!("no {kind}"))
    }

    async fn phase(&mut self, phase: &str) -> Value {
        loop {
            let game = self.next("game").await;
            if game["view"]["phase"] == phase {
                return game;
            }
        }
    }

    async fn enter(&mut self, code: &str, token: Option<&str>) {
        self.send(json!({ "type": "join", "code": code, "token": token }))
            .await;
        self.token = self.next("welcome").await["token"]
            .as_str()
            .unwrap()
            .to_owned();
    }
}

fn create(jokers: bool) -> Value {
    let player = |name| json!({ "name": name, "difficulty": "easy" });
    json!({ "type": "create", "setup": { "players": [player("Ana"), player("Leo"), player("Marta")], "jokers": jokers } })
}

async fn host(url: &str) -> (Phone, String) {
    let mut host = Phone::open(url).await;
    host.send(create(true)).await;
    let welcome = host.next("welcome").await;
    assert_eq!(welcome["host"], true);
    host.token = welcome["token"].as_str().unwrap().to_owned();
    (host, welcome["code"].as_str().unwrap().to_owned())
}

fn pick() -> Value {
    json!({ "type": "pick_category", "category": "arts", "for_wedge": true })
}

#[tokio::test]
async fn the_answer_is_never_sent_to_whoever_has_to_give_it() {
    let url = serve().await;
    let (mut host, code) = host(&url).await;
    let mut ana = Phone::open(&url).await;
    ana.enter(&code.to_lowercase(), None).await;
    ana.send(json!({ "type": "claim", "players": [0] })).await;
    let lobby = loop {
        let lobby = ana.next("lobby").await;
        if lobby["lobby"]["controls"] == json!([0]) {
            break lobby;
        }
    };
    assert_eq!(
        lobby["lobby"]["seats"][0],
        json!({ "player": 0, "own_phone": true, "connected": true })
    );
    host.send(json!({ "type": "start" })).await;

    ana.phase("choosing").await;
    ana.act(pick()).await;
    let own = ana.phase("asking").await;
    assert!(own["view"]["question"]["answer"].is_null());
    let used = host.next("question_used").await;
    assert!(used["id"].as_str().unwrap().starts_with("art-"));
    let rival = host.phase("asking").await;
    assert!(rival["view"]["question"]["answer"]["text"].is_string());

    ana.act(json!({ "type": "judge", "correct": true })).await;
    assert_eq!(ana.next("error").await["code"], "not_allowed");
    host.act(json!({ "type": "judge", "correct": true })).await;
    let judged = ana.phase("choosing").await;
    assert_eq!(judged["view"]["players"][0]["wedges"], json!(["arts"]));
    assert!(
        judged["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "wedge_won")
    );
}

#[tokio::test]
async fn a_phone_that_comes_back_or_arrives_late_gets_the_game_as_it_is() {
    let url = serve().await;
    let (mut host, code) = host(&url).await;
    let mut leo = Phone::open(&url).await;
    leo.enter(&code, None).await;
    leo.send(json!({ "type": "claim", "players": [1] })).await;
    leo.next("lobby").await;
    leo.next("lobby").await;
    host.send(json!({ "type": "start" })).await;
    host.act(pick()).await;
    leo.phase("asking").await;
    let token = leo.token.clone();
    drop(leo);

    let away = loop {
        let game = host.phase("asking").await;
        if game["seats"][1]["connected"] == false {
            break game;
        }
    };
    assert_eq!(away["seats"][1]["own_phone"], true);

    let mut leo = Phone::open(&url).await;
    leo.enter(&code, Some(&token)).await;
    assert_eq!(leo.token, token);
    let back = leo.phase("asking").await;
    assert_eq!(back["view"]["controls"], json!([1]));

    let mut late = Phone::open(&url).await;
    late.enter(&code, None).await;
    let game = late.phase("asking").await;
    assert_eq!(game["view"]["controls"], json!([]));
    assert!(game["view"]["question"]["answer"].is_null());
    late.send(json!({ "type": "claim", "players": [1] })).await;
    assert_eq!(late.next("error").await["code"], "player_taken");
    late.send(json!({ "type": "claim", "players": [2] })).await;
    assert_eq!(late.phase("asking").await["view"]["controls"], json!([2]));
}

#[tokio::test]
async fn the_same_device_connecting_twice_replaces_its_old_connection() {
    let url = serve().await;
    let (mut first, code) = host(&url).await;
    let token = first.token.clone();
    let mut second = Phone::open(&url).await;
    second.enter(&code, Some(&token)).await;
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(message)) = first.socket.next().await {
            if message.is_close() {
                break;
            }
        }
    });
    closed.await.expect("the old connection is closed");
    second.send(json!({ "type": "start" })).await;
    let game = second.phase("choosing").await;
    assert_eq!(game["seats"][0]["connected"], true);
}

#[tokio::test]
async fn guests_can_add_themselves_and_only_the_host_starts() {
    let url = serve().await;
    let (mut host, code) = host(&url).await;
    let mut guest = Phone::open(&url).await;
    guest.enter(&code, None).await;
    guest
        .send(json!({ "type": "add_player", "name": "Ana", "difficulty": "easy" }))
        .await;
    assert_eq!(guest.next("error").await["code"], "names");
    guest
        .send(json!({ "type": "add_player", "name": "Nico", "difficulty": "hard" }))
        .await;
    let lobby = loop {
        let lobby = guest.next("lobby").await;
        if lobby["lobby"]["players"].as_array().unwrap().len() == 4 {
            break lobby;
        }
    };
    assert_eq!(lobby["lobby"]["controls"], json!([3]));
    guest
        .send(json!({ "type": "remove_player", "player": 0 }))
        .await;
    assert_eq!(guest.next("error").await["code"], "not_allowed");
    guest.send(json!({ "type": "start" })).await;
    assert_eq!(guest.next("error").await["code"], "not_allowed");

    // With Ana gone the rest move up one place, and the guest keeps speaking for Nico.
    host.send(json!({ "type": "remove_player", "player": 0 }))
        .await;
    host.send(json!({ "type": "start" })).await;
    let game = guest.phase("choosing").await;
    assert_eq!(game["view"]["players"][2]["name"], "Nico");
    assert_eq!(game["view"]["controls"], json!([2]));
}

#[tokio::test]
async fn nonsense_is_answered_with_an_error() {
    let url = serve().await;
    let mut phone = Phone::open(&url).await;
    phone.send(json!({ "type": "start" })).await;
    assert_eq!(phone.next("error").await["code"], "not_now");
    phone
        .send(json!({ "type": "join", "code": "NOPE", "token": null }))
        .await;
    assert_eq!(phone.next("error").await["code"], "no_such_room");
    phone.send(json!(["?"])).await;
    assert_eq!(phone.next("error").await["code"], "bad_message");
    phone.send(json!({ "type": "ping" })).await;
    phone.next("pong").await;
}
