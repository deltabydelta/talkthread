use std::time::{Duration, Instant};
use talk_core::minutes::Kind;
use talk_core::turn::{Do, Event, Keys, Press, Turn};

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

#[test]
fn the_same_keys_begin_and_finish_a_recording() {
    assert_eq!(Press::of(Kind::Meeting, None), Press::Begin);
    assert_eq!(Press::of(Kind::Meeting, Some((Kind::Meeting, false))), Press::Finish);
    assert_eq!(Press::of(Kind::Meeting, Some((Kind::Meeting, true))), Press::Wait, "it writes down the rest");
}

#[test]
fn a_slip_to_the_other_keys_does_not_end_a_meeting() {
    assert_eq!(Press::of(Kind::Talk, Some((Kind::Meeting, false))), Press::Wait);
    assert_eq!(Press::of(Kind::Meeting, Some((Kind::Talk, false))), Press::Wait);
}

#[test]
fn keys_that_stay_down_count_once() {
    let keys = Keys::default();
    assert!(keys.pressed(true));
    assert!(!keys.pressed(true), "a held key repeats itself");
    assert!(!keys.pressed(false));
    assert!(keys.pressed(true));
}
