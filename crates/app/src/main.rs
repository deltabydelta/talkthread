//! Talkthread: speak, and the words appear at your cursor in any program.
//!
//! `talk` leads a dictation and `meeting` a long recording, `tab` and `menu` show them, `mac` does what only macOS can, and the pages are in `web/`.
//! The words themselves are the business of the crate `talk-core`, and each model runs as a program of its own.
mod mac;
mod meeting;
mod menu;
mod model;
mod recorder;
mod tab;
mod talk;

use model::Model;
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use talk::{Message, Text};
use talk_core::minutes::{self, Kind, Written};
use talk_core::settings::{LONGEST, Settings};
use talk_core::turn::{Event, Keys};
use talk_core::worker::Worker;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Theme, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// What the parts of the app share.
pub struct App {
    folder: PathBuf,
    settings: Mutex<Settings>,
    /// The last texts, the newest first. They are never written to the disk.
    last: Mutex<VecDeque<Text>>,
    /// Why a shortcut does not work, under the name of its field.
    trouble: Mutex<BTreeMap<&'static str, String>>,
    pub ears: Worker,
    pub editor: Worker,
    pub model: Model,
    pub desk: meeting::Desk,
    to: Sender<Message>,
}

impl App {
    pub fn settings(&self) -> Settings {
        held(&self.settings).clone()
    }

    pub fn alter(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = held(&self.settings);
        change(&mut settings);
        if let Err(problem) = settings.save(&self.folder) {
            eprintln!("The settings could not be saved: {problem}");
        }
    }

    pub fn last(&self) -> Vec<Text> {
        held(&self.last).iter().cloned().collect()
    }

    pub fn keep(&self, text: Text) {
        let mut last = held(&self.last);
        last.push_front(text);
        last.truncate(talk::KEPT);
    }

    pub fn hears(&self, event: Event) {
        self.tell(Message::Event(event));
    }

    pub fn tell(&self, message: Message) {
        let _ = self.to.send(message);
    }
}

/// Everything that the settings page shows.
#[derive(Serialize)]
struct Look {
    settings: Settings,
    trouble: BTreeMap<&'static str, String>,
    microphones: Vec<String>,
    microphone: mac::Right,
    insert: bool,
    /// The language of this Mac.
    language: String,
    model: bool,
    loading: Option<f64>,
    model_size: u64,
    start_with_mac: bool,
    version: &'static str,
}

