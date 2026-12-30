//! A Spanish voice that runs on the phone: Supertonic 3 over ONNX Runtime.

mod synth;
mod words;

pub use synth::{Model, SAMPLE_RATE, Speech, Voice, VoiceError};
pub use words::spoken;
