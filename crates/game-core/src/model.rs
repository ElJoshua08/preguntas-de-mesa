use std::collections::BTreeSet;
use std::ops::Deref;

use serde::{Deserialize, Serialize};

pub const MAX_JOKERS: usize = 2;
pub const STREAK_FOR_JOKER: u8 = 3;
pub const OPTION_COUNT: u8 = 3;
pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 8;
const MAX_HISTORY: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Geography,
    Entertainment,
    History,
    Arts,
    Science,
    Sports,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Geography,
        Category::Entertainment,
        Category::History,
        Category::Arts,
        Category::Science,
        Category::Sports,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Category::Geography => "geography",
            Category::Entertainment => "entertainment",
            Category::History => "history",
            Category::Arts => "arts",
            Category::Science => "science",
            Category::Sports => "sports",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn id(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Medium => "medium",
            Difficulty::Hard => "hard",
        }
    }

    /// This difficulty first, then the others from nearest to farthest.
    pub fn nearest(self) -> [Difficulty; 3] {
        use Difficulty::*;
        match self {
            Easy => [Easy, Medium, Hard],
            Medium => [Medium, Easy, Hard],
            Hard => [Hard, Medium, Easy],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Joker {
    Swap,
    ThreeOptions,
    Steal,
    Pass,
}

impl Joker {
    pub const ALL: [Joker; 4] = [Joker::Swap, Joker::ThreeOptions, Joker::Steal, Joker::Pass];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct QuestionId(pub String);

impl From<&str> for QuestionId {
    fn from(id: &str) -> Self {
        QuestionId(id.to_owned())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPlayer {
    pub name: String,
    pub difficulty: Difficulty,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub difficulty: Difficulty,
    pub wedges: BTreeSet<Category>,
    pub jokers: Vec<Joker>,
    pub hit_streak: u8,
    pub miss_streak: u8,
    pub skips_next_turn: bool,
}

impl Player {
    pub fn has_all_wedges(&self) -> bool {
        self.wedges.len() == Category::ALL.len()
    }

    pub fn has_joker(&self, joker: Joker) -> bool {
        self.jokers.contains(&joker)
    }
}

/// Why someone is answering: it decides what a miss costs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Turn,
    Thief,
    Passed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub question: QuestionId,
    pub category: Category,
    pub for_wedge: bool,
    pub final_question: bool,
    pub answerer: PlayerId,
    pub role: Role,
    /// Present once the options are on the table; every device shuffles them from this seed.
    pub options_seed: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Phase {
    ChoosingCategory {
        final_question: bool,
    },
    Asking {
        ask: Ask,
    },
    Revealed {
        ask: Ask,
        chosen: Option<u8>,
    },
    StealWindow {
        ask: Ask,
        candidates: Vec<PlayerId>,
    },
    /// Judged as a miss while still covered: the table gets to see the answer before moving on.
    Missed {
        ask: Ask,
    },
    Finished {
        winner: PlayerId,
    },
}

impl Phase {
    pub fn ask(&self) -> Option<&Ask> {
        match self {
            Phase::Asking { ask }
            | Phase::Revealed { ask, .. }
            | Phase::StealWindow { ask, .. }
            | Phase::Missed { ask } => Some(ask),
            Phase::ChoosingCategory { .. } | Phase::Finished { .. } => None,
        }
    }
}

/// Everything on the table at one moment. This is what undo goes back to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Table {
    pub players: Vec<Player>,
    pub turn: usize,
    pub phase: Phase,
    pub jokers_enabled: bool,
    pub joker_used_this_turn: bool,
}

impl Table {
    pub fn current(&self) -> &Player {
        &self.players[self.turn]
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }

    /// Whether the player whose turn it is could play this joker right now.
    pub fn can_use(&self, joker: Joker) -> bool {
        let Phase::Asking { ask } = &self.phase else {
            return false;
        };
        self.jokers_enabled
            && !self.joker_used_this_turn
            && !ask.final_question
            && ask.role == Role::Turn
            && self.current().has_joker(joker)
            && match joker {
                Joker::Swap | Joker::Pass => true,
                Joker::ThreeOptions => ask.options_seed.is_none(),
                Joker::Steal => false,
            }
    }

    /// Who could steal the open question if it were missed without uncovering the answer.
    pub fn potential_thieves(&self) -> Vec<PlayerId> {
        let Phase::Asking { ask } = &self.phase else {
            return Vec::new();
        };
        if !self.jokers_enabled || ask.final_question || ask.role != Role::Turn {
            return Vec::new();
        }
        self.players
            .iter()
            .filter(|p| p.id != ask.answerer && p.has_joker(Joker::Steal))
            .map(|p| p.id)
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    table: Table,
    history: Vec<Table>,
}

impl Deref for GameState {
    type Target = Table;

    fn deref(&self) -> &Table {
        &self.table
    }
}

impl GameState {
    pub fn new(players: Vec<NewPlayer>, jokers_enabled: bool) -> Result<Self, GameError> {
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&players.len()) {
            return Err(GameError::PlayerCount);
        }
        let players = players
            .into_iter()
            .zip(0..)
            .map(|(p, id)| Player {
                id: PlayerId(id),
                name: p.name,
                difficulty: p.difficulty,
                wedges: BTreeSet::new(),
                jokers: if jokers_enabled {
                    vec![Joker::Swap, Joker::ThreeOptions]
                } else {
                    Vec::new()
                },
                hit_streak: 0,
                miss_streak: 0,
                skips_next_turn: false,
            })
            .collect();
        Ok(Self::from_table(Table {
            players,
            turn: 0,
            phase: Phase::ChoosingCategory {
                final_question: false,
            },
            jokers_enabled,
            joker_used_this_turn: false,
        }))
    }

    pub fn from_table(table: Table) -> Self {
        GameState {
            table,
            history: Vec::new(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub(crate) fn table_mut(&mut self) -> &mut Table {
        &mut self.table
    }

    pub(crate) fn remember(&mut self) {
        if self.history.len() == MAX_HISTORY {
            self.history.remove(0);
        }
        self.history.push(self.table.clone());
    }

    pub(crate) fn undo(&mut self) -> Result<(), GameError> {
        self.table = self.history.pop().ok_or(GameError::NothingToUndo)?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    PickCategory {
        category: Category,
        for_wedge: bool,
    },
    ToggleWedge,
    EnterCenter,
    CancelQuestion,
    UseJoker {
        joker: Joker,
    },
    PassTo {
        player: PlayerId,
    },
    ChooseOption {
        index: u8,
    },
    Reveal,
    Judge {
        correct: bool,
    },
    Steal {
        player: PlayerId,
    },
    CloseSteal,
    Continue,
    GiveTurnTo {
        player: PlayerId,
    },
    /// Moves someone to another place in the order of play. The turn stays with whoever has it.
    MovePlayer {
        player: PlayerId,
        to: usize,
    },
    DiscardQuestion,
    Undo,
}

/// What chance decided for one action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fate {
    /// Required when [`needs_question`](crate::needs_question) asks for one.
    pub question: Option<QuestionId>,
    /// The joker won if this action completes a streak.
    pub joker: Option<Joker>,
    pub options_seed: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    QuestionOpened {
        category: Category,
    },
    QuestionReplaced,
    QuestionClosed,
    OptionsShown,
    AnswerRevealed,
    Judged {
        player: PlayerId,
        correct: bool,
    },
    WedgeWon {
        player: PlayerId,
        category: Category,
    },
    JokerWon {
        player: PlayerId,
        joker: Joker,
        comeback: bool,
    },
    JokerUsed {
        player: PlayerId,
        joker: Joker,
    },
    QuestionPassed {
        from: PlayerId,
        to: PlayerId,
    },
    StealOpened {
        candidates: Vec<PlayerId>,
    },
    StealClosed,
    QuestionStolen {
        by: PlayerId,
    },
    WillSkipTurn {
        player: PlayerId,
    },
    TurnSkipped {
        player: PlayerId,
    },
    TurnChanged {
        player: PlayerId,
    },
    CenterIsFree,
    FinalQuestion {
        active: bool,
    },
    GameWon {
        player: PlayerId,
    },
    Undone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GameError {
    #[error("the game needs between 2 and 8 players")]
    PlayerCount,
    #[error("that cannot be done at this point of the game")]
    WrongPhase,
    #[error("no such player")]
    UnknownPlayer,
    #[error("no such option")]
    UnknownOption,
    #[error("that joker cannot be used now")]
    JokerUnavailable,
    #[error("a question had to be drawn for this action")]
    MissingQuestion,
    #[error("there is nothing to undo")]
    NothingToUndo,
}
