//! Leads each dictation from the key to the cursor: microphone, speech model, my words, style, paste.
//!
//! One thread does this and owns the recording. Everybody else sends it messages. It never holds a lock while it asks the
//! main thread for something, because the main thread may be waiting for the same lock.
use crate::mac::{self, Right};
use crate::recorder::{Recording, Sound};
use crate::tab::{self, Face};
use crate::{App, menu};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use talk_core::turn::{Do, Event, Turn};
use talk_core::{guard, sound, words};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const LONGEST: f32 = 600.0;
/// How often the bars on the tab move.
const FRAME: Duration = Duration::from_millis(33);
const NAP: Duration = Duration::from_secs(30);
/// Models that nobody used for this long give their memory back.
const IDLE: Duration = Duration::from_secs(300);
/// People let go of the key on their last syllable.
pub const TAIL: Duration = Duration::from_millis(200);
/// A microphone that gives nothing for this long will not start any more.
const DEAF: Duration = Duration::from_secs(5);
/// A program that wants the text has asked for it by then.
const ARRIVING: Duration = Duration::from_millis(1500);
/// A program may ask twice, for example once for the look and once for the text.
const AGAIN: Duration = Duration::from_millis(400);
pub const KEPT: usize = 20;

pub enum Message {
    Event(Event),
    Written(u64, Result<Text, String>),
}

/// A finished dictation.
#[derive(Debug, Clone, Serialize)]
pub struct Text {
    pub spoken: String,
    pub written: String,
    /// Why a style was not used.
    pub remark: Option<String>,
}

struct Talk<'a> {
    app: &'a AppHandle,
    turn: Turn,
    recording: Option<(Recording, Instant)>,
    /// Counts the dictations, so that the words of one that was thrown away are not inserted later.
    number: u64,
    heard: bool,
}

pub fn lead(app: &AppHandle, inbox: &Receiver<Message>) {
    let mut talk = Talk { app, turn: Turn::default(), recording: None, number: 0, heard: false };
    loop {
        let wait = if talk.recording.is_some() { FRAME } else { NAP };
        match inbox.recv_timeout(wait) {
            Ok(Message::Event(event)) => talk.act(event, None),
            Ok(Message::Written(number, text)) if number == talk.number => talk.act(Event::Written, Some(text)),
            Ok(Message::Written(..)) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        talk.watch();
    }
}

impl Talk<'_> {
    fn act(&mut self, event: Event, text: Option<Result<Text, String>>) {
        let Some(act) = self.turn.hears(event, Instant::now()) else { return };
        match act {
            Do::Listen => self.listen(),
            Do::Write => self.write(),
            Do::Insert => self.insert(text),
            Do::Forget => {
                self.recording = None;
                self.number += 1;
                tab::show(self.app, Face::Rest);
            }
        }
        self.escape(!self.turn.resting());
        menu::refresh(self.app);
    }

    /// Escape belongs to the program in front, except while there is a dictation to throw away.
    fn escape(&self, wanted: bool) {
        let keys = self.app.global_shortcut();
        if wanted && !keys.is_registered("Escape") {
            let _ = keys.on_shortcut("Escape", |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    app.state::<App>().hears(Event::Escape);
                }
            });
        } else if !wanted && keys.is_registered("Escape") {
            let _ = keys.unregister("Escape");
        }
    }

    fn stop(&mut self, why: &str) {
        self.recording = None;
        self.turn = Turn::default();
        tab::show(self.app, Face::Say { text: why.into() });
    }

    fn listen(&mut self) {
        if std::env::var_os("TALKTHREAD_SOUND").is_none() {
            match mac::microphone() {
                Right::Given => {}
                Right::Unasked => {
                    mac::ask_microphone();
                    return self.stop("Allow the microphone, then start again.");
                }
                Right::Refused => {
                    crate::open_settings(self.app);
                    return self.stop("Talkthread may not use the microphone. Settings shows how to allow it.");
                }
            }
        }
        let settings = self.app.state::<App>().settings();
        (self.number, self.heard) = (self.number + 1, false);
        match Recording::start(&settings.microphone) {
            Ok(recording) => self.recording = Some((recording, Instant::now())),
            Err(problem) => return self.stop(&problem),
        }
        // The models load while the user speaks.
        let app = self.app.clone();
        std::thread::spawn(move || {
            let state = app.state::<App>();
            let _ = state.ears.warm();
            if !settings.chosen().instruction.is_empty() && state.model.there() {
                let _ = state.editor.warm();
            }
        });
    }

    /// Looks at the recording, if there is one, and lets the models rest if there is nothing to do.
    fn watch(&mut self) {
        let state = self.app.state::<App>();
        let Some((recording, since)) = &self.recording else {
            if self.turn.resting() {
                state.ears.rest(IDLE);
                state.editor.rest(IDLE);
            }
            return;
        };
        let Some(loudness) = recording.loudness() else {
            if since.elapsed() > DEAF {
                self.stop("The microphone gives no sound.");
                self.escape(false);
            }
            return;
        };
        let _ = self.app.emit_to(tab::NAME, "loudness", loudness);
        let end = recording.seconds() >= LONGEST || recording.broken();
        if !self.heard {
            // The tab comes out when the first sound is really there, so that no word is lost before it.
            self.heard = true;
            tab::show(self.app, Face::Listen { style: state.settings().chosen().name });
        }
        if end {
            self.act(Event::Full, None);
        }
    }

    fn write(&mut self) {
        tab::show(self.app, Face::Write);
        let Some((recording, _)) = self.recording.take() else { return };
        std::thread::sleep(TAIL);
        let (sound, number, app) = (recording.finish(), self.number, self.app.clone());
        std::thread::spawn(move || {
            let state = app.state::<App>();
            state.tell(Message::Written(number, written(&state, &sound)));
        });
    }

    fn insert(&self, text: Option<Result<Text, String>>) {
        let text = match text {
            Some(Ok(text)) => text,
            Some(Err(problem)) => return tab::show(self.app, Face::Say { text: problem }),
            None => return,
        };
        self.app.state::<App>().keep(text.clone());
        let waits = if mac::secret_field() {
            Some("The cursor is in a password field. The text waits in the clipboard.")
        } else if !mac::may_insert() {
            mac::ask_insert();
            Some("Press ⌘V to insert the text. Settings shows how to allow it for the next time.")
        } else {
            None
        };
        if let Some(waits) = waits {
            tab::show(self.app, Face::Say { text: waits.into() });
            let _ = self.app.run_on_main_thread(move || mac::copy(&text.written));
            return;
        }
        let app = self.app.clone();
        std::thread::spawn(move || insert(&app, &text));
    }
}

