use talk_core::minutes::{Kind, Line, Minutes, Who, delete, in_order, list, read};

fn line(at: f32, who: Option<Who>, text: &str) -> Line {
    Line { at, who, text: text.into() }
}

#[test]
fn two_sides_become_one_conversation() {
    let me = [
        line(3.0, Some(Who::Me), "Yes."),
        line(4.0, Some(Who::Me), "I have the numbers."),
        line(12.0, Some(Who::Me), "Fine."),
    ];
    let others = [line(0.5, Some(Who::Others), "Good morning."), line(7.0, Some(Who::Others), "Please begin.")];
    assert_eq!(
        in_order(me.into_iter().chain(others).collect()),
        [
            line(0.5, Some(Who::Others), "Good morning."),
            line(3.0, Some(Who::Me), "Yes. I have the numbers."),
            line(7.0, Some(Who::Others), "Please begin."),
            line(12.0, Some(Who::Me), "Fine."),
        ]
    );
    assert!(in_order(vec![line(1.0, None, "  ")]).is_empty());
}

#[test]
fn a_noise_is_not_a_line() {
    // Whisper writes such notes for sounds without words.
    let noises = ["[BLANK_AUDIO]", "(upbeat music)", "[Music] (laughs)", "♪♪", "*coughs*", "..."];
    assert_eq!(in_order(noises.iter().map(|text| line(1.0, None, text)).collect()), []);
    let words = line(1.0, None, "(I think) it is 5.");
    assert_eq!(in_order(vec![words.clone()]), [words]);
}

#[test]
fn every_piece_is_in_the_file_at_once_and_comes_back() {
    let folder = tempfile::tempdir().unwrap();
    let mut minutes = Minutes::begin(folder.path(), Kind::Meeting, "2026-12-28", "22:15").unwrap();
    let first = line(0.0, Some(Who::Others), "Good morning, it is 9:30 **now**.");
    minutes.add(std::slice::from_ref(&first)).unwrap();
    let file = minutes.name().to_owned();
    assert_eq!(file, "2026-12-28 22.15 Meeting.md");
    let read_back = read(folder.path(), &file).unwrap();
    assert_eq!(
        (read_back.title.as_str(), read_back.lines.as_slice()),
        ("Meeting on 2026-12-28 at 22:15", [first.clone()].as_slice())
    );

    let late = line(3723.0, Some(Who::Me), "Goodbye.");
    minutes.add(std::slice::from_ref(&late)).unwrap();
    minutes.end(3730.0).unwrap();
    let whole = read(folder.path(), &file).unwrap();
    assert_eq!(whole.lines, [first, late]);
    assert_eq!(whole.length.as_deref(), Some("1:02:10"));
    let text = std::fs::read_to_string(folder.path().join(&file)).unwrap();
    assert!(text.contains("**1:02:03 Me:** Goodbye."), "{text}");
}

#[test]
fn a_talk_has_no_names_and_two_in_one_minute_do_not_meet() {
    let folder = tempfile::tempdir().unwrap();
    let mut one = Minutes::begin(folder.path(), Kind::Talk, "2026-12-28", "22:15").unwrap();
    one.add(&[line(5.0, None, "We talk.")]).unwrap();
    let two = Minutes::begin(folder.path(), Kind::Talk, "2026-12-28", "22:15").unwrap();
    assert_eq!((one.name(), two.name()), ("2026-12-28 22.15 Talk.md", "2026-12-28 22.15 Talk 2.md"));
    assert_eq!(read(folder.path(), one.name()).unwrap().lines, [line(5.0, None, "We talk.")]);
}

#[test]
fn the_list_has_the_newest_first_and_nothing_else() {
    let folder = tempfile::tempdir().unwrap();
    assert!(list(&folder.path().join("not there")).is_empty());
    for (day, clock) in [("2026-12-27", "09:00"), ("2026-12-28", "08:00")] {
        Minutes::begin(folder.path(), Kind::Meeting, day, clock).unwrap().end(61.0).unwrap();
    }
    std::fs::write(folder.path().join("notes.txt"), "mine").unwrap();
    std::fs::write(folder.path().join("my own.md"), "# Something else").unwrap();
    let all = list(folder.path());
    assert_eq!(
        all.iter().map(|m| m.file.as_str()).collect::<Vec<_>>(),
        ["2026-12-28 08.00 Meeting.md", "2026-12-27 09.00 Meeting.md"]
    );
    assert_eq!(all[0].length.as_deref(), Some("1:01"));
}

#[test]
fn only_files_of_this_folder_can_be_read_or_deleted() {
    let folder = tempfile::tempdir().unwrap();
    let inside = folder.path().join("recordings");
    let name = Minutes::begin(&inside, Kind::Talk, "2026-12-28", "22:15").unwrap().name().to_owned();
    std::fs::write(folder.path().join("secret.md"), "# secret").unwrap();
    for bad in ["../secret.md", "/etc/hosts", "..", "", "my own.md"] {
        assert!(read(&inside, bad).is_err(), "{bad}");
        assert!(delete(&inside, bad, |_| panic!("{bad}")).is_err(), "{bad}");
    }
    delete(&inside, &name, |file| std::fs::remove_file(file)).unwrap();
    assert!(list(&inside).is_empty());
}
