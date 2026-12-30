//! Rules of the game. No I/O and no randomness: whatever is left to chance comes in as [`Fate`].

mod model;
mod rules;

pub use model::*;
pub use rules::{apply, needs_question};
