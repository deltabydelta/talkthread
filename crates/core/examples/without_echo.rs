//! Takes the echo out of a WAV file, to hear or measure what the app would hand to the speech model.
//! Usage: cargo run --release -p talk-core --example without_echo microphone.wav mac.wav out.wav
//! All files have one channel, 16 bits and 16000 samples a second, and a head of 44 bytes.
//! It cuts the sound into pieces while it comes in, as the app does, and prints the sample at which each piece ends.
use std::fs;
use talk_core::echo::Echo;
use talk_core::pieces::{Bit, Track, both, end_of_piece};

/// The app looks this often, in samples.
const LOOK: usize = 800;

fn main() -> std::io::Result<()> {
    let names: Vec<String> = std::env::args().skip(1).collect();
    let [microphone, mac, out] = names.as_slice() else { panic!("three files are needed") };
    let read = |name: &str| {
        let bytes = fs::read(name)?;
        let (pairs, _) = bytes[44..].as_chunks::<2>();
        std::io::Result::Ok(pairs.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect::<Vec<_>>())
    };
    let sounds = [read(microphone)?, read(mac)?];
    let mut tracks = [(); 2].map(|()| Track::new(1, 16000, 0.0));
    let (mut echo, mut clean) = (Echo::default(), Vec::new());
    let last = sounds[0].len().div_ceil(LOOK);
    for look in 1..=last {
        for (track, sound) in tracks.iter_mut().zip(&sounds) {
            let new = sound.chunks(LOOK).nth(look - 1).unwrap_or_default().to_vec();
            let time = |look: usize| (look * LOOK) as f64 / 16000.0;
            track.hear(&[Bit { at: time(look - 1), samples: new }], time(look));
        }
        let end = end_of_piece(&both(tracks[0].loudness(), tracks[1].loudness()));
        if let Some(frames) = end.or((look == last).then_some(usize::MAX)) {
            let [heard, played] = tracks.each_mut().map(|track| track.cut(frames));
            clean.extend(echo.removed(&heard, &played));
            println!("{}", clean.len());
        }
    }
    let mut bytes = fs::read(microphone)?[..44].to_vec();
    bytes.extend(clean.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()));
    fs::write(out, bytes)
}
