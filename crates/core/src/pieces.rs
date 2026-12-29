//! Cuts a long recording into pieces that the speech model can write down, at the pauses that people make.

/// How often the loudness is measured.
pub const FRAMES_A_SECOND: usize = 20;
/// More words around a word help the model, so a piece is not shorter than this.
const SHORTEST: usize = 10 * FRAMES_A_SECOND;
/// The model takes 30 seconds at once.
const LONGEST: usize = 25 * FRAMES_A_SECOND;
/// Shorter gaps are a breath.
const PAUSE: usize = 12;
/// Below this it is quiet in any room.
const QUIET: f32 = 0.12;

/// Where the piece ends that began with the first of these frames, or nothing while it has to go on. Each frame is a
/// loudness from 0 to 1.
pub fn end_of_piece(loudness: &[f32]) -> Option<usize> {
    if loudness.len() < SHORTEST + PAUSE {
        return None;
    }
    let mut sorted = loudness.to_vec();
    sorted.sort_by(f32::total_cmp);
    let quiet = QUIET.max(sorted[sorted.len() * 9 / 10] / 2.0);
    let gaps: Vec<f32> = loudness[SHORTEST..].windows(PAUSE).map(|w| w.iter().sum::<f32>() / PAUSE as f32).collect();
    let quietest = |among: std::ops::Range<usize>| among.min_by(|&a, &b| gaps[a].total_cmp(&gaps[b]));
    // While the sound still comes in, a pause shows before it is complete. Its middle is known a little later.
    let pause = gaps.iter().position(|&loud| loud <= quiet).map(|first| first..first + PAUSE);
    let gap = match pause {
        Some(pause) if pause.end <= gaps.len() => quietest(pause),
        _ if loudness.len() >= LONGEST => quietest(0..gaps.len()),
        _ => None,
    };
    gap.map(|gap| SHORTEST + gap + PAUSE / 2)
}

/// A device may deliver its sound this much later, in seconds.
const LATE: f64 = 0.5;
/// The clocks of two devices run apart. So much of it, in seconds, does no harm.
const APART: f64 = 0.02;

/// What a device delivers at once, and when it began, in seconds on the clock of the computer.
#[derive(Debug, Clone)]
pub struct Bit {
    pub at: f64,
    pub samples: Vec<f32>,
}

/// One side of a recording, from the end of the last piece on.
pub struct Track {
    pub channels: usize,
    pub rate: u32,
    /// When the sound that is held here begins.
    pub from: f64,
    sound: Vec<f32>,
    loudness: Vec<f32>,
}

impl Track {
    pub fn new(channels: usize, rate: u32, from: f64) -> Self {
        Self { channels, rate, from, sound: Vec::new(), loudness: Vec::new() }
    }

    /// Takes what a device has delivered until now. A device that plays nothing may deliver nothing. Its silence is filled
    /// in, so that both sides of a meeting stay in step.
    pub fn hear(&mut self, new: &[Bit], now: f64) {
        for bit in new {
            let ahead = self.reached() - bit.at;
            if ahead < -APART {
                self.silence_until(bit.at);
            }
            let double = if ahead > APART { (ahead * f64::from(self.rate)) as usize * self.channels } else { 0 };
            self.sound.extend_from_slice(bit.samples.get(double..).unwrap_or_default());
        }
        self.silence_until(now - LATE);
        while let Some(frame) = self.sound.get(self.place(self.loudness.len())..self.place(self.loudness.len() + 1)) {
            self.loudness.push(crate::sound::loudness(frame));
        }
    }

    pub fn loudness(&self) -> &[f32] {
        &self.loudness
    }

    /// Takes the sound of the first frames out, or all that is there if there are fewer.
    pub fn cut(&mut self, frames: usize) -> Vec<f32> {
        let all = frames > self.loudness.len();
        let end = if all { self.sound.len() } else { self.place(frames) };
        self.loudness.drain(..frames.min(self.loudness.len()));
        let rest = self.sound.split_off(end);
        self.from += (end / self.channels) as f64 / f64::from(self.rate);
        std::mem::replace(&mut self.sound, rest)
    }

    fn reached(&self) -> f64 {
        self.from + (self.sound.len() / self.channels) as f64 / f64::from(self.rate)
    }

    fn silence_until(&mut self, time: f64) {
        let missing = ((time - self.reached()) * f64::from(self.rate)).round();
        if missing > 0.0 {
            self.sound.resize(self.sound.len() + missing as usize * self.channels, 0.0);
        }
    }

    fn place(&self, frame: usize) -> usize {
        frame * self.rate as usize / FRAMES_A_SECOND * self.channels
    }
}

/// The louder side at each moment that both sides have reached.
pub fn both(one: &[f32], other: &[f32]) -> Vec<f32> {
    one.iter().zip(other).map(|(a, b)| a.max(*b)).collect()
}
