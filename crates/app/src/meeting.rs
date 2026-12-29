//! Leads a recording that goes on until somebody ends it: a meeting on the Mac, or a talk in the room.
//!
//! One thread listens and cuts at the pauses. A second one writes the pieces down, one after the other, and each piece is
//! in the file before the next one begins. The sound itself is never on the disk.
use crate::mac::{self, Right, sound::clock};
use crate::recorder::Recording;
use crate::tab::{self, Face};
use crate::{App, held, menu, talk};
use serde::Serialize;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use talk_core::echo::Echo;
use talk_core::minutes::{Kind, Line, Minutes, Who, clock as readable, in_order};
use talk_core::pieces::{Track, both, end_of_piece};
use talk_core::sound::{SPEECH_RATE, to_speech};
use talk_core::turn::Press;
use talk_core::words;
use tauri::{AppHandle, Emitter, Manager};

pub const WINDOW: &str = "recordings";
const FRAME: Duration = Duration::from_millis(100);
/// How often it looks whether a device is still there.
const LOOK: Duration = Duration::from_secs(1);
/// Somebody has forgotten to end it.
const NOBODY: Duration = Duration::from_secs(20 * 60);
const LOST: &str = "(This part could not be written down.)";

pub struct Desk {
    /// Where the texts lie. The user finds them there without this program.
    pub folder: PathBuf,
    running: Mutex<Option<Running>>,
    /// Why the last recording did not begin, or ended by itself.
    remark: Mutex<Option<String>>,
}

struct Running {
    now: Now,
    stop: Sender<()>,
    words: Instant,
}

/// The recording that is running, as the window shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Now {
    pub kind: Kind,
    pub file: String,
    pub lines: Vec<Line>,
    /// It listens no more and writes down the rest.
    pub ending: bool,
    pub trouble: Option<String>,
}

/// What was said between two pauses, as the speech model wants it.
struct Piece {
    /// Seconds since the recording began.
    at: f64,
    microphone: Vec<f32>,
    mac: Option<Vec<f32>>,
}

impl Desk {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, running: Mutex::default(), remark: Mutex::default() }
    }

    pub fn now(&self) -> Option<Now> {
        held(&self.running).as_ref().map(|running| running.now.clone())
    }

    pub fn remark(&self) -> Option<String> {
        held(&self.remark).clone()
    }

    /// Ends the recording. What was said is still written down.
    pub fn finish(&self) {
        if let Some(running) = held(&self.running).as_mut() {
            running.now.ending = true;
            let _ = running.stop.send(());
        }
    }

    /// The same, and waits for the last words, because the program is about to end.
    pub fn finish_now(&self, limit: Duration) {
        self.finish();
        let start = Instant::now();
        while held(&self.running).is_some() && start.elapsed() < limit {
            std::thread::sleep(FRAME);
        }
    }

    fn alter(&self, change: impl FnOnce(&mut Running)) {
        if let Some(running) = held(&self.running).as_mut() {
            change(running);
        }
    }
}

/// What the shortcut of a recording does: the same keys begin and finish it.
pub fn press(app: &AppHandle, pressed: Kind) {
    let desk = &app.state::<App>().desk;
    let running = held(&desk.running).as_ref().map(|running| (running.now.kind, running.now.ending));
    match (Press::of(pressed, running), running) {
        (Press::Begin, _) => start(app, pressed),
        (Press::Finish, _) => {
            desk.finish();
            changed(app);
        }
        (Press::Wait, Some((_, true))) => say(app, "The last recording is still being written down."),
        (Press::Wait, running) => {
            let name = running.map_or("recording", |(kind, _)| kind.in_a_sentence());
            say(app, &format!("The {name} is still being recorded. Finish it first."));
        }
    }
}

/// Shows a message, but not over a dictation.
fn say(app: &AppHandle, text: &str) {
    if !matches!(tab::now(), Face::Listen { .. } | Face::Write) {
        tab::show(app, Face::Say { text: text.to_owned() });
    }
}

/// Begins a recording, unless there is one already.
pub fn start(app: &AppHandle, kind: Kind) {
    if std::env::var_os("TALKTHREAD_SOUND").is_none() {
        match mac::microphone() {
            Right::Given => {}
            Right::Unasked => {
                mac::ask_microphone();
                return refuse(app, "Allow the microphone, then start again.");
            }
            Right::Refused => {
                return refuse(app, "Talkthread may not use the microphone. Settings shows how to allow it.");
            }
        }
    }
    let desk = &app.state::<App>().desk;
    let (stop, stopped) = channel();
    {
        let mut running = held(&desk.running);
        if running.is_some() {
            return;
        }
        let now = Now { kind, file: String::new(), lines: Vec::new(), ending: false, trouble: None };
        *running = Some(Running { now, stop, words: Instant::now() });
    }
    *held(&desk.remark) = None;
    let (day, clock) = mac::day_and_clock();
    let app = app.clone();
    std::thread::spawn(move || {
        tab::recording(&app, true);
        let settings = app.state::<App>().settings();
        let keys = if kind == Kind::Meeting { &settings.shortcut_meeting } else { &settings.shortcut_talk };
        let way = if keys.is_empty() { "use the menu." } else { "press its shortcut or use the menu." };
        say(&app, &format!("The {} is being recorded. To finish, {way}", kind.in_a_sentence()));
        changed(&app);
        let end = lead(&app, kind, &stopped, &day, &clock);
        *held(&app.state::<App>().desk.running) = None;
        tab::recording(&app, false);
        show_time(&app, None);
        let say = match end {
            Ok(()) => "The text is saved. You find it in the menu under Recordings.".to_owned(),
            Err(remark) => {
                *held(&app.state::<App>().desk.remark) = Some(remark.clone());
                remark
            }
        };
        tab::show(&app, Face::Say { text: say });
        changed(&app);
    });
}

