//! Writes down speech with Whisper, an open model on this computer.
//!
//! It runs apart from the app: a fault in it cannot take the app along, and its memory is free again as soon as it ends.
//! For each recording it reads one line of JSON, `{"samples": N, "language": "en", "words": ["Windkessel"]}`, and then N
//! samples as 32 bit numbers, 16000 a second. It answers with one line, `{"text": "...", "language": "en"}`. The sound
//! never becomes a file. With `"parts": true`, for a piece of a long recording, the answer also has each utterance
//! with the second where it begins: `"parts": [{"from": 0.4, "text": "..."}]`.
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::io::{BufRead, Read, Write, stdin, stdout};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams,
};

/// Whisper wants at least a second of sound.
const SHORTEST: usize = 17600;
/// Seconds before and after speech that are kept, because a word can begin or end softly.
const AROUND: f32 = 0.2;
/// A longer pause than this, in seconds, ends an utterance.
const PAUSE: f32 = 0.8;

type Tried<T> = Result<T, Box<dyn Error>>;

#[derive(Deserialize)]
struct Asked {
    samples: usize,
    /// Two letters, or "auto" to find it out.
    language: String,
    #[serde(default)]
    words: Vec<String>,
    #[serde(default)]
    parts: bool,
}

#[derive(Serialize)]
struct Answer {
    text: String,
    language: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct Part {
    from: f32,
    text: String,
}

fn main() -> Tried<()> {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let [speech, silence] = files.as_slice() else {
        return Err(
            "Usage: ears SPEECH_MODEL SILENCE_MODEL, then one JSON line and the samples for each recording".into()
        );
    };
    whisper_rs::install_logging_hooks(); // the engine's own messages would end up among the answers
    for file in [speech, silence] {
        if !std::path::Path::new(file).is_file() {
            return Err(format!("The speech model is missing: {file}").into());
        }
    }
    let mut ear = WhisperVadContext::new(silence, WhisperVadContextParams::new())?;
    let mut how = WhisperContextParameters::new();
    how.use_gpu(true).flash_attn(true);
    let whisper = WhisperContext::new_with_params(speech, how)?;
    let mut state = whisper.create_state()?;
    let (mut input, mut out) = (stdin().lock(), stdout().lock());
    writeln!(out, r#"{{"ready":true}}"#)?;
    out.flush()?;
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 {
        let asked: Asked = serde_json::from_str(&line)?;
        line.clear();
        let mut bytes = vec![0; asked.samples * 4];
        input.read_exact(&mut bytes)?;
        let (four, _) = bytes.as_chunks::<4>();
        let sound: Vec<f32> = four.iter().map(|b| f32::from_le_bytes(*b)).collect();
        writeln!(out, "{}", serde_json::to_string(&hear(&mut ear, &mut state, &sound, &asked)?)?)?;
        out.flush()?;
    }
    Ok(())
}

fn hear(ear: &mut WhisperVadContext, state: &mut WhisperState, sound: &[f32], asked: &Asked) -> Tried<Answer> {
    let mut answer = Answer { text: String::new(), language: asked.language.clone(), parts: Vec::new() };
    if sound.is_empty() {
        return Ok(answer);
    }
    let speech = ear.segments_from_samples(WhisperVadParams::new(), sound)?;
    if speech.num_segments() == 0 {
        return Ok(answer); // Whisper would make up words, such as "Thank you."
    }
    if !asked.parts {
        (answer.text, answer.language) = write(state, sound, asked)?;
        return Ok(answer);
    }
    // Over a long pause Whisper runs two sentences together or makes up words, so each utterance is written alone.
    let mut utterances: Vec<(f32, f32)> = Vec::new();
    for (from, to) in speech.map(|s| (s.start / 100.0 - AROUND, s.end / 100.0 + AROUND)) {
        match utterances.last_mut() {
            Some(last) if from - last.1 < PAUSE => last.1 = to,
            _ => utterances.push((from.max(0.0), to)),
        }
    }
    for (from, to) in utterances {
        let place = |seconds: f32| ((seconds * 16000.0) as usize).min(sound.len());
        let (text, language) = write(state, &sound[place(from)..place(to)], asked)?;
        answer.language = language;
        answer.parts.push(Part { from, text });
    }
    answer.text = answer.parts.iter().map(|part| part.text.as_str()).collect::<Vec<_>>().join(" ");
    Ok(answer)
}

/// The words and their language.
fn write(state: &mut WhisperState, sound: &[f32], asked: &Asked) -> Tried<(String, String)> {
    let mut sound = sound.to_vec();
    if sound.len() < SHORTEST {
        sound.resize(SHORTEST, 0.0);
    }
    let mut order = FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 });
    let known = whisper_rs::get_lang_id(&asked.language).is_some();
    order.set_language(Some(if known { &asked.language } else { "auto" }));
    order.set_print_progress(false);
    order.set_no_context(true); // what was said before belongs to another text
    if !asked.words.is_empty() {
        order.set_initial_prompt(&format!("Glossary: {}.", asked.words.join(", ")));
    }
    // Time marks stay on although nobody sees them: without them Whisper repeated one sentence over and over.
    state.full(order, &sound)?;
    let parts: Result<Vec<String>, _> = state.as_iter().map(|p| p.to_str_lossy().map(|t| t.into_owned())).collect();
    let language = whisper_rs::get_lang_str(state.full_lang_id_from_state()).unwrap_or_default();
    Ok((parts?.concat().trim().to_owned(), language.to_owned()))
}
