//! Takes out of the microphone what the computer itself plays, for a meeting without headphones.
//!
//! Both sounds are taken apart into pitches and moments. Where the microphone hears no more than the room gives back of
//! the computer, nothing is left. The waves themselves are not subtracted: microphone and speaker run by two clocks, and
//! a tenth of a millisecond between them is enough to spoil that.
use crate::sound::SPEECH_RATE;
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::f32::consts::PI;
use std::sync::Arc;

/// One moment is 64 milliseconds long, and the next begins 16 later.
const MOMENT: usize = 1024;
const STEP: usize = 256;
const PITCHES: usize = MOMENT / 2 + 1;
/// How much of a moment still sounds in the room at the next one.
const RINGING: f32 = 0.8;
/// The echo is taken to be this much stronger than it usually is, so that its loudest moments go too.
const SURELY: f32 = 8.0;
/// An utterance of which less than this part is kept was a rest of the echo. The speech model would make "Thank you." of it.
/// In the trials such a rest kept up to 0.19, and somebody who spoke over a loud echo 0.32 or more.
const OWN: f32 = 0.25;
/// How far the best delay must stand out from all others. In the trials it was 10 or more with an echo, and with headphones
/// 5.4 or less.
const CLEAR: f32 = 7.5;
/// Two delays that differ by less, in samples, are the same one.
const SAME: usize = 160;
/// The echo can come this much earlier or later, in samples. The two sounds reach the app on different ways.
const EARLY: usize = SPEECH_RATE as usize / 5;
const LATE: usize = SPEECH_RATE as usize * 4 / 5;
/// Less sound than this, in moments, is too little to learn from.
const LITTLE: usize = 3 * SPEECH_RATE as usize / STEP;
/// The power of a moment in which the computer plays something.
const PLAYING: f32 = 1e-3;

/// What it has learned about the room is used again when a piece has only a short word in it.
#[derive(Default)]
pub struct Echo {
    room: Option<Room>,
}

#[derive(Clone)]
struct Room {
    late: isize,
    /// How much of the power of each pitch comes back.
    share: Vec<f32>,
}

type Moments = Vec<Vec<Complex32>>;

impl Echo {
    /// The microphone without the echo. Both sounds have one channel and the rate of the speech model.
    pub fn removed(&mut self, microphone: &[f32], computer: &[f32]) -> Vec<f32> {
        let playing = computer.chunks(STEP).filter(|part| part.iter().map(|s| s * s).sum::<f32>() > PLAYING).count();
        if playing == 0 || microphone.is_empty() {
            return microphone.to_vec();
        }
        let waves = Waves::new();
        let (best, clear) = delay(microphone, computer);
        let late = match &self.room {
            _ if clear > CLEAR => best,
            // Chance does not find the same delay twice.
            Some(room) if best.abs_diff(room.late) < SAME => best,
            Some(room) if playing < LITTLE => room.late,
            _ => {
                self.room = None;
                return microphone.to_vec(); // headphones
            }
        };
        let mut heard = waves.apart(microphone);
        let power: Vec<Vec<f32>> = heard.iter().map(|m| m.iter().map(Complex32::norm_sqr).collect()).collect();
        let played = in_the_room(&waves.apart(&moved(computer, late, microphone.len())));
        let share = match &self.room {
            Some(room) if playing < LITTLE => room.share.clone(),
            _ => coming_back(&power, &played),
        };
        let echo: Vec<Vec<f32>> =
            played.iter().map(|m| m.iter().zip(&share).map(|(power, share)| power * share).collect()).collect();
        self.room = Some(Room { late, share });
        for (moment, keep) in heard.iter_mut().zip(what_stays(&power, &echo)) {
            moment.iter_mut().zip(keep).for_each(|(pitch, keep)| *pitch *= keep);
        }
        waves.together(&heard, microphone.len())
    }
}

