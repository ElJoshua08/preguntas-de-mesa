use std::collections::BTreeSet;

use game_core::{Action, Phase, PlayerId, Table};

/// A device and the players it speaks for. A single phone speaks for everybody.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Viewer {
    pub controls: BTreeSet<PlayerId>,
    pub host: bool,
}

impl Viewer {
    pub fn single_phone(table: &Table) -> Self {
        Viewer {
            controls: table.players.iter().map(|p| p.id).collect(),
            host: true,
        }
    }

    fn controls_any(&self, players: &[PlayerId]) -> bool {
        players.iter().any(|p| self.controls.contains(p))
    }

    fn controls_rival_of(&self, player: PlayerId) -> bool {
        self.controls.iter().any(|p| *p != player)
    }

    /// Whether this device may hold the answer: once it is uncovered, or if nobody using it has to
    /// answer, now or by stealing.
    pub fn knows_answer(&self, table: &Table) -> bool {
        match &table.phase {
            Phase::Revealed { .. } | Phase::Missed { .. } => true,
            Phase::Asking { ask } => {
                !self.controls.is_empty()
                    && !self.controls.contains(&ask.answerer)
                    && !self.controls_any(&table.potential_thieves())
            }
            Phase::StealWindow { ask, candidates } => {
                !self.controls.is_empty()
                    && !self.controls.contains(&ask.answerer)
                    && !self.controls_any(candidates)
            }
            Phase::ChoosingCategory { .. } | Phase::Finished { .. } => false,
        }
    }

    pub fn may(&self, table: &Table, action: &Action) -> bool {
        let current = table.current().id;
        let own_turn = self.host || self.controls.contains(&current);
        let answerer = table.phase.ask().map_or(current, |ask| ask.answerer);
        match action {
            // The rivals choose the colour of the final question.
            Action::PickCategory { .. }
                if table.phase
                    == (Phase::ChoosingCategory {
                        final_question: true,
                    }) =>
            {
                self.host || self.controls_rival_of(current)
            }
            Action::PickCategory { .. }
            | Action::ToggleWedge
            | Action::EnterCenter
            | Action::CancelQuestion
            | Action::UseJoker { .. }
            | Action::UseJokerOn { .. }
            | Action::GiveTurnTo { .. }
            | Action::MovePlayer { .. } => own_turn,
            Action::ChooseOption { .. } => self.host || self.controls.contains(&answerer),
            // The table decides, not whoever is answering.
            Action::Reveal | Action::Judge { .. } => self.host || self.controls_rival_of(answerer),
            Action::Steal { player } => self.controls.contains(player),
            // The clock belongs to whoever keeps the game, not to a guest in a hurry.
            Action::CloseSteal => self.host,
            Action::Continue | Action::DiscardQuestion | Action::Undo => {
                self.host || !self.controls.is_empty()
            }
        }
    }
}
