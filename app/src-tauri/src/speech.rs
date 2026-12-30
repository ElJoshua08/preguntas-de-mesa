//! The app's own voice, which travels inside it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use tauri::State;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Response;
use voice::{Model, SAMPLE_RATE, Speech, Voice};

use crate::Failure;

macro_rules! model_file {
    ($name:literal) => {
        include_bytes!(concat!("../voice-model/", $name))
    };
}

const MODEL: Model = Model {
    duration_predictor: model_file!("duration_predictor.int8.onnx"),
    text_encoder: model_file!("text_encoder.int8.onnx"),
    vector_estimator: model_file!("vector_estimator.int8.onnx"),
    vocoder: model_file!("vocoder.int8.onnx"),
    characters: model_file!("unicode_indexer.bin"),
    styles: model_file!("voice.bin"),
};

/// Nobody is waiting to hear anything. Readings are numbered from 1.
const SILENCE: u32 = 0;

#[derive(Default)]
pub struct Speaker {
    voice: OnceLock<Option<Mutex<Voice>>>,
    /// The latest reading asked for. The earlier ones are abandoned halfway.
    wanted: AtomicU32,
}

impl Speaker {
    /// Waits for the model if it is still loading.
    fn voice(&self) -> Option<&Mutex<Voice>> {
        self.voice
            .get_or_init(|| match Voice::new(&MODEL) {
                Ok(voice) => Some(Mutex::new(voice)),
                Err(error) => {
                    eprintln!("the app's voice cannot be used: {error}");
                    None
                }
            })
            .as_ref()
    }

    fn say(&self, id: u32, text: &str) -> Option<Speech> {
        let mut voice = self.voice()?.lock().unwrap_or_else(PoisonError::into_inner);
        let wanted = || self.wanted.load(Ordering::Relaxed) == id;
        voice.say(text, wanted).unwrap_or_else(|error| {
            eprintln!("a text could not be read: {error}");
            None
        })
    }
}

/// Loads the model in the background, so the first question does not wait for it.
pub fn start() -> Arc<Speaker> {
    let speaker = Arc::new(Speaker::default());
    let loading = speaker.clone();
    std::thread::spawn(move || {
        loading.voice();
    });
    speaker
}

#[tauri::command]
pub async fn voice_ready(speaker: State<'_, Arc<Speaker>>) -> Result<bool, Failure> {
    let speaker = speaker.inner().clone();
    Ok(spawn_blocking(move || speaker.voice().is_some())
        .await
        .unwrap_or(false))
}

/// Little-endian: the sample rate, the number of words, when each one starts and the samples.
#[tauri::command]
pub async fn say(
    speaker: State<'_, Arc<Speaker>>,
    id: u32,
    text: String,
) -> Result<Response, Failure> {
    speaker.wanted.store(id, Ordering::Relaxed);
    let speaker = speaker.inner().clone();
    let speech = spawn_blocking(move || speaker.say(id, &text))
        .await
        .ok()
        .flatten()
        .ok_or(Failure("silent"))?;
    let mut bytes = Vec::with_capacity(8 + speech.word_starts.len() * 4 + speech.samples.len() * 2);
    bytes.extend(SAMPLE_RATE.to_le_bytes());
    bytes.extend((speech.word_starts.len() as u32).to_le_bytes());
    bytes.extend(speech.word_starts.iter().flat_map(|s| s.to_le_bytes()));
    bytes.extend(speech.samples.iter().flat_map(|s| s.to_le_bytes()));
    Ok(Response::new(bytes))
}

#[tauri::command]
pub fn hush(speaker: State<'_, Arc<Speaker>>) {
    speaker.wanted.store(SILENCE, Ordering::Relaxed);
}
