//! The microphone, and the sound of the Mac itself. A recording lives in memory only and is gone as soon as its words are
//! written down.
use crate::mac::sound::{Tap, clock};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use talk_core::pieces::{Bit, Track};

/// What the loudness is measured over.
const MOMENT: f32 = 0.05;

#[derive(Default)]
struct Heard {
    samples: Vec<f32>,
    /// The place and the time where each bit of it began.
    times: Vec<(usize, f64)>,
    broken: bool,
}

impl Heard {
    fn take(&mut self, at: f64, new: impl Iterator<Item = f32>) {
        self.times.push((self.samples.len(), at));
        self.samples.extend(new);
    }
}

pub struct Recording {
    heard: Arc<Mutex<Heard>>,
    channels: usize,
    rate: u32,
    /// Sound comes in until this is dropped. A trial from a file has none.
    _stream: Option<cpal::Stream>,
    tap: Option<Tap>,
}

pub struct Sound {
    pub samples: Vec<f32>,
    pub channels: usize,
    pub rate: u32,
}

impl Recording {
    /// Starts to listen. An empty name, or one that is not plugged in, means the microphone that the computer uses.
    pub fn start(name: &str) -> Result<Self, String> {
        if let Some(file) = std::env::var_os("TALKTHREAD_SOUND") {
            return Self::pretend(&std::fs::read(file).map_err(|e| e.to_string())?);
        }
        let host = cpal::default_host();
        let named = host.input_devices().ok().and_then(|mut all| all.find(|d| !name.is_empty() && called(d) == name));
        let device = named.or_else(|| host.default_input_device()).ok_or("There is no microphone")?;
        Self::open(&device)
    }

    /// Listens to everything that the Mac plays. macOS asks the user at the first time, and this may wait for the answer.
    pub fn of_the_mac() -> Result<Self, String> {
        if let Some(file) = std::env::var_os("TALKTHREAD_MAC_SOUND") {
            return Self::pretend(&std::fs::read(file).map_err(|e| e.to_string())?);
        }
        let heard = Arc::new(Mutex::new(Heard::default()));
        let into = Arc::clone(&heard);
        let tap = Tap::new(Box::new(move |new, at| held(&into).take(at, new.iter().copied())))?;
        tap.start()?;
        Ok(Self { heard, channels: tap.channels, rate: tap.rate, _stream: None, tap: Some(tap) })
    }

    fn open(device: &cpal::Device) -> Result<Self, String> {
        let config = device.default_input_config().map_err(|e| format!("The microphone does not answer: {e}"))?;
        let heard = Arc::new(Mutex::new(Heard::default()));
        let stream = match config.sample_format() {
            SampleFormat::F32 => listen::<f32>(device, &config, &heard),
            SampleFormat::I16 => listen::<i16>(device, &config, &heard),
            SampleFormat::I32 => listen::<i32>(device, &config, &heard),
            other => return Err(format!("The microphone uses a form of sound that is not known here: {other}")),
        };
        let stream =
            stream.and_then(|s| s.play().map(|()| s)).map_err(|e| format!("The microphone is not free: {e}"))?;
        Ok(Self {
            heard,
            channels: config.channels().into(),
            rate: config.sample_rate(),
            _stream: Some(stream),
            tap: None,
        })
    }

    /// For trials: a WAV file with one channel, 16 bits and 16000 samples a second comes in as fast as speech would.
    fn pretend(file: &[u8]) -> Result<Self, String> {
        let start = file.windows(4).position(|w| w == b"data").ok_or("The trial sound is no WAV file")? + 8;
        let (pairs, _) = file.get(start..).unwrap_or_default().as_chunks::<2>();
        let samples: Vec<f32> = pairs.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect();
        let heard = Arc::new(Mutex::new(Heard::default()));
        let into = Arc::downgrade(&heard);
        std::thread::spawn(move || {
            let (mut at, mut samples) = (clock(), samples.into_iter().chain(std::iter::repeat(0.0)));
            while let Some(heard) = into.upgrade() {
                while at + 0.02 <= clock() {
                    held(&heard).take(at, samples.by_ref().take(320));
                    at += 0.02;
                }
                drop(heard);
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        Ok(Self { heard, channels: 1, rate: 16000, _stream: None, tap: None })
    }

    pub fn seconds(&self) -> f32 {
        held(&self.heard).samples.len() as f32 / (self.channels as f32 * self.rate as f32)
    }

    /// How loud it is now, or nothing as long as the microphone has not given any sound yet.
    pub fn loudness(&self) -> Option<f32> {
        let heard = held(&self.heard);
        let moment = (MOMENT * self.rate as f32) as usize * self.channels;
        let last = &heard.samples[heard.samples.len().saturating_sub(moment)..];
        (!last.is_empty()).then(|| talk_core::sound::loudness(last))
    }

    /// Whether it has to be started again, for example because the microphone was unplugged.
    pub fn broken(&self) -> bool {
        held(&self.heard).broken || self.tap.as_ref().is_some_and(Tap::stale)
    }

    pub fn finish(self) -> Sound {
        Sound { samples: std::mem::take(&mut held(&self.heard).samples), channels: self.channels, rate: self.rate }
    }

    /// Takes out what has come in since the last time.
    pub fn drain(&self) -> Vec<Bit> {
        let (mut samples, times) = {
            let mut heard = held(&self.heard);
            (std::mem::take(&mut heard.samples), std::mem::take(&mut heard.times))
        };
        let mut bits: Vec<Bit> =
            times.into_iter().rev().map(|(place, at)| Bit { at, samples: samples.split_off(place) }).collect();
        bits.reverse();
        bits
    }

    /// A track for what `drain` gives from this moment on.
    pub fn track(&self, from: f64) -> Track {
        Track::new(self.channels, self.rate, from)
    }
}

fn listen<T>(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    heard: &Arc<Mutex<Heard>>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let (into, lost) = (Arc::clone(heard), Arc::clone(heard));
    let take = move |new: &[T], about: &cpal::InputCallbackInfo| {
        let at = about.timestamp().capture.saturating_duration_since(cpal::StreamInstant::ZERO).as_secs_f64();
        held(&into).take(at, new.iter().map(|&s| f32::from_sample(s)));
    };
    let fail = move |problem: cpal::Error| {
        if matches!(problem.kind(), cpal::ErrorKind::DeviceNotAvailable) {
            held(&lost).broken = true;
        }
    };
    device.build_input_stream((*config).into(), take, fail, None)
}

/// The names of all microphones.
pub fn microphones() -> Vec<String> {
    let Ok(devices) = cpal::default_host().input_devices() else { return Vec::new() };
    let mut names: Vec<String> = devices.map(|d| called(&d)).filter(|name| !name.is_empty()).collect();
    names.dedup();
    names
}

fn called(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_owned()).unwrap_or_default()
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}