fn refuse(app: &AppHandle, why: &str) {
    *held(&app.state::<App>().desk.remark) = Some(why.to_owned());
    tab::show(app, Face::Say { text: why.to_owned() });
    changed(app);
}

pub fn changed(app: &AppHandle) {
    menu::refresh(app);
    let _ = app.emit_to(WINDOW, "changed", ());
}

/// The running time beside the picture in the menu bar.
fn show_time(app: &AppHandle, seconds: Option<f64>) {
    let (handle, text) = (app.clone(), seconds.map(|s| format!("● {}", readable(s as f32))));
    let _ = app.run_on_main_thread(move || menu::title(&handle, text.as_deref()));
}

/// Whether macOS lets this program hear the Mac. A trial with a file needs no permission.
pub fn may_hear_the_mac() -> Right {
    if std::env::var_os("TALKTHREAD_MAC_SOUND").is_some() { Right::Given } else { mac::sound::right() }
}

/// Something to listen to. It is opened again when it goes away or changes.
struct Side {
    mac: bool,
    recording: Option<Recording>,
    track: Track,
}

impl Side {
    fn listen(&self, app: &AppHandle) -> Result<Recording, String> {
        if self.mac { Recording::of_the_mac() } else { Recording::start(&app.state::<App>().settings().microphone) }
    }

    fn hear(&mut self) {
        let now = clock(); // before the sound is taken out, or a slow moment between the two would count as silence
        let new = self.recording.as_ref().map(Recording::drain).unwrap_or_default();
        self.track.hear(&new, now);
    }

    fn cut(&mut self, frames: usize) -> Vec<f32> {
        let sound = self.track.cut(frames);
        to_speech(&sound, self.track.channels, self.track.rate)
    }

    /// How loud it was in the last moments.
    fn level(&self) -> f32 {
        self.track.loudness().iter().rev().take(4).copied().fold(0.0, f32::max)
    }
}

struct Ear<'a> {
    app: &'a AppHandle,
    begin: f64,
    /// The microphone, and in a meeting also the Mac.
    sides: Vec<Side>,
    /// What macOS last said about hearing the Mac.
    right: Right,
    to: Sender<Piece>,
}

/// Listens until the end. An error is a remark for the user. What was said before it is saved all the same.
fn lead(app: &AppHandle, kind: Kind, stop: &Receiver<()>, day: &str, time: &str) -> Result<(), String> {
    let desk = &app.state::<App>().desk;
    let (begin, (to, pieces)) = (clock(), channel());
    let side = |mac| Side { mac, recording: None, track: Track::new(1, SPEECH_RATE, begin) };
    let sides = if kind == Kind::Meeting { vec![side(false), side(true)] } else { vec![side(false)] };
    let mut ear = Ear { app, begin, sides, right: may_hear_the_mac(), to };
    let trouble = ear.look_after();
    if ear.sides.iter().all(|side| side.recording.is_none()) {
        return Err(trouble.unwrap_or_default());
    }
    desk.alter(|running| running.now.trouble = trouble.clone());

    let unsaved = |e| format!("The text cannot be saved in {}: {e}", desk.folder.display());
    let minutes = Minutes::begin(&desk.folder, kind, day, time).map_err(unsaved)?;
    let file = desk.folder.join(minutes.name());
    desk.alter(|running| running.now.file = minutes.name().to_owned());
    changed(app);
    let writer = {
        let app = app.clone();
        std::thread::spawn(move || write(&app, minutes, &pieces))
    };
    let forgotten = ear.listen(stop, trouble);
    let seconds = clock() - begin;
    desk.alter(|running| running.now.ending = true);
    changed(app);
    drop(ear); // the microphone is free, and the writer knows that nothing more comes
    let (minutes, wrote) = writer.join().map_err(|_| "The end of the recording could not be written down.")?;
    let ended = minutes.end(seconds as f32).map_err(unsaved);
    if !wrote {
        let _ = std::fs::remove_file(file); // it has a title only
        return Err("I heard no words, so nothing was saved.".into());
    }
    if forgotten {
        return Err("Nobody spoke for 20 minutes, so the recording has ended. The text is saved.".into());
    }
    ended
}

