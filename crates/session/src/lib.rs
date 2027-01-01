//! A game being played: the rules plus the questions and the dice. The app and the server both run
//! this, so a game behaves the same with one phone or with several.

mod access;
mod view;

use game_core::{
    Action, Event, Fate, GameError, GameState, Joker, NewPlayer, Phase, QuestionId,
    STARTING_JOKERS, Table, apply, needs_question,
};
use questions::{Question, Store, StoreError};
use rand::RngExt;
use serde::{Deserialize, Serialize};

pub use access::Viewer;
pub use view::{AnswerView, GameView, PhaseView, PlayerView, QuestionView};

const MAX_NAME_CHARS: usize = 14;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    pub players: Vec<NewPlayer>,
    pub jokers: bool,
}

impl Setup {
    /// Trims the names and checks they can tell the players apart.
    pub fn cleaned(mut self) -> Result<Self, SessionError> {
        let mut seen = Vec::new();
        for player in &mut self.players {
            player.name = clean_name(&player.name).ok_or(SessionError::Names)?;
            let key = player.name.to_lowercase();
            if seen.contains(&key) {
                return Err(SessionError::Names);
            }
            seen.push(key);
        }
        Ok(self)
    }
}

pub fn clean_name(name: &str) -> Option<String> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Game(#[from] GameError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("there are no questions left in that category")]
    NoQuestions,
    #[error("every player needs a different name")]
    Names,
}

impl SessionError {
    /// A stable name for the interface to translate.
    pub fn code(&self) -> &'static str {
        match self {
            SessionError::Game(GameError::NothingToUndo) => "nothing_to_undo",
            SessionError::Game(GameError::JokerUnavailable) => "joker_unavailable",
            SessionError::Game(GameError::PlayerCount) => "player_count",
            SessionError::Game(_) => "not_now",
            SessionError::Store(_) => "storage",
            SessionError::NoQuestions => "no_questions",
            SessionError::Names => "names",
        }
    }
}

fn random_joker(rng: &mut impl RngExt) -> Joker {
    Joker::ALL[rng.random_range(0..Joker::ALL.len())]
}

/// All different, so nobody starts with the same one twice.
fn starting_jokers() -> Vec<Joker> {
    let mut rng = rand::rng();
    let mut hand = Vec::new();
    while hand.len() < STARTING_JOKERS {
        let joker = random_joker(&mut rng);
        if !hand.contains(&joker) {
            hand.push(joker);
        }
    }
    hand
}

#[derive(Clone, Debug)]
pub struct Session {
    state: GameState,
}

impl Session {
    pub fn new(setup: Setup) -> Result<Self, SessionError> {
        let setup = setup.cleaned()?;
        Ok(Session {
            state: GameState::new(setup.players, setup.jokers, starting_jokers)?,
        })
    }

    pub fn restore(state: GameState, store: &Store) -> Result<Self, SessionError> {
        let mut session = Session { state };
        session.drop_missing_question(store)?;
        Ok(session)
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    pub fn act(&mut self, store: &Store, action: &Action) -> Result<Vec<Event>, SessionError> {
        let mut rng = rand::rng();
        let open = self.open_question().cloned();
        let question = match needs_question(&self.state, action) {
            Some((category, difficulty)) => Some(
                store
                    .pick(category, difficulty, open.as_ref(), rng.random())?
                    .ok_or(SessionError::NoQuestions)?,
            ),
            None => None,
        };
        let fate = Fate {
            question: question.clone(),
            streak_joker: Some(random_joker(&mut rng)),
            special_joker: Some(random_joker(&mut rng)),
            options_seed: rng.random(),
            luck: rng.random(),
        };
        let (state, events) = apply(&self.state, action, &fate)?;
        if let Some(id) = &question {
            store.mark_used(id)?;
        }
        if let (Action::DiscardQuestion, Some(id)) = (action, &open) {
            store.discard(id)?;
        }
        self.state = state;
        self.drop_missing_question(store)?;
        Ok(events)
    }

    pub fn open_question(&self) -> Option<&QuestionId> {
        self.state.phase.ask().map(|ask| &ask.question)
    }

    /// Flags the open question as wrong. It stays on the table until the turn ends.
    pub fn report(&self, store: &Store) -> Result<(), SessionError> {
        let id = self.open_question().ok_or(GameError::WrongPhase)?;
        Ok(store.report(id)?)
    }

    fn content(&self, store: &Store) -> Result<Option<Question>, SessionError> {
        Ok(match self.open_question() {
            Some(id) => store.question(id)?,
            None => None,
        })
    }

    /// An app update can remove a question that a saved game had open.
    fn drop_missing_question(&mut self, store: &Store) -> Result<(), SessionError> {
        if self.open_question().is_some() && self.content(store)?.is_none() {
            let phase = Phase::ChoosingCategory {
                final_question: false,
            };
            self.state = GameState::from_table(Table {
                phase,
                ..Table::clone(&self.state)
            });
        }
        Ok(())
    }
}
