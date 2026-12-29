//! A model that runs in a program of its own. It is started when it is needed, answers one question after the other, and
//! is ended when nobody has asked for a while, so that its memory is free again.
//!
//! The helper prints `{"ready":true}` when it has loaded. A question is one line of JSON, followed by any raw bytes that
//! the line announces. The answer is one line of JSON.
use serde::Serialize;
use serde_json::Value;
use std::ffi::OsString;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The first start after an installation prepares the graphics chip, which has taken seven seconds here.
const STARTING: Duration = Duration::from_secs(90);

pub struct Worker {
    program: PathBuf,
    with: Vec<OsString>,
    /// What the helper says about its troubles. It never contains a dictated text.
    log: PathBuf,
    running: Mutex<Option<Running>>,
}

struct Running {
    child: Arc<Mutex<Child>>,
    asks: ChildStdin,
    answers: BufReader<ChildStdout>,
    used: Instant,
}

impl Worker {
    pub fn new(program: PathBuf, with: Vec<OsString>, log: PathBuf) -> Self {
        Self { program, with, log, running: Mutex::new(None) }
    }

    /// Starts the helper, if it is not there yet, and waits until it is ready.
    pub fn warm(&self) -> Result<(), String> {
        self.ready(&mut held(&self.running)).map(|_| ())
    }

    pub fn ask(&self, question: &impl Serialize, sound: &[u8], limit: Duration) -> Result<Value, String> {
        let mut running = held(&self.running);
        let there = self.ready(&mut running)?;
        let mut line = serde_json::to_vec(question).map_err(|e| e.to_string())?;
        line.push(b'\n');
        let sent = there.asks.write_all(&line).and_then(|()| there.asks.write_all(sound));
        let answer = match sent.and_then(|()| there.asks.flush()) {
            Ok(()) => there.answer(limit),
            Err(problem) => Err(problem.to_string()),
        };
        there.used = Instant::now();
        if answer.is_err() {
            *running = None; // whatever it says next would answer the wrong question
        }
        answer
    }

    /// Ends the helper if it has not been used for this long. One that is busy is left alone.
    pub fn rest(&self, unused: Duration) {
        if let Ok(mut running) = self.running.try_lock()
            && running.as_ref().is_some_and(|there| there.used.elapsed() >= unused)
        {
            *running = None;
        }
    }

    fn ready<'a>(&self, running: &'a mut Option<Running>) -> Result<&'a mut Running, String> {
        if running.as_ref().is_some_and(|there| !matches!(held(&there.child).try_wait(), Ok(None))) {
            *running = None;
        }
        let there = match running.take() {
            Some(there) => there,
            None => self.start()?,
        };
        let there = running.insert(there);
        there.used = Instant::now();
        Ok(there)
    }

    fn start(&self) -> Result<Running, String> {
        let failed = |e: std::io::Error| format!("{} does not start: {e}", self.program.display());
        let log = File::create(&self.log).map_err(failed)?;
        let mut command = Command::new(&self.program);
        command.args(&self.with).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log);
        let mut child = command.spawn().map_err(failed)?;
        let (Some(asks), Some(answers)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("The model has no way to answer".into());
        };
        let child = Arc::new(Mutex::new(child));
        let mut running = Running { child, asks, answers: BufReader::new(answers), used: Instant::now() };
        running.answer(STARTING).map_err(|problem| {
            let said = std::fs::read_to_string(&self.log).unwrap_or_default();
            said.lines().rev().find(|line| !line.trim().is_empty()).map_or(problem, str::to_owned)
        })?;
        Ok(running)
    }
}

impl Running {
    /// Waits for one line. A helper that needs longer than the limit is ended, which also ends the waiting.
    fn answer(&mut self, limit: Duration) -> Result<Value, String> {
        let (done, waits) = channel::<()>();
        let child = Arc::clone(&self.child);
        let watch = std::thread::spawn(move || {
            let late = waits.recv_timeout(limit) == Err(RecvTimeoutError::Timeout);
            if late {
                let _ = held(&child).kill();
            }
            late
        });
        let mut line = String::new();
        let read = self.answers.read_line(&mut line);
        drop(done);
        if watch.join().unwrap_or(false) {
            return Err("The model took too long and was ended".into());
        }
        match read {
            Ok(0) => Err("The model ended without an answer".into()),
            Ok(_) => serde_json::from_str(&line).map_err(|e| format!("The answer of the model is not readable: {e}")),
            Err(problem) => Err(problem.to_string()),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut child = held(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// A thread that failed while it held the lock leaves nothing half done here, so the content stays usable.
fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}