#[tauri::command]
fn look(app: AppHandle, state: tauri::State<App>) -> Look {
    Look {
        settings: state.settings(),
        trouble: held(&state.trouble).clone(),
        microphones: recorder::microphones(),
        microphone: mac::microphone(),
        insert: mac::may_insert(),
        language: mac::language(),
        model: state.model.there(),
        loading: state.model.progress(),
        model_size: state.model.size,
        start_with_mac: app.autolaunch().is_enabled().unwrap_or(false),
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command]
fn change(app: AppHandle, state: tauri::State<App>, mut settings: Settings) -> Result<(), String> {
    settings.styles.retain(|style| !style.name.trim().is_empty());
    let long = |text: &str| text.chars().count() > LONGEST;
    if settings.styles.iter().any(|s| long(&s.instruction) || long(&s.name)) || long(&settings.my_words.concat()) {
        return Err(format!("This is too long. {LONGEST} letters are the most."));
    }
    if settings.clash() {
        return Err("Another action has these keys already.".into());
    }
    let new_keys = settings.shortcuts() != state.settings().shortcuts();
    state.alter(|old| *old = settings);
    if new_keys {
        listen_to_keys(&app);
    }
    changed(&app);
    Ok(())
}

/// Opens Apple's question, or the page of the System Settings where an earlier answer can be changed.
#[tauri::command]
fn allow(what: &str) {
    let page = match what {
        "microphone" if mac::microphone() == mac::Right::Unasked => return mac::ask_microphone(),
        "microphone" => "Privacy_Microphone",
        "mac" => "Privacy_AudioCapture",
        _ => {
            mac::ask_insert(); // puts the app into Apple's list, where only a switch is left to turn
            "Privacy_Accessibility"
        }
    };
    let address = format!("x-apple.systempreferences:com.apple.preference.security?{page}");
    let _ = std::process::Command::new("/usr/bin/open").arg(address).spawn();
}

/// What the window with the recordings shows.
#[derive(Serialize)]
struct Recordings {
    now: Option<meeting::Now>,
    remark: Option<String>,
    all: Vec<Written>,
    folder: String,
    microphone: mac::Right,
    mac: mac::Right,
}

#[tauri::command(async)]
fn recordings(state: tauri::State<App>) -> Recordings {
    Recordings {
        now: state.desk.now(),
        remark: state.desk.remark(),
        all: minutes::list(&state.desk.folder),
        folder: state.desk.folder.display().to_string(),
        microphone: mac::microphone(),
        mac: meeting::may_hear_the_mac(),
    }
}

/// Begins a recording, or ends the one that runs.
#[tauri::command]
fn record(app: AppHandle, state: tauri::State<App>, kind: Option<Kind>) {
    match kind {
        Some(kind) => meeting::start(&app, kind),
        None => state.desk.finish(),
    }
    meeting::changed(&app);
}

#[tauri::command]
fn read_recording(state: tauri::State<App>, file: &str) -> Result<Written, String> {
    minutes::read(&state.desk.folder, file).map_err(|e| e.to_string())
}

/// Copies the text, shows the file in the Finder, or puts it into the Trash.
#[tauri::command]
fn use_recording(app: AppHandle, state: tauri::State<App>, file: &str, act: &str) -> Result<(), String> {
    let folder = &state.desk.folder;
    let end = minutes::place(folder, file).and_then(|place| match act {
        "copy" => std::fs::read_to_string(place).map(|text| mac::copy(&text)),
        "show" => std::process::Command::new("/usr/bin/open").arg("-R").arg(place).spawn().map(|_| ()),
        "trash" if state.desk.now().is_some_and(|now| now.file == file) => Ok(()), // it is being written
        "trash" => minutes::delete(folder, file, mac::to_trash),
        _ => Ok(()),
    });
    meeting::changed(&app);
    end.map_err(|e| e.to_string())
}

#[tauri::command]
fn show_recordings(app: AppHandle) {
    open_recordings(&app);
}

/// While the user presses a new shortcut, the old ones must not start anything.
#[tauri::command]
fn choosing_key(app: AppHandle, on: bool) {
    let _ = app.global_shortcut().unregister_all();
    if !on {
        listen_to_keys(&app);
    }
}

#[tauri::command]
fn start_with_mac(app: AppHandle, on: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    if on { auto.enable() } else { auto.disable() }.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn fetch_model(app: AppHandle, state: tauri::State<App>) -> Result<(), String> {
    let end = state.model.fetch();
    changed(&app);
    end
}

#[tauri::command]
fn delete_model(app: AppHandle, state: tauri::State<App>) -> Result<(), String> {
    state.editor.rest(Duration::ZERO);
    let end = std::fs::remove_file(&state.model.file).map_err(|e| e.to_string());
    changed(&app);
    end
}

#[tauri::command]
fn credits(app: AppHandle) -> String {
    let file = app.path().resource_dir().map(|folder| folder.join("THIRD_PARTY.txt"));
    file.ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| "This list is in the packed app.".into())
}

/// What the user does with the tab. The answer is what it shows now.
#[tauri::command]
fn tab(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<App>, act: &str) -> tab::Face {
    match act {
        "click" => state.hears(Event::Click),
        "drag" => tab::drag(&app),
        "menu" => {
            if let Ok(menu) = menu::menu(&app) {
                let _ = window.popup_menu(&menu);
            }
        }
        _ => {}
    }
    tab::now()
}

/// Tells the menu, the tab and the settings page that something is different now.
pub fn changed(app: &AppHandle) {
    menu::refresh(app);
    tab::refresh(app);
    let _ = app.emit_to("settings", "changed", ());
}

pub fn open_settings(app: &AppHandle) {
    open(app, "settings", "Talkthread", (600.0, 760.0));
}

pub fn open_recordings(app: &AppHandle) {
    open(app, meeting::WINDOW, "Recordings", (760.0, 700.0));
}

fn open(app: &AppHandle, name: &'static str, title: &'static str, (width, height): (f64, f64)) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(window) = app.get_webview_window(name) {
            let _ = window.unminimize().and_then(|()| window.show()).and_then(|()| window.set_focus());
            return;
        }
        let window = WebviewWindowBuilder::new(&app, name, WebviewUrl::App(format!("{name}.html").into()))
            .title(title)
            .inner_size(width, height)
            .min_inner_size(440.0, 420.0)
            .theme(Some(Theme::Dark))
            .background_color(tauri::window::Color(0x24, 0x28, 0x2d, 0xff));
        // Without this the window stays behind the program that was in front when the menu was opened.
        if let Err(problem) = window.build().and_then(|window| window.set_focus()) {
            eprintln!("The window {name} does not open: {problem}");
        }
    });
}

