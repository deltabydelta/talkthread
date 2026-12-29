//! The tab at the side of the screen. It never takes the cursor away from the program in front.
use crate::App;
use crate::mac::{self, panel::EdgePanel};
use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewUrl};
use tauri_nspanel::{CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask};

pub const NAME: &str = "tab";
const HEIGHT: f64 = 150.0;
/// How long the page needs to slide the tab in again before its window may shrink.
const SLIDING: Duration = Duration::from_millis(280);
const READING: Duration = Duration::from_millis(4500);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "face", rename_all = "lowercase")]
pub enum Face {
    Rest,
    Listen { style: String },
    Write,
    Say { text: String },
}

impl Face {
    /// The window is only as wide as what it shows, so that everything beside it can still be clicked.
    fn width(&self) -> f64 {
        match self {
            Self::Rest => 9.0,
            Self::Listen { .. } | Self::Write => 70.0,
            Self::Say { .. } => 270.0,
        }
    }
}

static NOW: Mutex<Face> = Mutex::new(Face::Rest);

/// While a meeting or a talk is recorded the strip is red, and nobody can hide it.
static RECORDING: AtomicBool = AtomicBool::new(false);

/// Counts what was shown, so that a late end of an old face does not end a newer one.
static SHOWN: AtomicU64 = AtomicU64::new(0);

/// `quiet` keeps the program that is in front there. The library does it by forbidding the whole app to be in front for a
/// moment, so after a start by the user the settings would open behind the other windows.
pub fn build(app: &AppHandle, quiet: bool) -> tauri::Result<()> {
    PanelBuilder::<_, EdgePanel>::new(app, NAME)
        .url(WebviewUrl::App("tab.html".into()))
        .title("Talkthread")
        .level(PanelLevel::Status)
        .size(LogicalSize::new(Face::Rest.width(), HEIGHT).into())
        .has_shadow(false)
        .transparent(true)
        .no_activate(quiet)
        .hides_on_deactivate(false)
        .style_mask(StyleMask::empty().borderless().nonactivating_panel())
        .collection_behavior(CollectionBehavior::new().can_join_all_spaces().stationary().full_screen_auxiliary())
        .with_window(|w| w.decorations(false).transparent(true).focusable(false).accept_first_mouse(true))
        .build()?;
    show(app, Face::Rest);
    Ok(())
}

pub fn show(app: &AppHandle, face: Face) {
    let number = SHOWN.fetch_add(1, Ordering::AcqRel) + 1;
    face.clone_into(&mut crate::held(&NOW));
    let _ = app.emit_to(NAME, "face", &face);
    let (app, resting) = (app.clone(), face == Face::Rest);
    if !resting {
        fit(&app, &face, matches!(face, Face::Listen { .. } | Face::Say { .. }));
    }
    let reading = matches!(face, Face::Say { .. });
    if resting || reading {
        std::thread::spawn(move || {
            std::thread::sleep(if reading { READING } else { SLIDING });
            if SHOWN.load(Ordering::Acquire) != number {
                return;
            }
            if reading { show(&app, Face::Rest) } else { fit(&app, &Face::Rest, false) }
        });
    }
}

pub fn recording(app: &AppHandle, on: bool) {
    RECORDING.store(on, Ordering::Release);
    let _ = app.emit_to(NAME, "recording", on);
    if now() == Face::Rest {
        show(app, Face::Rest);
    }
}

/// What the page shows when it opens.
pub fn now() -> Face {
    crate::held(&NOW).clone()
}

/// Follows a change of the settings.
pub fn refresh(app: &AppHandle) {
    match now() {
        Face::Rest => show(app, Face::Rest),
        Face::Listen { .. } => show(app, Face::Listen { style: app.state::<App>().settings().chosen().name }),
        Face::Write | Face::Say { .. } => {}
    }
}

fn fit(app: &AppHandle, face: &Face, follow: bool) {
    let settings = app.state::<App>().settings();
    let (width, hidden) = (face.width(), *face == Face::Rest && !settings.button && !RECORDING.load(Ordering::Acquire));
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let (Ok(panel), Some(window)) = (app.get_webview_panel(NAME), app.get_webview_window(NAME)) else { return };
        if hidden {
            return panel.hide();
        }
        mac::place(&window, (width, HEIGHT), settings.height, follow);
        panel.show();
    });
}

/// Hangs the tab at the mouse while the user drags it up or down.
pub fn drag(app: &AppHandle) {
    let Some(window) = app.get_webview_window(NAME) else { return };
    if let Some(down) = mac::mouse_down(&window, HEIGHT) {
        app.state::<App>().alter(|settings| settings.height = down);
        mac::place(&window, (Face::Rest.width(), HEIGHT), down, true);
    }
}
