use std::f32::consts::TAU;

use ort::environment::Environment;
use ort::session::{Session, builder::GraphOptimizationLevel};
use ort::value::Tensor;
use rand::{RngExt, SeedableRng, rngs::StdRng};
use unicode_normalization::UnicodeNormalization;

use crate::words::spoken;

pub const SAMPLE_RATE: u32 = 44_100;

// From the model's tts.json.
const SAMPLES_PER_FRAME: usize = 512 * 6;
const LATENT_CHANNELS: usize = 24 * 6;

/// More steps sound barely better and take longer to start.
const STEPS: usize = 5;
/// Of the ten in the model: F1 to F5 and M1 to M5.
const STYLE: usize = 5;
const MAX_THREADS: usize = 4;

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("the voice model is damaged")]
    BadModel,
    #[error(transparent)]
    Runtime(#[from] ort::Error),
}

/// The files of the model, already in memory.
pub struct Model<'a> {
    pub duration_predictor: &'a [u8],
    pub text_encoder: &'a [u8],
    pub vector_estimator: &'a [u8],
    pub vocoder: &'a [u8],
    pub characters: &'a [u8],
    pub styles: &'a [u8],
}

pub struct Speech {
    /// Mono, at [`SAMPLE_RATE`].
    pub samples: Vec<i16>,
    /// When each word starts, in seconds. Estimated from their length: the model only knows the total.
    pub word_starts: Vec<f32>,
}

struct Style {
    shape: [usize; 3],
    values: Vec<f32>,
}

pub struct Voice {
    duration_predictor: Session,
    text_encoder: Session,
    vector_estimator: Session,
    vocoder: Session,
    characters: Vec<i32>,
    speech_style: Style,
    duration_style: Style,
}

impl Voice {
    pub fn new(model: &Model) -> Result<Self, VoiceError> {
        let (speech_style, duration_style) = styles(model.styles).ok_or(VoiceError::BadModel)?;
        let runtime = ort::init().with_telemetry(false).build()?;
        Ok(Voice {
            duration_predictor: session(&runtime, model.duration_predictor)?,
            text_encoder: session(&runtime, model.text_encoder)?,
            vector_estimator: session(&runtime, model.vector_estimator)?,
            vocoder: session(&runtime, model.vocoder)?,
            characters: model
                .characters
                .as_chunks()
                .0
                .iter()
                .map(|b| i32::from_le_bytes(*b))
                .collect(),
            speech_style,
            duration_style,
        })
    }

    /// Reads `text` in Spanish. Gives up with `None` as soon as `wanted` says nobody is listening.
    pub fn say(
        &mut self,
        text: &str,
        wanted: impl Fn() -> bool,
    ) -> Result<Option<Speech>, VoiceError> {
        let words = spoken(text);
        let ids = self.encode(&words.join(" "));
        let text_shape = [1, ids.len()];
        let mask_shape = [1, 1, ids.len()];
        let text_mask = vec![1f32; ids.len()];

        let text_ids = Tensor::from_array((text_shape, ids))?;
        let text_mask = Tensor::from_array((mask_shape, text_mask))?;
        let speech_style = tensor(&self.speech_style)?;
        let duration_style = tensor(&self.duration_style)?;

        let predicted = self.duration_predictor.run(ort::inputs! {
            "text_ids" => &text_ids,
            "style_dp" => &duration_style,
            "text_mask" => &text_mask,
        })?;
        let seconds = predicted["duration"]
            .try_extract_tensor::<f32>()?
            .1
            .first()
            .copied()
            .filter(|s| s.is_finite() && *s > 0.0)
            .ok_or(VoiceError::BadModel)?;
        let length = (seconds * SAMPLE_RATE as f32) as usize;
        let frames = length.div_ceil(SAMPLES_PER_FRAME).max(1);

        let encoded = self.text_encoder.run(ort::inputs! {
            "text_ids" => &text_ids,
            "style_ttl" => &speech_style,
            "text_mask" => &text_mask,
        })?;
        let text_embedding = &encoded["text_emb"];

        let latent_shape = [1, LATENT_CHANNELS, frames];
        let latent_mask = Tensor::from_array(([1, 1, frames], vec![1f32; frames]))?;
        let total_step = Tensor::from_array(([1], vec![STEPS as f32]))?;
        let mut latent = noise(LATENT_CHANNELS * frames);
        for step in 0..STEPS {
            if !wanted() {
                return Ok(None);
            }
            let noisy = Tensor::from_array((latent_shape, latent))?;
            let current_step = Tensor::from_array(([1], vec![step as f32]))?;
            let denoised = self.vector_estimator.run(ort::inputs! {
                "noisy_latent" => &noisy,
                "text_emb" => text_embedding,
                "style_ttl" => &speech_style,
                "latent_mask" => &latent_mask,
                "text_mask" => &text_mask,
                "current_step" => &current_step,
                "total_step" => &total_step,
            })?;
            latent = denoised["denoised_latent"]
                .try_extract_tensor::<f32>()?
                .1
                .to_vec();
        }
        if !wanted() {
            return Ok(None);
        }
        let latent = Tensor::from_array((latent_shape, latent))?;
        let sound = self.vocoder.run(ort::inputs! { "latent" => &latent })?;
        let wave = sound["wav_tts"].try_extract_tensor::<f32>()?.1;
        let samples = loud(&wave[..length.min(wave.len())]);
        let word_starts = word_starts(&words, &samples);
        Ok(Some(Speech {
            samples,
            word_starts,
        }))
    }

