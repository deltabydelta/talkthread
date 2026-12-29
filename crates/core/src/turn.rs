//! One turn of speaking: what a key, a click or Escape means at this moment. It knows nothing about sound or windows.
use std::time::{Duration, Instant};

/// A key held longer than this is let go to finish. A shorter press is followed by a second press.
const HELD: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    KeyDown,
    KeyUp,
    Click,
    Escape,
    /// The recording has reached its longest length.
    Full,
    /// The words are ready.
    Written,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Listen,
    Write,
    Insert,
    Forget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Rest,
    Listening,
    Writing,
}

#[derive(Debug, Default)]
pub struct Turn {
    state: State,
    /// Since when the key that started this turn is down.
    down: Option<Instant>,
}

impl Turn {
    /// What to do now, if anything.
    pub fn hears(&mut self, event: Event, now: Instant) -> Option<Do> {
        use Event::{Click, Escape, Full, KeyDown, KeyUp, Written};
        let (state, act) = match (self.state, event) {
            (State::Rest, KeyDown | Click) => (State::Listening, Do::Listen),
            (State::Listening, KeyDown) if self.down.is_some() => return None, // a held key repeats itself
            (State::Listening, KeyUp) => {
                let held = self.down.take().is_some_and(|since| now.duration_since(since) >= HELD);
                if !held {
                    return None;
                }
                (State::Writing, Do::Write)
            }
            (State::Listening, KeyDown | Click | Full) => (State::Writing, Do::Write),
            (State::Listening | State::Writing, Escape) => (State::Rest, Do::Forget),
            (State::Writing, Written) => (State::Rest, Do::Insert),
            _ => return None,
        };
        self.state = state;
        self.down = (act == Do::Listen && event == KeyDown).then_some(now);
        Some(act)
    }

    pub fn resting(&self) -> bool {
        self.state == State::Rest
    }
}
