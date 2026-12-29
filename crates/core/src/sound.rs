//! Turns what a microphone gives into what the speech model wants: one channel, 16000 samples a second.
use std::f64::consts::PI;

pub const SPEECH_RATE: u32 = 16000;

/// Crossings of zero on each side of the filter. More of them cut sharper and cost more time.
const REACH: f64 = 16.0;

pub fn to_speech(samples: &[f32], channels: usize, rate: u32) -> Vec<f32> {
    let channels = channels.max(1);
    let one: Vec<f32> = samples.chunks_exact(channels).map(|all| all.iter().sum::<f32>() / channels as f32).collect();
    if rate == SPEECH_RATE || rate == 0 || one.is_empty() {
        return one;
    }
    let shared = common_divisor(rate, SPEECH_RATE);
    let (up, down) = ((SPEECH_RATE / shared) as usize, (rate / shared) as usize);
    // A little under half of the smaller rate, so that nothing folds back into the speech.
    let cut = 0.94 * f64::min(1.0, up as f64 / down as f64);
    let half = (REACH / cut).ceil() as usize;
    // New samples fall on only `up` different places between two old ones, so each place gets its weights once.
    let filters: Vec<Vec<f32>> = (0..up).map(|place| weights(place as f64 / up as f64, half, cut)).collect();
    (0..one.len() * up / down)
        .map(|i| {
            let (at, filter) = (i * down / up, &filters[i * down % up]);
            let mut sum = 0.0;
            for (k, weight) in filter.iter().enumerate() {
                // The first weight belongs to the old sample half - 1 places before.
                if let Some(old) = (at + k + 1).checked_sub(half).and_then(|j| one.get(j)) {
                    sum += old * weight;
                }
            }
            sum
        })
        .collect()
}

/// A windowed sinc around a point that lies `place` of the way from one old sample to the next.
fn weights(place: f64, half: usize, cut: f64) -> Vec<f32> {
    let raw: Vec<f64> = (0..2 * half)
        .map(|k| {
            let far = k as f64 + 1.0 - half as f64 - place;
            let window = (PI * far / (2.0 * half as f64)).cos().powi(2);
            let wave = if far.abs() < 1e-9 { cut } else { (PI * cut * far).sin() / (PI * far) };
            wave * window
        })
        .collect();
    let sum: f64 = raw.iter().sum();
    raw.into_iter().map(|w| (w / sum) as f32).collect()
}

fn common_divisor(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { common_divisor(b, a % b) }
}

/// How loud a short piece of sound is, from 0 for a quiet room to 1 for a loud voice.
pub fn loudness(samples: &[f32]) -> f32 {
    let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
    let decibels = 10.0 * power.max(1e-12).log10();
    ((decibels + 60.0) / 48.0).clamp(0.0, 1.0)
}
