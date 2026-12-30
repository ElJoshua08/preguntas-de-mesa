use game_core::{Action, Difficulty, Event, PlayerId, QuestionId};
use serde::{Deserialize, Serialize};
use session::{GameView, Setup};

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Create {
        setup: Setup,
        /// What the host's phone remembers from other games, so questions do not repeat here either.
        #[serde(default)]
        used: Vec<QuestionId>,
        #[serde(default)]
        banned: Vec<QuestionId>,
    },
    Join {
        code: String,
        /// Present when a device that was already in the room comes back.
        token: Option<String>,
    },
    AddPlayer {
        name: String,
        difficulty: Difficulty,
    },
    RemovePlayer {
        player: PlayerId,
    },
    /// Which players this device speaks for.
    Claim {
        players: Vec<PlayerId>,
    },
    Start,
    Act {
        action: Action,
    },
    Report,
    Ping,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        code: String,
        token: String,
        host: bool,
    },
    Lobby {
        lobby: LobbyView,
    },
    Game {
        view: Box<GameView>,
        events: Vec<Event>,
        /// How long the steal window has left.
        steal_ms: Option<u64>,
        seats: Vec<Seat>,
    },
    /// For the host only: it keeps the history of questions between games.
    QuestionUsed {
        id: QuestionId,
    },
    QuestionBanned {
        id: QuestionId,
    },
    Error {
        code: &'static str,
    },
    Pong,
}

#[derive(Clone, Debug, Serialize)]
pub struct LobbyView {
    pub players: Vec<LobbyPlayer>,
    pub jokers: bool,
    pub controls: Vec<PlayerId>,
    pub host: bool,
    pub seats: Vec<Seat>,
}

#[derive(Clone, Debug, Serialize)]
pub struct LobbyPlayer {
    pub id: PlayerId,
    pub name: String,
    pub difficulty: Difficulty,
}

/// Whether a player is on a phone of their own, and if that phone is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Seat {
    pub player: PlayerId,
    pub own_phone: bool,
    pub connected: bool,
}