impl Ear<'_> {
    /// The answer tells whether it ended by itself because nobody spoke any more.
    fn listen(&mut self, stop: &Receiver<()>, mut known: Option<String>) -> bool {
        let desk = &self.app.state::<App>().desk;
        let (mut looked, mut second) = (Instant::now(), -1);
        loop {
            let ends = stop.recv_timeout(FRAME) != Err(RecvTimeoutError::Timeout);
            if ends {
                std::thread::sleep(talk::TAIL);
            }
            self.sides.iter_mut().for_each(Side::hear);
            let forgotten = held(&desk.running).as_ref().is_some_and(|running| running.words.elapsed() > NOBODY);
            if ends || forgotten {
                self.send(usize::MAX);
                return forgotten;
            }
            if let Some(frames) = end_of_piece(&self.loudness()) {
                self.send(frames);
            }
            let seconds = clock() - self.begin;
            let levels: Vec<f32> = self.sides.iter().map(Side::level).collect();
            let _ = self.app.emit_to(WINDOW, "moment", json!({ "seconds": seconds, "levels": levels }));
            if seconds as i64 != second {
                second = seconds as i64;
                show_time(self.app, Some(seconds));
            }
            if looked.elapsed() > LOOK {
                looked = Instant::now();
                let trouble = self.look_after();
                if trouble != known {
                    known = trouble.clone();
                    desk.alter(|running| running.now.trouble = trouble);
                    changed(self.app);
                }
            }
        }
    }

    /// Of both sides together, so that a cut hurts neither.
    fn loudness(&self) -> Vec<f32> {
        let first = self.sides[0].track.loudness().to_vec();
        self.sides[1..].iter().fold(first, |loud, side| both(&loud, side.track.loudness()))
    }

    fn send(&mut self, frames: usize) {
        let at = self.sides[0].track.from - self.begin;
        let mut sounds = self.sides.iter_mut().map(|side| side.cut(frames));
        let _ = self.to.send(Piece { at, microphone: sounds.next().unwrap_or_default(), mac: sounds.next() });
    }

    /// Opens what is not open, or not any more. The answer is what the user should know.
    fn look_after(&mut self) -> Option<String> {
        let before = std::mem::replace(&mut self.right, may_hear_the_mac());
        let allowed = before != Right::Given && self.right == Right::Given;
        let mut trouble = None;
        for i in 0..self.sides.len() {
            let side = &self.sides[i];
            // What was opened before the user said yes stays silent.
            let good = side.recording.as_ref().is_some_and(|r| !r.broken()) && !(side.mac && allowed);
            if good {
                continue;
            }
            match side.listen(self.app) {
                Ok(new) => {
                    // The new one can have another form, so what is there goes first.
                    let there = self.loudness().len();
                    if there > 0 {
                        self.send(there);
                    }
                    let side = &mut self.sides[i];
                    side.track = new.track(side.track.from);
                    side.recording = Some(new);
                }
                Err(problem) => {
                    self.sides[i].recording = None;
                    trouble = Some(problem);
                }
            }
        }
        let deaf = self.sides.len() > 1 && self.right == Right::Refused;
        trouble.or(deaf.then(|| "Talkthread may not hear this Mac, so the words of the others are missing.".into()))
    }
}

/// Writes the pieces down until no more come. The answer tells whether there were any words.
fn write(app: &AppHandle, mut minutes: Minutes, pieces: &Receiver<Piece>) -> (Minutes, bool) {
    let state = app.state::<App>();
    let (mut echo, mut wrote) = (Echo::default(), false);
    for Piece { at, microphone, mac } in pieces {
        let lines = match mac {
            None => said(&state, &microphone, at, None),
            Some(mac) => {
                let me = echo.removed(&microphone, &mac);
                let mut lines = said(&state, &me, at, Some(Who::Me));
                lines.extend(said(&state, &mac, at, Some(Who::Others)));
                lines
            }
        };
        let lines = in_order(lines);
        if lines.is_empty() {
            continue;
        }
        wrote = true;
        let saved = minutes.add(&lines);
        state.desk.alter(|running| {
            running.words = Instant::now();
            running.now.lines.extend(lines);
            if let Err(problem) = saved {
                running.now.trouble = Some(format!("The text cannot be saved: {problem}"));
            }
        });
        let _ = app.emit_to(WINDOW, "changed", ());
    }
    (minutes, wrote)
}

/// The sentences of one side in one piece.
fn said(state: &App, sound: &[f32], at: f64, who: Option<Who>) -> Vec<Line> {
    // A model that fails is started again for the second try.
    let answer = talk::understood(state, sound, true).or_else(|_| talk::understood(state, sound, true));
    let answer = match answer {
        Ok(answer) => answer,
        Err(problem) => {
            eprintln!("A part of a recording is lost: {problem}");
            return vec![Line { at: at as f32, who, text: LOST.into() }];
        }
    };
    let (language, mine) = (answer["language"].as_str().unwrap_or_default(), state.settings().my_words);
    let parts = answer["parts"].as_array().map(Vec::as_slice).unwrap_or_default();
    let line = |part: &serde_json::Value| Line {
        at: at as f32 + part["from"].as_f64().unwrap_or_default() as f32,
        who,
        text: words::with_my_words(&words::without_fillers(part["text"].as_str().unwrap_or_default(), language), &mine),
    };
    parts.iter().map(line).collect()
}