    /// The model reads Unicode directly, with accents apart from their letters.
    fn encode(&self, text: &str) -> Vec<i64> {
        let ends = text.ends_with(['.', '!', '?', ';', ':', ',', '»', ')', '"']);
        let text = format!("<es>{text}{}</es>", if ends { "" } else { "." });
        text.nfkd()
            .filter_map(|c| self.characters.get(c as usize))
            .filter(|id| **id >= 0)
            .map(|id| i64::from(*id))
            .collect()
    }
}

fn session(runtime: &Environment, model: &[u8]) -> Result<Session, VoiceError> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_THREADS));
    let builder = || -> ort::Result<Session> {
        Session::builder(runtime)?
            .with_optimization_level(GraphOptimizationLevel::All)?
            .with_intra_threads(threads)?
            // Idle threads would otherwise spin, which costs battery between questions.
            .with_intra_op_spinning(false)?
            .commit_from_memory(model)
    };
    Ok(builder()?)
}

fn tensor(style: &Style) -> Result<Tensor<f32>, VoiceError> {
    Ok(Tensor::from_array((style.shape, style.values.clone()))?)
}

/// Two arrays of three dimensions one after the other, with one style per voice: how it speaks and
/// how long it takes. The dimensions of both come first.
fn styles(file: &[u8]) -> Option<(Style, Style)> {
    let (header, values) = file.split_at_checked(6 * 8)?;
    let mut shape = [0usize; 6];
    for (size, bytes) in shape.iter_mut().zip(header.as_chunks().0) {
        *size = usize::try_from(i64::from_le_bytes(*bytes)).ok()?;
    }
    let values: Vec<f32> = values
        .as_chunks()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let [voices, a, b, _, c, d] = shape;
    let boundary = voices.checked_mul(a)?.checked_mul(b)?;
    let speech = values.get(..boundary)?;
    let duration = values.get(boundary..)?;
    let pick = |all: &[f32], rows: usize, columns: usize| {
        let size = rows.checked_mul(columns)?;
        Some(Style {
            shape: [1, rows, columns],
            values: all.chunks_exact(size.max(1)).nth(STYLE)?.to_vec(),
        })
    };
    Some((pick(speech, a, b)?, pick(duration, c, d)?))
}

/// Always the same noise, so a question always sounds the same.
fn noise(length: usize) -> Vec<f32> {
    let mut rng = StdRng::seed_from_u64(1);
    (0..length)
        .map(|_| {
            let radius = (-2.0 * (1.0 - rng.random::<f32>()).ln()).sqrt();
            radius * (TAU * rng.random::<f32>()).cos()
        })
        .collect()
}

/// The model speaks low, and this has to be heard across a table.
fn loud(wave: &[f32]) -> Vec<i16> {
    const PEAK: f32 = 0.95;
    const MAX_GAIN: f32 = 4.0;
    let peak = wave.iter().fold(0f32, |peak, s| peak.max(s.abs()));
    let gain = (PEAK / peak).min(MAX_GAIN);
    wave.iter()
        .map(|s| (s * gain * f32::from(i16::MAX)) as i16)
        .collect()
}

/// Shares out the time between the first sound and the last by the length of each word, with a
/// pause after punctuation.
fn word_starts(words: &[String], samples: &[i16]) -> Vec<f32> {
    const AUDIBLE: u16 = 600;
    let loud = |s: &i16| s.unsigned_abs() > AUDIBLE;
    let first = samples.iter().position(loud).unwrap_or(0);
    let last = samples.iter().rposition(loud).unwrap_or(samples.len());
    let weight = |word: &String| {
        let letters = word.chars().filter(|c| c.is_alphanumeric()).count();
        let pause = if word.ends_with([',', '.', ':', ';']) {
            4
        } else {
            0
        };
        (letters + 1 + pause) as f32
    };
    let total: f32 = words.iter().map(weight).sum();
    let span = last.saturating_sub(first) as f32;
    let mut before = 0.0;
    words
        .iter()
        .map(|word| {
            let start = first as f32 + span * before / total;
            before += weight(word);
            start / SAMPLE_RATE as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_start_in_order_within_the_sound() {
        let mut samples = vec![0i16; 44_100];
        samples[4_410..39_690].fill(9_000);
        let words: Vec<String> = ["¿Qué", "es,", "esto?"].map(str::to_owned).into();
        let starts = word_starts(&words, &samples);
        assert!((starts[0] - 0.1).abs() < 0.001);
        assert!(starts.is_sorted() && starts[2] < 0.9);
    }

    #[test]
    fn a_truncated_model_is_an_error() {
        assert!(styles(&[0; 12]).is_none());
        assert!(styles(&[1; 48]).is_none());
    }
}