/// Asks the speech model. With `parts` the answer has the sentences one by one, with their times.
pub fn understood(state: &App, samples: &[f32], parts: bool) -> Result<Value, String> {
    let settings = state.settings();
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let language = if settings.language.is_empty() { mac::language() } else { settings.language.clone() };
    let question =
        json!({ "samples": samples.len(), "language": language, "words": settings.my_words, "parts": parts });
    let limit = Duration::from_secs(60) + Duration::from_secs(samples.len() as u64 / u64::from(sound::SPEECH_RATE));
    state.ears.ask(&question, &bytes, limit)
}

/// Turns a recording into the text that goes to the cursor.
pub fn written(state: &App, heard: &Sound) -> Result<Text, String> {
    let settings = state.settings();
    let answer = understood(state, &sound::to_speech(&heard.samples, heard.channels, heard.rate), false)?;
    let (text, language) = (answer["text"].as_str().unwrap_or(""), answer["language"].as_str().unwrap_or(""));
    let spoken = words::with_my_words(&words::without_fillers(text, language), &settings.my_words);
    if spoken.trim().is_empty() {
        return Err("I heard no words.".into());
    }
    let style = settings.chosen();
    let as_spoken = |remark: Option<String>| Text { spoken: spoken.clone(), written: spoken.clone(), remark };
    if style.instruction.trim().is_empty() {
        return Ok(as_spoken(None));
    }
    if !state.model.there() {
        return Ok(as_spoken(Some("The styles need a model that is not here yet. Download it in Settings.".into())));
    }
    let question = json!({ "instruction": style.instruction, "text": spoken });
    let styled = state.editor.ask(&question, &[], Duration::from_secs(60)).and_then(|answer| {
        let text = answer["text"].as_str().unwrap_or_default().to_owned();
        match answer["problem"].as_str().or_else(|| guard::problem(&spoken, &text)) {
            Some(problem) => Err(problem.to_owned()),
            None => Ok(text),
        }
    });
    Ok(match styled {
        Ok(written) => Text { spoken, written, remark: None },
        Err(problem) => as_spoken(Some(format!("{problem}, so your own words were inserted."))),
    })
}

fn insert(app: &AppHandle, text: &Text) {
    // The next dictation then does not stick to this one.
    let space = if text.written.contains('\n') { "" } else { " " };
    let (whole, (to, from)) = (format!("{}{space}", text.written), std::sync::mpsc::channel());
    let _ = app.run_on_main_thread(move || {
        let _ = to.send(mac::paste(&whole));
    });
    let Ok((read, number)) = from.recv() else { return };
    let start = Instant::now();
    while !read.load(Ordering::Acquire) && start.elapsed() < ARRIVING {
        std::thread::sleep(Duration::from_millis(15));
    }
    let arrived = read.load(Ordering::Acquire);
    match (&text.remark, arrived) {
        (_, false) => {
            let waits = "No place to type was found. The text waits in the clipboard: press\u{a0}⌘V.";
            tab::show(app, Face::Say { text: waits.into() });
        }
        (Some(remark), true) => tab::show(app, Face::Say { text: remark.clone() }),
        (None, true) => tab::show(app, Face::Rest),
    }
    std::thread::sleep(AGAIN);
    let _ = app.run_on_main_thread(move || mac::settle(number, arrived));
}