/// How many samples later the microphone seems to hear the computer, and how far this delay stands out from all others.
fn delay(microphone: &[f32], computer: &[f32]) -> (isize, f32) {
    let size = (microphone.len().max(computer.len()) + LATE + EARLY).next_power_of_two();
    let mut plan = FftPlanner::new();
    let (there, back) = (plan.plan_fft_forward(size), plan.plan_fft_inverse(size));
    let whole = |sound: &[f32]| {
        let mut all: Vec<Complex32> = sound.iter().map(|&s| s.into()).collect();
        all.resize(size, Complex32::default());
        there.process(&mut all);
        all
    };
    let (mut both, played) = (whole(microphone), whole(computer));
    let pitch = |i: usize| i.min(size - i) as f32 * SPEECH_RATE as f32 / size as f32;
    for (i, (a, b)) in both.iter_mut().zip(played).enumerate() {
        let product = *a * b.conj();
        let used = (200.0..4000.0).contains(&pitch(i));
        *a = if used { product / (product.norm() + 1e-9) } else { Complex32::default() };
    }
    back.process(&mut both);
    let places = (size - EARLY..size).chain(0..LATE);
    let usual = (places.clone().map(|i| both[i].re.powi(2)).sum::<f32>() / (EARLY + LATE) as f32).sqrt();
    let best = places.max_by(|&a, &b| both[a].re.total_cmp(&both[b].re)).unwrap_or_default();
    let late = if best < LATE { best as isize } else { best as isize - size as isize };
    (late, both[best].re / (usual + 1e-12))
}

/// The sound shifted so that it lies under its echo.
fn moved(sound: &[f32], late: isize, length: usize) -> Vec<f32> {
    let from = |i: usize| i.checked_add_signed(-late).and_then(|j| sound.get(j)).copied().unwrap_or_default();
    (0..length).map(from).collect()
}

/// The power that the room holds at each moment: the loudest around it, dying away.
fn in_the_room(played: &Moments) -> Vec<Vec<f32>> {
    let power: Vec<Vec<f32>> = played.iter().map(|m| m.iter().map(Complex32::norm_sqr).collect()).collect();
    let mut last = vec![0.0; PITCHES];
    (0..power.len())
        .map(|t| {
            let around = &power[t.saturating_sub(1)..(t + 2).min(power.len())];
            for (f, held) in last.iter_mut().enumerate() {
                *held = around.iter().map(|m| m[f]).fold(*held * RINGING, f32::max);
            }
            last.clone()
        })
        .collect()
}

/// The usual share of each pitch, measured where the computer is loud. The middle value is not moved by a person who
/// speaks at some of these moments.
fn coming_back(heard: &[Vec<f32>], played: &[Vec<f32>]) -> Vec<f32> {
    let raw: Vec<f32> = (0..PITCHES)
        .map(|f| {
            let loud = middle(played.iter().map(|m| m[f]).collect(), 0.7);
            let moments = heard.iter().zip(played).filter(|(_, p)| p[f] > loud + 1e-9);
            middle(moments.map(|(h, p)| h[f] / p[f]).collect(), 0.5)
        })
        .collect();
    let around = |f: usize| &raw[f.saturating_sub(4)..(f + 5).min(PITCHES)];
    (0..PITCHES).map(|f| around(f).iter().sum::<f32>() / around(f).len() as f32).collect()
}

/// The value that this part of all values lies below.
fn middle(mut values: Vec<f32>, part: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let place = ((values.len() - 1) as f32 * part) as usize;
    *values.select_nth_unstable_by(place, f32::total_cmp).1
}

