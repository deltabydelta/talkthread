//! Looks at what a style made of a text. A small model can lose a number, turn a sentence around or write something that
//! nobody said. In all these cases the user's own words are the better answer.
use std::collections::BTreeSet;

/// How much of a rewritten text must be the speaker's own words.
const OWN: f64 = 0.5;

/// Words that every letter has and that say nothing about the matter.
const POLITE: &str = "dear hello hey good morning afternoon evening sir madam colleague colleagues team everyone all \
    best kind warm regards sincerely yours faithfully thank thanks cheers please writing write inform ask would could \
    like let know wanted hope well appreciate grateful kindly subject";
/// Small words that join the others.
const SMALL: &str = "a an and are as at be been but by can did do does for from had has have he her his i if in into is \
    it its me my of off on or our out she should so some that the their them there these they this those to up us was \
    we were what when where which while who will with you your";
const NO: &str = "no not never none nobody nothing nor neither cannot without avoid refuse unable nowhere";

/// Takes out the places that the model left for a name.
pub fn tidy(answer: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in answer.trim().lines().map(str::trim_end) {
        let bare = line.trim();
        let alone = bare.starts_with('[') && bare.ends_with(']') && !bare[1..bare.len() - 1].contains(['[', ']']);
        let greeting = bare.split_once('[').is_some_and(|(before, after)| {
            matches!(before.trim().to_lowercase().as_str(), "dear" | "hi" | "hello")
                && after.trim_end_matches([',', ']']).len() < 40
        });
        if greeting {
            lines.push("Hello,");
        } else if !alone {
            lines.push(line);
        }
    }
    let text = lines.join("\n");
    let had_name = answer.trim_end().ends_with(']') && !text.trim_end().ends_with(']');
    let text = text.trim_end();
    if had_name { text.trim_end_matches(',').to_owned() } else { text.to_owned() }
}

/// What is wrong with the rewritten text, in words for the user. None if it can be used.
pub fn problem(spoken: &str, written: &str) -> Option<&'static str> {
    if written.trim().is_empty() {
        return Some("The style gave no text");
    }
    if written.contains('[') && !spoken.contains('[') {
        return Some("The style left a gap");
    }
    let (before, after) = (words(spoken), words(written));
    let (numbers_before, numbers_after) = (numbers(&before), numbers(&after));
    // "One" is more often a word than a number, so it may come and go.
    let differs = |a: &BTreeSet<String>, b: &BTreeSet<String>| a.difference(b).any(|n| n != "1");
    if differs(&numbers_before, &numbers_after) {
        return Some("The style lost a number");
    }
    if differs(&numbers_after, &numbers_before) {
        return Some("The style added a number");
    }
    if denies_otherwise(&before, &after) {
        return Some("The style lost a “not”");
    }
    if denies_otherwise(&after, &before) {
        return Some("The style added a “not”");
    }
    let telling: Vec<&String> = after.iter().filter(|w| tells(w)).collect();
    let own = telling.iter().filter(|w| before.iter().any(|b| related(b, w))).count();
    if (own as f64) < OWN * telling.len() as f64 || after.len() > 3 * before.len() + 40 {
        return Some("The style changed too much");
    }
    None
}

/// A word that carries some of the matter.
fn tells(word: &str) -> bool {
    let common = |list: &str| list.split_whitespace().any(|w| w == word);
    word.chars().any(char::is_alphabetic)
        && number(word).is_none()
        && !denies(word)
        && !common(POLITE)
        && !common(SMALL)
}

fn denies(word: &str) -> bool {
    word.ends_with("n't") || NO.split_whitespace().any(|w| w == word)
}

/// What each "not" of a text speaks about: the telling words after it, as far as the thought goes.
fn denied(text: &[String]) -> impl Iterator<Item = Vec<&String>> {
    let ends = |w: &&String| !matches!(w.as_str(), "and" | "but" | "so" | "because" | "if" | "when" | "that");
    let places = text.iter().enumerate().filter(|(_, w)| denies(w)).map(|(i, _)| i + 1);
    places.map(move |i| text[i..].iter().take(6).take_while(ends).filter(|w| tells(w)).collect())
}

/// Whether one text says "not running" and the other only "running". A part that the other text leaves out does not
/// count: a shorter text may drop a whole thought together with its "not".
fn denies_otherwise(one: &[String], other: &[String]) -> bool {
    let known: Vec<&String> = denied(other).flatten().collect();
    denied(one)
        .filter_map(|about| about.first().copied())
        .any(|word| other.iter().any(|w| related(w, word)) && !known.iter().any(|w| related(w, word)))
}

/// Small letters, no marks at the ends. "Don’t" and "2.5" stay whole, "12,000" becomes "12000".
fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace('’', "'");
    let split = text.split(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—' | '/' | ':'));
    let bare = split.map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()));
    bare.filter(|w| !w.is_empty())
        .map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) { w.replace(',', "") } else { w.to_owned() })
        .collect()
}

fn numbers(words: &[String]) -> BTreeSet<String> {
    words.iter().filter_map(|w| number(w)).collect()
}

fn number(word: &str) -> Option<String> {
    const NAMES: [(&str, &str, u32); 20] = [
        ("one", "first", 1),
        ("two", "second", 2),
        ("three", "third", 3),
        ("four", "fourth", 4),
        ("five", "fifth", 5),
        ("six", "sixth", 6),
        ("seven", "seventh", 7),
        ("eight", "eighth", 8),
        ("nine", "ninth", 9),
        ("ten", "tenth", 10),
        ("eleven", "eleventh", 11),
        ("twelve", "twelfth", 12),
        ("twenty", "twentieth", 20),
        ("thirty", "thirtieth", 30),
        ("forty", "fortieth", 40),
        ("fifty", "fiftieth", 50),
        ("sixty", "sixtieth", 60),
        ("seventy", "seventieth", 70),
        ("eighty", "eightieth", 80),
        ("ninety", "ninetieth", 90),
    ];
    if let Some((.., value)) = NAMES.iter().find(|(name, order, _)| *name == word || *order == word) {
        return Some(value.to_string());
    }
    let digits: String = word.chars().skip_while(|c| !c.is_ascii_digit()).collect();
    let end = digits.find(|c: char| c.is_alphabetic() || c == '%').unwrap_or(digits.len());
    let value = digits[..end].trim_end_matches('.').trim_end_matches(".00").to_owned();
    (!value.is_empty()).then_some(value)
}

/// "Lift" and "lifting", "colour" and "color", but not "there" and "the".
fn related(a: &str, b: &str) -> bool {
    let same = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let (short, long) = (a.chars().count().min(b.chars().count()), a.chars().count().max(b.chars().count()));
    a == b || (same >= 4 && 2 * same >= long) || (same >= 3 && same == short && long - short <= 3)
}