fn listen_to_keys(app: &AppHandle) {
    let (state, all) = (app.state::<App>(), app.global_shortcut());
    let _ = all.unregister_all();
    let mut trouble = BTreeMap::new();
    for (name, keys) in state.settings().shortcuts() {
        if keys.is_empty() {
            continue;
        }
        let kind = match name {
            "shortcut_talk" => Some(Kind::Talk),
            "shortcut_meeting" => Some(Kind::Meeting),
            _ => None,
        };
        let held_down = Keys::default();
        let end = all.on_shortcut(keys, move |app, _, event| {
            let down = event.state == ShortcutState::Pressed;
            match kind {
                None => app.state::<App>().hears(if down { Event::KeyDown } else { Event::KeyUp }),
                Some(kind) if held_down.pressed(down) => meeting::press(app, kind),
                Some(_) => {}
            }
        });
        if let Err(problem) = end {
            trouble.insert(name, format!("This shortcut does not work. Another program may have it. ({problem})"));
        }
    }
    *held(&state.trouble) = trouble;
}

/// The helpers lie beside the program, and the speech model among its resources. While the app is being developed the
/// model comes from the project folder.
fn start(app: &AppHandle) -> Result<App, Box<dyn std::error::Error>> {
    let folder = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&folder)?;
    let beside = std::env::current_exe()?.canonicalize()?;
    let packed = app.path().resource_dir()?.join("whisper");
    let project = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/whisper"));
    let speech = if cfg!(debug_assertions) { project } else { packed };
    let model = Model::styles(folder.join("models"));
    let ears = vec![speech.join("whisper.bin").into(), speech.join("silence.bin").into()];
    let editor = vec![model.file.clone().into()];
    let recordings = std::env::var_os("TALKTHREAD_RECORDINGS").map(PathBuf::from); // a trial has its own
    let recordings =
        recordings.map_or_else(|| app.path().home_dir().map(|home| home.join("Talkthread recordings")), Ok)?;
    let (to, inbox) = channel();
    let handle = app.clone();
    std::thread::Builder::new().name("talk".into()).spawn(move || talk::lead(&handle, &inbox))?;
    Ok(App {
        settings: Mutex::new(Settings::load(&folder)),
        last: Mutex::default(),
        trouble: Mutex::default(),
        ears: Worker::new(beside.with_file_name("ears"), ears, folder.join("ears.log")),
        editor: Worker::new(beside.with_file_name("editor"), editor, folder.join("editor.log")),
        model,
        desk: meeting::Desk::new(recordings),
        folder,
        to,
    })
}

fn main() {
    let quiet = std::env::args().any(|word| word == "--quiet");
    let mut app = tauri::Builder::default()
        // A second start of the app does not open a second one. With a word it does what the menu does, so that other
        // programs can use it: `talkthread --meeting`.
        .plugin(tauri_plugin_single_instance::init(|app, words, _| match words.get(1).map(String::as_str) {
            Some("--press") => app.state::<App>().hears(Event::Click),
            Some("--meeting") => meeting::start(app, Kind::Meeting),
            Some("--talk") => meeting::start(app, Kind::Talk),
            Some("--recordings") => open_recordings(app),
            Some("--finish") => app.state::<App>().desk.finish(),
            _ => open_settings(app),
        }))
        .plugin(tauri_nspanel::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().arg("--quiet").build())
        .invoke_handler(tauri::generate_handler![
            look,
            change,
            allow,
            choosing_key,
            start_with_mac,
            fetch_model,
            delete_model,
            credits,
            tab,
            recordings,
            record,
            read_recording,
            use_recording,
            show_recordings
        ])
        .setup(move |app| {
            let app = app.handle();
            app.manage(start(app)?);
            tab::build(app, quiet)?;
            menu::build(app)?;
            listen_to_keys(app);
            // The very first start of the speech model takes seconds. It happens here and not in the first dictation.
            let app = app.clone();
            std::thread::spawn(move || app.state::<App>().ears.warm());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Talkthread could not start");
    app.set_activation_policy(tauri::ActivationPolicy::Regular);
    app.run(move |app, event| match event {
        // Not earlier: macOS lets a program come to the front only when it has finished starting.
        RunEvent::Ready if !quiet => open_settings(app),
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(), // the last window was closed
        RunEvent::Reopen { .. } => open_settings(app),
        RunEvent::Exit => {
            app.state::<App>().desk.finish_now(Duration::from_secs(30));
            mac::finish();
        }
        _ => {}
    });
}

/// A thread that failed while it held the lock leaves nothing half done here, so the content stays usable.
pub fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}
