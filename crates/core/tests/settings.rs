use talk_core::settings::{Settings, Style};

#[test]
fn the_first_start_is_ready_to_use() {
    let folder = tempfile::tempdir().unwrap();
    let settings = Settings::load(folder.path());
    let keys = [
        ("shortcut", "Control+Shift+Space"),
        ("shortcut_talk", "Control+Shift+KeyR"),
        ("shortcut_meeting", "Control+Shift+KeyM"),
    ];
    assert_eq!(settings.shortcuts(), keys);
    assert!(!settings.clash());
    assert_eq!(settings.styles.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["As spoken", "Clean", "Email"]);
    assert_eq!(settings.chosen().instruction, "", "the first style needs no second model");
}

#[test]
fn changes_come_back() {
    let folder = tempfile::tempdir().unwrap();
    let mut settings = Settings::load(folder.path());
    settings.my_words.push("Windkessel".into());
    settings.styles.push(Style { name: "Note".into(), instruction: "Very short".into() });
    settings.style = "Note".into();
    settings.save(folder.path()).unwrap();
    let again = Settings::load(folder.path());
    assert_eq!(again, settings);
    assert_eq!(again.chosen().instruction, "Very short");
}

#[test]
fn a_damaged_or_older_file_does_no_harm() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("settings.json"), r#"{"shortcut": "Ctrl+Space", "new_thing": 1}"#).unwrap();
    let older = Settings::load(folder.path());
    assert_eq!((older.shortcut.as_str(), older.shortcut_meeting.as_str()), ("Ctrl+Space", "Control+Shift+KeyM"));
    std::fs::write(folder.path().join("settings.json"), "{ broken").unwrap();
    assert_eq!(Settings::load(folder.path()), Settings::default());
    assert_eq!(std::fs::read_to_string(folder.path().join("settings.damaged.json")).unwrap(), "{ broken");
}

#[test]
fn there_is_always_a_style() {
    let mut settings = Settings { style: "gone".into(), ..Settings::default() };
    assert_eq!(settings.chosen().name, "As spoken");
    settings.styles.clear();
    assert_eq!(settings.chosen().instruction, "");
}

#[test]
fn two_actions_never_have_the_same_keys() {
    let folder = tempfile::tempdir().unwrap();
    // Somebody dictates with the keys that a later version gives to a talk.
    std::fs::write(folder.path().join("settings.json"), r#"{"shortcut": "Control+Shift+KeyR"}"#).unwrap();
    let mut settings = Settings::load(folder.path());
    assert_eq!((settings.shortcut.as_str(), settings.shortcut_talk.as_str()), ("Control+Shift+KeyR", ""));
    assert!(!settings.clash());
    settings.shortcut_meeting.clear();
    assert!(!settings.clash(), "two actions without keys are no clash");
    settings.shortcut_meeting = "Control+Shift+KeyR".into();
    assert!(settings.clash());
}
