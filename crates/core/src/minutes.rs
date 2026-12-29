//! The written form of a recording: lines with a time and a side, kept in one Markdown file for each recording.
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The microphone and the sound of the computer.
    Meeting,
    /// The microphone alone.
    Talk,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Meeting => "Meeting",
            Self::Talk => "Talk",
        }
    }

    pub fn in_a_sentence(self) -> &'static str {
        match self {
            Self::Meeting => "meeting",
            Self::Talk => "talk",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Who {
    Me,
    Others,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    /// Seconds since the start.
    pub at: f32,
    pub who: Option<Who>,
    pub text: String,
}

/// Puts the lines of both sides into the order in which they were said, and joins what one side said in one go.
pub fn in_order(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut made: Vec<Line> = Vec::new();
    for line in lines {
        let text = line.text.split_whitespace().collect::<Vec<_>>().join(" ");
        match made.last_mut() {
            _ if is_noise(&text) => {}
            Some(last) if last.who == line.who => last.text.extend([" ", &text]),
            _ => made.push(Line { text, ..line }),
        }
    }
    made
}

/// The speech model writes notes such as "(music)" or "[BLANK_AUDIO]" for sounds without words.
fn is_noise(text: &str) -> bool {
    let mut inside = None;
    !text.chars().any(|c| match (inside, c) {
        (None, '(' | '[' | '*') => {
            inside = Some(if c == '(' {
                ')'
            } else if c == '[' {
                ']'
            } else {
                c
            });
            false
        }
        (Some(end), _) => {
            inside = inside.filter(|_| c != end);
            false
        }
        (None, _) => c.is_alphanumeric(),
    })
}

/// The file of a recording that is running.
pub struct Minutes {
    name: String,
    file: File,
}

impl Minutes {
    /// `day` is written as 2026-12-28 and `clock` as 22:15, so that the names sort by time.
    pub fn begin(folder: &Path, kind: Kind, day: &str, clock: &str) -> io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let stem = format!("{day} {} {}", clock.replace(':', "."), kind.name());
        let mut number = 1;
        let (name, mut file) = loop {
            let name = if number == 1 { format!("{stem}.md") } else { format!("{stem} {number}.md") };
            match OpenOptions::new().write(true).create_new(true).open(folder.join(&name)) {
                Ok(file) => break (name, file),
                Err(problem) if problem.kind() == ErrorKind::AlreadyExists => number += 1,
                Err(problem) => return Err(problem),
            }
        };
        writeln!(file, "# {} on {day} at {clock}\n", kind.name())?;
        Ok(Self { name, file })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The lines are in the file when this returns, so whatever happens later does not lose them.
    pub fn add(&mut self, lines: &[Line]) -> io::Result<()> {
        let mut text = String::new();
        for line in lines {
            let who = line.who.map(|who| format!(" {who:?}:")).unwrap_or_default();
            text.push_str(&format!("**{}{who}** {}\n\n", clock(line.at), line.text));
        }
        self.file.write_all(text.as_bytes())
    }

    pub fn end(mut self, seconds: f32) -> io::Result<()> {
        writeln!(self.file, "{LENGTH}{}", clock(seconds))
    }
}

const LENGTH: &str = "Length: ";

/// One recording as the window shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Written {
    pub file: String,
    pub title: String,
    /// Missing while it runs, or when it did not come to its end.
    pub length: Option<String>,
    pub lines: Vec<Line>,
}

/// All recordings in the folder, the newest first and without their lines. Other files are left out.
pub fn list(folder: &Path) -> Vec<Written> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let names = files.filter_map(|file| file.file_name().into_string().ok());
    let mut all: Vec<Written> = names.filter_map(|name| read(folder, &name).ok()).collect();
    // The titles of both kinds have the time behind the word "on".
    let time = |w: &Written| w.title.split_once(" on ").map(|(_, time)| time.to_owned());
    all.sort_by(|a, b| time(b).cmp(&time(a)).then_with(|| b.file.cmp(&a.file)));
    all.into_iter().map(|written| Written { lines: Vec::new(), ..written }).collect()
}

pub fn read(folder: &Path, file: &str) -> io::Result<Written> {
    let text = std::fs::read_to_string(place(folder, file)?)?;
    let title = text.lines().next().and_then(|line| line.strip_prefix("# ")).unwrap_or_default();
    if ![Kind::Meeting, Kind::Talk].iter().any(|kind| title.starts_with(&format!("{} on ", kind.name()))) {
        return Err(io::Error::new(ErrorKind::InvalidData, "This is not a recording of Talkthread"));
    }
    Ok(Written {
        file: file.to_owned(),
        title: title.to_owned(),
        length: text.lines().find_map(|line| line.strip_prefix(LENGTH)).map(str::to_owned),
        lines: text.lines().filter_map(line).collect(),
    })
}

/// `how` takes the file away, for example into the Trash.
pub fn delete(folder: &Path, file: &str, how: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    read(folder, file)?;
    how(&place(folder, file)?)
}

/// A page sends the name of a file, so it must not lead out of the folder.
pub fn place(folder: &Path, file: &str) -> io::Result<PathBuf> {
    if !file.ends_with(".md") || file.starts_with('.') || file.contains(['/', '\\']) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "There is no such recording"));
    }
    Ok(folder.join(file))
}

fn line(written: &str) -> Option<Line> {
    let (mark, text) = written.strip_prefix("**")?.split_once("** ")?;
    let (clock, who) = mark.split_once(' ').unwrap_or((mark, ""));
    let at = clock.split(':').try_fold(0, |sum, part| part.parse::<u32>().ok().map(|n| sum * 60 + n))?;
    let who = [Who::Me, Who::Others].into_iter().find(|side| who.trim_end_matches(':') == format!("{side:?}"));
    Some(Line { at: at as f32, who, text: text.to_owned() })
}

/// 0:05, 12:34 or 1:02:03.
pub fn clock(seconds: f32) -> String {
    let all = seconds.max(0.0) as u32;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}
