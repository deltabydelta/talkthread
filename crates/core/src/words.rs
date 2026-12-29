//! Fixed rules for the words themselves: sounds that mean nothing go, and the user's own words are written their way.

/// The sounds that mean nothing, by language. "Um" and "er" are real words in German and Portuguese, so a language that
/// is not listed here loses none. In capitals it is a name: the ER is the emergency room.
fn is_filler(word: &str, language: &str) -> bool {
    if word.chars().filter(|c| c.is_uppercase()).count() > 1 {
        return false;
    }
    let word: String = word.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect();
    let mut short = word.clone().into_bytes();
    short.dedup();
    match language {
        "en" => matches!(short.as_slice(), b"um" | b"uh" | b"ah" | b"er" | b"erm" | b"hm") && word != "err",
        "de" => matches!(word.as_str(), "äh" | "ähm" | "öh" | "öhm" | "hm" | "hmm"),
        "fr" => matches!(word.as_str(), "euh" | "heu" | "hm" | "hmm"),
        "es" | "it" | "pt" => matches!(word.as_str(), "ehm" | "hm" | "hmm"),
        _ => false,
    }
}

pub fn without_fillers(text: &str, language: &str) -> String {
    let lines = text.split('\n').map(|line| line_without_fillers(line, language));
    lines.collect::<Vec<_>>().join("\n").trim().to_owned()
}

fn line_without_fillers(line: &str, language: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    let mut capital = false; // the next word begins the sentence now
    for word in line.split_whitespace() {
        if is_filler(word, language) {
            let end = word.trim_start_matches(|c: char| c.is_alphabetic());
            match kept.last_mut() {
                Some(before) if end.starts_with(',') => before.truncate(before.trim_end_matches(',').len()),
                Some(before) if !end.is_empty() && !before.ends_with(['.', '!', '?']) => {
                    before.truncate(before.trim_end_matches(',').len());
                    before.push_str(end);
                }
                Some(before) => capital |= before.ends_with(['.', '!', '?']) && begins_big(word),
                None => capital |= begins_big(word),
            }
            continue;
        }
        kept.push(if capital { big(word) } else { word.to_owned() });
        capital = false;
    }
    // "um the box" was never a sentence with a capital, but the text as a whole begins with one
    if let Some(first) = kept.first_mut()
        && line.split_whitespace().next().is_some_and(|word| is_filler(word, language))
    {
        *first = big(first);
    }
    kept.join(" ")
}

fn begins_big(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

fn big(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Writes the user's names and terms the way the user does, also where the model heard something that sounds like them.
pub fn with_my_words(text: &str, mine: &[String]) -> String {
    let mine: Vec<Mine> = mine.iter().filter_map(|word| Mine::new(word)).collect();
    if mine.is_empty() {
        return text.to_owned();
    }
    let mut done = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let gap = rest.len() - rest.trim_start().len();
        done.push_str(&rest[..gap]);
        rest = &rest[gap..];
        let found = mine.iter().filter_map(|word| word.at_start(rest).map(|used| (used, word))).max_by_key(|f| f.0);
        let used = if let Some((used, word)) = found {
            done.push_str(word.written);
            used
        } else {
            rest.find(char::is_whitespace).unwrap_or(rest.len())
        };
        if found.is_none() {
            done.push_str(&rest[..used]);
        }
        rest = &rest[used..];
        // what follows a word without a space belongs to it: a full stop, or 's
        let tail = if found.is_some() { rest.find(char::is_whitespace).unwrap_or(rest.len()) } else { 0 };
        done.push_str(&rest[..tail]);
        rest = &rest[tail..];
    }
    done
}

struct Mine<'a> {
    written: &'a str,
    letters: Vec<char>,
    sound: Vec<char>,
    parts: usize,
}

impl<'a> Mine<'a> {
    fn new(word: &'a str) -> Option<Self> {
        let written = word.trim();
        let letters = letters(written);
        let parts = written.split_whitespace().count();
        (!letters.is_empty()).then(|| Self { written, sound: sound(&letters), letters, parts })
    }

    /// How many bytes at the start of the text are this word, if any.
    fn at_start(&self, text: &str) -> Option<usize> {
        let mut best = None;
        let mut end = 0;
        for _ in 0..self.parts + 2 {
            let from = end + (text[end..].len() - text[end..].trim_start().len());
            let word = &text[from..];
            let word = &word[..word.find(char::is_whitespace).unwrap_or(word.len())];
            if word.is_empty() || (end > 0 && text[end..from].contains('\n')) {
                break;
            }
            let bare = word.trim_end_matches(|c: char| !c.is_alphanumeric());
            let bare = bare.strip_suffix("'s").or(bare.strip_suffix("’s")).unwrap_or(bare);
            if self.is_like(&letters(&text[..from + bare.len()])) {
                best = Some(from + bare.len());
            }
            end = from + word.len();
            // a name may hold a full stop, as in "Dr. Nguyen", but no other word reaches over the end of a sentence
            if word.ends_with(['.', '!', '?', ',', ';', ':']) && !self.written.contains(&word[word.len() - 1..]) {
                break;
            }
        }
        best
    }

    fn is_like(&self, heard: &[char]) -> bool {
        if heard == self.letters {
            return true;
        }
        let (long, other) = (self.letters.len(), sound(heard));
        if long < 6 || other.first() != self.sound.first() || heard.len().abs_diff(long) > 2 {
            return false;
        }
        let (by_letter, by_sound) = (steps(heard, &self.letters), steps(&other, &self.sound));
        (by_sound == 0 && by_letter * 3 <= long) || (by_sound <= 1 && self.sound.len() >= 6 && by_letter * 2 <= long)
    }
}

fn letters(text: &str) -> Vec<char> {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The consonants as they sound. Vowels are what a model gets wrong first.
fn sound(letters: &[char]) -> Vec<char> {
    let mut made: Vec<char> = Vec::new();
    for (i, &letter) in letters.iter().enumerate() {
        let next = letters.get(i + 1);
        let heard: &[char] = match letter {
            'c' if matches!(next, Some('e' | 'i' | 'y')) => &['s'],
            'c' | 'q' => &['k'],
            'x' => &['k', 's'],
            'z' => &['s'],
            'p' if next == Some(&'h') => &['f'],
            'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'h' | 'w' if i > 0 => &[],
            _ => &[letter],
        };
        for &h in heard {
            if made.last() != Some(&h) {
                made.push(h);
            }
        }
    }
    made
}

/// How many letters must be changed, added or taken out to get from one word to the other.
fn steps(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let new = (before + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            before = std::mem::replace(&mut row[j + 1], new);
        }
    }
    row[b.len()]
}
