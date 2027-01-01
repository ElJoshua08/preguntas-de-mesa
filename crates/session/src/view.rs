use game_core::{Category, Difficulty, Joker, Phase, PlayerId, QuestionId, Role};
use questions::Store;
use serde::Serialize;

use crate::{Session, SessionError, Viewer};

/// The game as one device is allowed to see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub players: Vec<PlayerView>,
    pub turn: PlayerId,
    pub phase: PhaseView,
    pub final_question: bool,
    pub winner: Option<PlayerId>,
    pub question: Option<QuestionView>,
    pub jokers_enabled: bool,
    pub usable_jokers: Vec<Joker>,
    pub can_undo: bool,
    pub controls: Vec<PlayerId>,
    pub host: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseView {
    Choosing,
    Asking,
    Revealed,
    StealWindow,
    Missed,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: PlayerId,
    pub name: String,
    pub difficulty: Difficulty,
    pub wedges: Vec<Category>,
    pub jokers: Vec<Joker>,
    pub hit_streak: u8,
    pub skips_next_turn: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionView {
    pub id: QuestionId,
    pub category: Category,
    pub text: String,
    pub for_wedge: bool,
    pub special: bool,
    pub boost: Option<Joker>,
    /// Whether the player whose turn it is could still win this wedge.
    pub wedge_available: bool,
    pub answerer: PlayerId,
    pub role: Role,
    pub options: Option<Vec<String>>,
    pub chosen: Option<u8>,
    pub answer: Option<AnswerView>,
    /// While asking, who could steal it; in the steal window, who still can.
    pub thieves: Vec<PlayerId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerView {
    pub text: String,
    pub note: String,
    pub correct_option: Option<usize>,
}

impl Session {
    pub fn view(&self, store: &Store, viewer: &Viewer) -> Result<GameView, SessionError> {
        let table = self.state();
        let (phase, final_question, winner) = match &table.phase {
            Phase::ChoosingCategory { final_question } => {
                (PhaseView::Choosing, *final_question, None)
            }
            Phase::Asking { ask } => (PhaseView::Asking, ask.final_question, None),
            Phase::Revealed { ask, .. } => (PhaseView::Revealed, ask.final_question, None),
            Phase::StealWindow { .. } => (PhaseView::StealWindow, false, None),
            Phase::Missed { ask } => (PhaseView::Missed, ask.final_question, None),
            Phase::Finished { winner } => (PhaseView::Finished, false, Some(*winner)),
        };
        Ok(GameView {
            players: table
                .players
                .iter()
                .map(|p| PlayerView {
                    id: p.id,
                    name: p.name.clone(),
                    difficulty: p.difficulty,
                    wedges: p.wedges.iter().copied().collect(),
                    jokers: p.jokers.clone(),
                    hit_streak: p.hit_streak,
                    skips_next_turn: p.skips_next_turn,
                })
                .collect(),
            turn: table.current().id,
            phase,
            final_question,
            winner,
            question: self.question_view(store, viewer)?,
            jokers_enabled: table.jokers_enabled,
            usable_jokers: Joker::ALL
                .into_iter()
                .filter(|j| table.can_use(*j))
                .collect(),
            can_undo: table.can_undo(),
            controls: viewer.controls.iter().copied().collect(),
            host: viewer.host,
        })
    }

    fn question_view(
        &self,
        store: &Store,
        viewer: &Viewer,
    ) -> Result<Option<QuestionView>, SessionError> {
        let table = self.state();
        let (Some(ask), Some(question)) = (table.phase.ask(), self.content(store)?) else {
            return Ok(None);
        };
        let shuffled = ask.options_seed.map(|seed| question.options(seed));
        let answer = viewer.knows_answer(table).then(|| AnswerView {
            text: question.answer.clone(),
            note: question.note.clone(),
            correct_option: shuffled.as_ref().map(|(_, correct)| *correct),
        });
        Ok(Some(QuestionView {
            id: question.id,
            category: ask.category,
            text: question.text,
            for_wedge: ask.for_wedge,
            special: ask.special,
            boost: ask.boost,
            wedge_available: ask.role == Role::Turn
                && !ask.final_question
                && !table.current().wedges.contains(&ask.category),
            answerer: ask.answerer,
            role: ask.role,
            options: shuffled.map(|(options, _)| options),
            chosen: match &table.phase {
                Phase::Revealed { chosen, .. } => *chosen,
                _ => None,
            },
            answer,
            thieves: match &table.phase {
                Phase::StealWindow { candidates, .. } => candidates.clone(),
                _ => table.potential_thieves(),
            },
        }))
    }
}
