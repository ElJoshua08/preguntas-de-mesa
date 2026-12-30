//! Needs the model: `scripts/voice-model.sh`, and then `cargo test -p voice -- --ignored`.

use std::{fs, path::PathBuf};

use voice::{Model, SAMPLE_RATE, Voice};

fn file(name: &str) -> Vec<u8> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/src-tauri/voice-model");
    fs::read(folder.join(name)).expect("run scripts/voice-model.sh first")
}

fn voice() -> Voice {
    Voice::new(&Model {
        duration_predictor: &file("duration_predictor.int8.onnx"),
        text_encoder: &file("text_encoder.int8.onnx"),
        vector_estimator: &file("vector_estimator.int8.onnx"),
        vocoder: &file("vocoder.int8.onnx"),
        characters: &file("unicode_indexer.bin"),
        styles: &file("voice.bin"),
    })
    .unwrap()
}

/// `VOICE_OUT=folder` keeps what it says as raw 16-bit mono sound.
#[test]
#[ignore = "needs the voice model"]
fn it_reads_questions() {
    let mut voice = voice();
    let questions = [
        "¿Quién hizo de Drácula en la película de 1931?",
        "¿Quién corrió los cien metros en 9,58 segundos en 2009?",
        "¿En qué ciudad española está la Alhambra?",
        "¿Qué rey sucedió a Felipe II?",
    ];
    for (i, text) in questions.into_iter().enumerate() {
        let started = std::time::Instant::now();
        let speech = voice.say(text, || true).unwrap().unwrap();
        let seconds = speech.samples.len() as f32 / SAMPLE_RATE as f32;
        println!("{seconds:.2} s of sound in {:?}", started.elapsed());
        assert!((1.0..12.0).contains(&seconds));
        assert_eq!(speech.word_starts.len(), text.split(' ').count());
        assert!(speech.samples.iter().any(|s| s.unsigned_abs() > 5_000));
        if let Ok(folder) = std::env::var("VOICE_OUT") {
            let bytes: Vec<u8> = speech
                .samples
                .iter()
                .flat_map(|s| s.to_le_bytes())
                .collect();
            fs::write(format!("{folder}/{i}.raw"), bytes).unwrap();
        }
    }
    let unheard = voice.say("¿Me oye alguien?", || false).unwrap();
    assert!(unheard.is_none(), "it stops when nobody listens");
}
