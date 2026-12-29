use talk_core::settings::{Settings, Style};

#[test]
fn the_first_start_is_ready_to_use() {
    let folder = tempfile::tempdir().unwrap();
    let settings = Settings::load(folder.path());
    assert_eq!(settings.shortcut, "Control+Shift+Space");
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
    assert_eq!(Settings::load(folder.path()).shortcut, "Ctrl+Space");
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
