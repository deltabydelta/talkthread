use std::f32::consts::TAU;
use talk_core::sound::{SPEECH_RATE, loudness, to_speech};

fn tone(pitch: f32, rate: u32, seconds: f32) -> Vec<f32> {
    (0..(rate as f32 * seconds) as usize).map(|i| 0.5 * (TAU * pitch * i as f32 / rate as f32).sin()).collect()
}

fn strength(sound: &[f32]) -> f32 {
    let middle = &sound[sound.len() / 4..sound.len() * 3 / 4];
    (middle.iter().map(|s| s * s).sum::<f32>() / middle.len() as f32).sqrt()
}

#[test]
fn a_tone_keeps_its_length_pitch_and_strength() {
    for rate in [16000, 24000, 44100, 48000, 96000] {
        let made = to_speech(&tone(440.0, rate, 1.0), 1, rate);
        assert!(made.len().abs_diff(SPEECH_RATE as usize) < 4, "{rate}: {}", made.len());
        let wanted = tone(440.0, SPEECH_RATE, 1.0);
        for i in 4000..12000 {
            assert!((made[i] - wanted[i]).abs() < 0.01, "{rate}: sample {i} is {} and not {}", made[i], wanted[i]);
        }
    }
}

#[test]
fn a_tone_too_high_for_speech_does_not_fold_back() {
    assert!(strength(&to_speech(&tone(11000.0, 48000, 1.0), 1, 48000)) < 0.005);
}

#[test]
fn both_sides_are_mixed() {
    let both: Vec<f32> = tone(300.0, 16000, 0.5).into_iter().flat_map(|s| [s, 0.0]).collect();
    assert!((strength(&to_speech(&both, 2, 16000)) - 0.5 * 0.5 / 2f32.sqrt()).abs() < 0.002);
    assert!(to_speech(&[], 2, 48000).is_empty());
}

#[test]
fn loudness_runs_from_silence_to_a_loud_voice() {
    assert_eq!(loudness(&[]), 0.0);
    assert!(loudness(&[0.0005; 100]) < 0.05);
    assert!((0.3..0.95).contains(&loudness(&tone(200.0, 16000, 0.1).iter().map(|s| s * 0.1).collect::<Vec<_>>())));
    assert_eq!(loudness(&[1.0; 100]), 1.0);
}