/// How much of each pitch and moment is kept, from 0 to 1.
fn what_stays(heard: &[Vec<f32>], echo: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let raw: Vec<Vec<f32>> = heard
        .iter()
        .zip(echo)
        .map(|(h, e)| h.iter().zip(e).map(|(h, e)| (1.0 - SURELY * e / (h + 1e-12)).max(0.0).sqrt()).collect())
        .collect();
    let left = in_speech(|t, f| heard[t][f] * raw[t][f].powi(2), raw.len());
    let echo = in_speech(|t, f| echo[t][f], raw.len());
    let sum = |of: &[f32], t: usize| of[t.saturating_sub(6)..(t + 7).min(of.len())].iter().sum::<f32>();
    let mut stays: Vec<Vec<f32>> = (0..raw.len())
        .map(|t| {
            // Where there is less left than echo, all of it is echo.
            let open = (sum(&left, t) / (sum(&echo, t) + 1e-12) - 0.5).clamp(0.0, 1.0);
            let near = &raw[t.saturating_sub(1)..(t + 2).min(raw.len())];
            (0..PITCHES).map(|f| open * near.iter().map(|m| m[f]).sum::<f32>() / 3.0).collect()
        })
        .collect();
    let left = in_speech(|t, f| heard[t][f] * stays[t][f].powi(2), raw.len());
    let heard = in_speech(|t, f| heard[t][f], raw.len());
    for (from, to) in utterances(&left) {
        if left[from..to].iter().sum::<f32>() < OWN * heard[from..to].iter().sum::<f32>() {
            stays[from.saturating_sub(6)..(to + 6).min(raw.len())].iter_mut().for_each(|moment| moment.fill(0.0));
        }
    }
    stays
}

/// Sums something up over the pitches of speech, for each moment.
fn in_speech(what: impl Fn(usize, usize) -> f32, moments: usize) -> Vec<f32> {
    let pitches = 200 * MOMENT / SPEECH_RATE as usize..4000 * MOMENT / SPEECH_RATE as usize;
    (0..moments).map(|t| pitches.clone().map(|f| what(t, f)).sum()).collect()
}

/// The stretches with sound, from one gap of a third of a second to the next.
fn utterances(power: &[f32]) -> Vec<(usize, usize)> {
    let silent = 1e-3 * middle(power.to_vec(), 0.95);
    let mut all: Vec<(usize, usize)> = Vec::new();
    for (t, _) in power.iter().enumerate().filter(|(_, p)| **p > silent) {
        match all.last_mut() {
            Some(last) if t - last.1 < 20 => last.1 = t + 1,
            _ => all.push((t, t + 1)),
        }
    }
    all
}

/// Takes a sound apart into moments and puts it together again.
struct Waves {
    window: Vec<f32>,
    there: Arc<dyn Fft<f32>>,
    back: Arc<dyn Fft<f32>>,
}

impl Waves {
    fn new() -> Self {
        let mut plan = FftPlanner::new();
        let window = (0..MOMENT).map(|i| (PI * i as f32 / MOMENT as f32).sin()).collect();
        Self { window, there: plan.plan_fft_forward(MOMENT), back: plan.plan_fft_inverse(MOMENT) }
    }

    fn apart(&self, sound: &[f32]) -> Moments {
        // One moment of silence before and after, so that every sample lies in the same number of moments.
        let at = |i: usize| i.checked_sub(MOMENT).and_then(|j| sound.get(j)).copied().unwrap_or_default();
        (0..(sound.len() + MOMENT).div_ceil(STEP))
            .map(|t| {
                let mut moment: Vec<Complex32> =
                    self.window.iter().enumerate().map(|(i, w)| (w * at(t * STEP + i)).into()).collect();
                self.there.process(&mut moment);
                moment.truncate(PITCHES);
                moment
            })
            .collect()
    }

    fn together(&self, moments: &Moments, length: usize) -> Vec<f32> {
        let mut sound = vec![0.0; moments.len() * STEP + MOMENT];
        for (t, half) in moments.iter().enumerate() {
            let mut whole = half.clone();
            whole.extend(half[1..PITCHES - 1].iter().rev().map(Complex32::conj)); // the sound has no imaginary part
            self.back.process(&mut whole);
            for ((s, w), v) in sound[t * STEP..].iter_mut().zip(&self.window).zip(whole) {
                *s += w * v.re;
            }
        }
        // The squared windows of all moments over one sample sum up to half their number.
        let scale = 1.0 / (MOMENT as f32 * (MOMENT / STEP) as f32 / 2.0);
        sound.iter().skip(MOMENT).take(length).map(|s| s * scale).collect()
    }
}
