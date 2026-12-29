//! What the user can choose, kept in one readable file.
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The longest text in a field. A style or a word list far beyond this only slows the models down.
pub const LONGEST: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    /// In the user's own words. Empty means: as spoken, without a second model.
    pub instruction: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Starts a dictation. This one is never empty.
    pub shortcut: String,
    /// Begin and finish a recording. Empty means none.
    pub shortcut_talk: String,
    pub shortcut_meeting: String,
    /// The name of a microphone. Empty means the one that the computer uses.
    pub microphone: String,
    /// Two letters, "auto" to find out each time, or empty for the language of the computer.
    pub language: String,
    pub styles: Vec<Style>,
    /// The name of the chosen style.
    pub style: String,
    pub my_words: Vec<String>,
    pub button: bool,
    /// How far down the side of the screen the button sits, from 0 to 1.
    pub height: f64,
}

impl Default for Settings {
    fn default() -> Self {
        let style = |name: &str, instruction: &str| Style { name: name.into(), instruction: instruction.into() };
        Self {
            // Two programs can have one shortcut, and then both react: the text goes into the field that the other one has
            // just opened. Alfred, Raycast and ChatGPT use Alt+Space, Gemini also Alt+Shift+Space, and macOS changes the
            // language of the keyboard with Control+Space and Control+Alt+Space.
            shortcut: "Control+Shift+Space".into(),
            shortcut_talk: "Control+Shift+KeyR".into(),
            shortcut_meeting: "Control+Shift+KeyM".into(),
            microphone: String::new(),
            language: String::new(),
            styles: vec![
                style("As spoken", ""),
                style(
                    "Clean",
                    "Remove filler words, false starts and repeated words. Correct punctuation and capital letters. \
                     Keep the wording.",
                ),
                style(
                    "Email",
                    "Write it as a short, polite email. Begin with a greeting line and end with a closing line. \
                     Do not invent names.",
                ),
            ],
            style: "As spoken".into(),
            my_words: Vec::new(),
            button: true,
            height: 0.4,
        }
    }
}

impl Settings {
    /// A missing file gives the first settings. A damaged one too, and it is kept beside for a look.
    pub fn load(folder: &Path) -> Self {
        let file = folder.join("settings.json");
        let Ok(text) = std::fs::read_to_string(&file) else { return Self::default() };
        let mut settings: Self = serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(&file, folder.join("settings.damaged.json"));
            Self::default()
        });
        // An older file has no keys for the recordings. The ones they get now may already start a dictation.
        for keys in [&mut settings.shortcut_talk, &mut settings.shortcut_meeting] {
            if *keys == settings.shortcut {
                keys.clear();
            }
        }
        settings
    }

    /// All shortcuts, each with the name of its field.
    pub fn shortcuts(&self) -> [(&'static str, &str); 3] {
        [
            ("shortcut", &self.shortcut),
            ("shortcut_talk", &self.shortcut_talk),
            ("shortcut_meeting", &self.shortcut_meeting),
        ]
    }

    /// Whether two actions have the same keys.
    pub fn clash(&self) -> bool {
        let [(_, a), (_, b), (_, c)] = self.shortcuts();
        (a == b && !a.is_empty()) || (a == c && !a.is_empty()) || (b == c && !b.is_empty())
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let new = folder.join("settings.new.json");
        std::fs::write(&new, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(new, folder.join("settings.json"))
    }

    pub fn chosen(&self) -> Style {
        let named = self.styles.iter().find(|s| s.name == self.style).or(self.styles.first());
        named.cloned().unwrap_or(Style { name: "As spoken".into(), instruction: String::new() })
    }
}
