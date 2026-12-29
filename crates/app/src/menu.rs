//! The menu in the menu bar. A right click on the tab opens the same one.
use crate::talk::Text;
use crate::{App, mac, meeting, open_recordings, open_settings};
use talk_core::minutes::Kind;
use talk_core::turn::Event;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

const TRAY: &str = "tray";
/// Letters of a text that the menu shows.
const GLIMPSE: usize = 48;

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY)
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip("Talkthread")
        .menu(&menu(app)?)
        .show_menu_on_left_click(true)
        .on_menu_event(chosen)
        .build(app)?;
    Ok(())
}

/// Shows what has changed: the chosen style, the last texts, and whether a dictation is running.
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY), menu(&app)) {
            let _ = tray.set_menu(Some(menu));
        }
    });
}

pub fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = app.state::<App>();
    let (settings, texts) = (state.settings(), state.last());
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let styles = Submenu::new(app, "Style", true)?;
    for style in &settings.styles {
        let (id, on) = (format!("style:{}", style.name), style.name == settings.chosen().name);
        styles.append(&CheckMenuItem::with_id(app, id, &style.name, true, on, None::<&str>)?)?;
    }
    let last = Submenu::new(app, "Copy a last text", !texts.is_empty())?;
    for (i, text) in texts.iter().enumerate() {
        last.append(&item(&format!("written:{i}"), &glimpse(&text.written))?)?;
        if text.spoken != text.written {
            last.append(&item(&format!("spoken:{i}"), &format!("    as spoken: {}", glimpse(&text.spoken)))?)?;
        }
    }
    let line = || PredefinedMenuItem::separator(app);
    let (meeting, conversation) = match state.desk.now() {
        None => (item("meeting", "Record a meeting")?, Some(item("conversation", "Record a talk")?)),
        Some(now) if now.ending => (MenuItem::new(app, "Writing down the rest…", false, None::<&str>)?, None),
        Some(_) => (item("finish", "Finish the recording")?, None),
    };
    let menu = Menu::with_items(
        app,
        &[
            &item("talk", "Start or finish speaking")?,
            &styles,
            &last,
            &line()?,
            &meeting,
            &item("recordings", "Recordings")?,
            &line()?,
            &item("settings", "Settings")?,
            &line()?,
            &item("quit", "Quit Talkthread")?,
        ],
    )?;
    if let Some(conversation) = conversation {
        menu.insert(&conversation, 5)?;
    }
    Ok(menu)
}

/// Shows a text beside the picture in the menu bar. Only the main thread may do this.
pub fn title(app: &AppHandle, text: Option<&str>) {
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_title(Some(text.unwrap_or_default()));
    }
}

fn chosen(app: &AppHandle, event: MenuEvent) {
    let state = app.state::<App>();
    let id = event.id().as_ref();
    match id.split_once(':') {
        Some(("style", name)) => {
            state.alter(|settings| settings.style = name.to_owned());
            crate::changed(app);
        }
        Some((which, number)) => {
            let texts = state.last();
            let text = number.parse::<usize>().ok().and_then(|i| texts.get(i));
            if let Some(Text { spoken, written, .. }) = text {
                mac::copy(if which == "spoken" { spoken } else { written });
            }
        }
        None if id == "talk" => state.hears(Event::Click),
        None if id == "meeting" => meeting::start(app, Kind::Meeting),
        None if id == "conversation" => meeting::start(app, Kind::Talk),
        None if id == "finish" => state.desk.finish(),
        None if id == "recordings" => open_recordings(app),
        None if id == "settings" => open_settings(app),
        None if id == "quit" => app.exit(0),
        None => {}
    }
}

fn glimpse(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(GLIMPSE).collect();
    if short.len() < line.len() { format!("{}…", short.trim_end()) } else { short }
}
