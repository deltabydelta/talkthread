use std::time::{Duration, Instant};
use talk_core::turn::{Do, Event, Turn};

#[test]
fn press_speak_press_again() {
    let (mut turn, start) = (Turn::default(), Instant::now());
    let at = |ms| start + Duration::from_millis(ms);
    assert_eq!(turn.hears(Event::KeyDown, at(0)), Some(Do::Listen));
    assert_eq!(turn.hears(Event::KeyUp, at(150)), None);
    assert_eq!(turn.hears(Event::KeyDown, at(4000)), Some(Do::Write));
    assert_eq!(turn.hears(Event::KeyUp, at(4100)), None);
    assert_eq!(turn.hears(Event::KeyDown, at(4200)), None, "it is still writing");
    assert_eq!(turn.hears(Event::Written, at(5000)), Some(Do::Insert));
    assert_eq!(turn.hears(Event::Click, at(6000)), Some(Do::Listen));
}

#[test]
fn hold_speak_let_go() {
    let (mut turn, start) = (Turn::default(), Instant::now());
    assert_eq!(turn.hears(Event::KeyDown, start), Some(Do::Listen));
    assert_eq!(turn.hears(Event::KeyDown, start + Duration::from_millis(400)), None, "a held key repeats");
    assert_eq!(turn.hears(Event::KeyUp, start + Duration::from_millis(900)), Some(Do::Write));
}

#[test]
fn escape_throws_the_words_away() {
    let (mut turn, now) = (Turn::default(), Instant::now());
    assert_eq!(turn.hears(Event::Escape, now), None);
    turn.hears(Event::Click, now);
    assert_eq!(turn.hears(Event::Escape, now), Some(Do::Forget));
    turn.hears(Event::Click, now);
    turn.hears(Event::Click, now);
    assert_eq!(turn.hears(Event::Escape, now), Some(Do::Forget));
    assert_eq!(turn.hears(Event::Written, now), None, "the words come too late");
}

#[test]
fn a_very_long_recording_ends_by_itself() {
    let (mut turn, now) = (Turn::default(), Instant::now());
    turn.hears(Event::Click, now);
    assert_eq!(turn.hears(Event::Full, now), Some(Do::Write));
    assert_eq!(turn.hears(Event::Full, now), None);
}
