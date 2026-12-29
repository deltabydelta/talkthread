use std::f32::consts::TAU;
use talk_core::echo::Echo;
use talk_core::sound::SPEECH_RATE;

const RATE: usize = SPEECH_RATE as usize;
const FAINT: f32 = 0.1;

/// Something like speech: a few pitches that change with every syllable, with pauses between the sentences.
fn voice(seed: u32, from: f32, to: f32, seconds: f32) -> Vec<f32> {
    let mut chance = seed;
    let mut next = move || {
        chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (chance >> 16) as f32 / 65536.0
    };
    let mut sound = vec![0.0; (seconds * RATE as f32) as usize];
    let mut at = (from * RATE as f32) as usize;
    while at < (to * RATE as f32) as usize {
        let long = (0.12 + 0.12 * next()) * RATE as f32;
        let pitch = 90.0 + 120.0 * next();
        let tones: Vec<(f32, f32)> = (1..24).map(|n| (pitch * n as f32, next().powi(3) / n as f32)).collect();
        for i in 0..long as usize {
            let shape = (std::f32::consts::PI * i as f32 / long).sin();
            let wave: f32 = tones.iter().map(|(hz, loud)| loud * (TAU * hz * i as f32 / RATE as f32).sin()).sum();
            if let Some(place) = sound.get_mut(at + i) {
                *place += 0.4 * shape * wave;
            }
        }
        at += (long * 1.1) as usize + if next() < 0.12 { RATE / 2 } else { 0 };
    }
    sound
}

/// What a microphone hears of a speaker that stands in a room and runs by another clock.
fn through_the_room(sound: &[f32], late: usize, loud: f32) -> Vec<f32> {
    let bounces = [(0, 1.0), (170, 0.5), (420, -0.35), (900, 0.25), (1700, -0.15), (3100, 0.08)];
    (0..sound.len())
        .map(|i| {
            let i = (i as f32 * 1.00005) as usize;
            bounces
                .iter()
                .filter_map(|(d, b)| i.checked_sub(late + d).map(|j| loud * b * sound[j.min(sound.len() - 1)]))
                .sum()
        })
        .collect()
}

fn decibels(sound: &[f32], from: f32, to: f32) -> f32 {
    let part = &sound[(from * RATE as f32) as usize..(to * RATE as f32) as usize];
    10.0 * (part.iter().map(|s| s * s).sum::<f32>() / part.len() as f32 + 1e-12).log10()
}

fn sum(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(a, b)| a + b).collect()
}

#[test]
fn what_the_mac_plays_goes_and_what_i_say_stays() {
    let (others, me) = (voice(1, 0.0, 10.0, 20.0), voice(2, 11.0, 19.0, 20.0));
    for (late, loud) in [(1400, 0.8), (1400, 0.2), (5600, 0.5)] {
        let echo = through_the_room(&others, late, loud);
        let clean = Echo::default().removed(&sum(&me, &echo), &others);
        assert_eq!(clean.len(), me.len());
        let less = decibels(&echo, 1.0, 9.0) - decibels(&clean, 1.0, 9.0);
        assert!(less > 15.0, "late {late}, loud {loud}: only {less:.1} dB less echo");
        // A rest of half a word is enough for the speech model to write "Thank you."
        let moments = (4..36).map(|quarter| quarter as f32 / 4.0);
        let rest = moments.map(|t| decibels(&clean, t, t + 0.25)).fold(f32::MIN, f32::max);
        assert!(rest < -60.0, "late {late}, loud {loud}: a rest of {rest:.1} dB");
        let lost = decibels(&me, 12.0, 18.0) - decibels(&clean, 12.0, 18.0);
        assert!(lost.abs() < 1.0, "late {late}, loud {loud}: my own voice changed by {lost:.1} dB");
    }
}

#[test]
fn both_can_speak_at_the_same_time() {
    let (others, me) = (voice(1, 0.0, 19.0, 20.0), voice(2, 8.0, 19.0, 20.0));
    let echo = through_the_room(&others, 1400, 0.3);
    let clean = Echo::default().removed(&sum(&me, &echo), &others);
    let lost = decibels(&me, 9.0, 18.0) - decibels(&clean, 9.0, 18.0);
    assert!(lost.abs() < 3.0, "my own voice changed by {lost:.1} dB");
}

#[test]
fn with_headphones_nothing_is_changed() {
    let (others, me) = (voice(1, 0.0, 15.0, 20.0), voice(2, 3.0, 19.0, 20.0));
    assert_eq!(Echo::default().removed(&me, &others), me);
    assert_eq!(Echo::default().removed(&me, &vec![0.0; me.len()]), me, "the Mac is silent");
    assert!(Echo::default().removed(&[], &[]).is_empty());
}

#[test]
fn a_short_word_is_recognised_by_what_was_learned_before() {
    let mut echo = Echo::default();
    let long = voice(1, 0.0, 18.0, 20.0);
    echo.removed(&through_the_room(&long, 1400, 0.6), &long);
    let short = voice(5, 2.0, 2.4, 10.0);
    let heard = through_the_room(&short, 1400, 0.6);
    let clean = echo.removed(&heard, &short);
    assert!(decibels(&heard, 2.0, 3.0) - decibels(&clean, 2.0, 3.0) > 12.0);
}

#[test]
fn a_delay_that_is_known_is_found_again_under_my_own_voice() {
    let (first, others, me) = (voice(1, 0.0, 18.0, 20.0), voice(3, 0.0, 12.0, 20.0), voice(2, 2.0, 19.0, 20.0));
    let heard = sum(&me, &through_the_room(&others, 1400, FAINT));
    assert_eq!(Echo::default().removed(&heard, &others), heard, "alone it is too faint to be sure of");
    let mut echo = Echo::default();
    echo.removed(&through_the_room(&first, 1400, 0.6), &first);
    let clean = echo.removed(&heard, &others);
    assert!(decibels(&heard, 0.3, 1.8) - decibels(&clean, 0.3, 1.8) > 12.0);
}
