//! Words Lanty learned from the user's own corrections.
//!
//! When the user fixes a word in freshly pasted text, `correction_watch` hands
//! the text before and after to [`find_corrections`]. What qualifies is saved
//! as "heard -> written" in `Data/learned_words.json` and applied to every
//! later transcript. Nothing else of the text is kept, and nothing is logged.
//!
//! Most edits are not corrections: people reword, add and delete. A pair is
//! only learned when both sides look alike, the new spelling is a name or term
//! rather than an everyday word, and replacing what was heard is safe.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use serde::{Deserialize, Serialize};
use specta::Type;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use tauri::{AppHandle, Emitter};

const FILE_NAME: &str = "learned_words.json";
const MAX_WORDS: usize = 500;
const MAX_LENGTH: usize = 60;
/// Longest phrase learned as one, on either side.
const MAX_PHRASE: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct LearnedWord {
    /// What the speech model writes, in lowercase.
    pub heard: String,
    /// What the user wants instead.
    pub written: String,
}

#[derive(Default, Serialize, Deserialize)]
struct FileContents {
    words: Vec<LearnedWord>,
}

struct Store {
    path: PathBuf,
    words: Mutex<Vec<LearnedWord>>,
}

static STORE: OnceLock<Store> = OnceLock::new();

impl Store {
    fn lock(&self) -> MutexGuard<'_, Vec<LearnedWord>> {
        self.words.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, words: &[LearnedWord]) -> Result<(), String> {
        let contents = FileContents {
            words: words.to_vec(),
        };
        let json = serde_json::to_string_pretty(&contents).map_err(|e| e.to_string())?;
        // Never leave a half-written file behind.
        let temporary = self.path.with_extension("json.tmp");
        std::fs::write(&temporary, json)
            .and_then(|()| std::fs::rename(&temporary, &self.path))
            .map_err(|e| format!("Couldn't save the learned words: {e}"))
    }
}

/// Loads the saved words. Call once at startup.
pub fn init(app: &AppHandle) {
    let path = match crate::portable::app_data_dir(app) {
        Ok(dir) => dir.join(FILE_NAME),
        Err(e) => {
            log::warn!("No folder for the learned words: {e}");
            return;
        }
    };
    let words = match std::fs::read_to_string(&path) {
        Ok(json) => match serde_json::from_str::<FileContents>(&json) {
            Ok(contents) => contents.words,
            Err(e) => {
                // Hand-edited, perhaps. Keep it rather than overwrite it.
                log::warn!("Couldn't read {FILE_NAME}, keeping it as a backup: {e}");
                let _ = std::fs::rename(&path, path.with_extension("json.bak"));
                Vec::new()
            }
        },
        Err(_) => Vec::new(),
    };
    log::info!("Loaded {} learned word(s)", words.len());
    let _ = STORE.set(Store {
        path,
        words: Mutex::new(words),
    });
}

fn all() -> Vec<LearnedWord> {
    STORE.get().map(|s| s.lock().clone()).unwrap_or_default()
}

/// The user's spellings, for matching words that sound nearly the same.
pub fn spellings() -> Vec<String> {
    let mut spellings: Vec<String> = all().into_iter().map(|w| w.written).collect();
    spellings.sort();
    spellings.dedup();
    spellings
}

/// Applies `change` and saves; the words stay as they were if saving fails.
fn update(app: &AppHandle, change: impl FnOnce(&mut Vec<LearnedWord>)) -> Result<(), String> {
    let store = STORE.get().ok_or("The learned words aren't loaded")?;
    let mut words = store.lock();
    let mut changed = words.clone();
    change(&mut changed);
    if *words != changed {
        store.save(&changed)?;
        *words = changed;
        let _ = app.emit("learned-words-changed", ());
    }
    Ok(())
}

fn learn(words: &mut Vec<LearnedWord>, heard: &str, written: &str) {
    let heard = heard.to_lowercase();
    // Changing a word back means it shouldn't have been learned.
    let before = words.len();
    words.retain(|w| !(w.written.to_lowercase() == heard && w.heard == written.to_lowercase()));
    if words.len() != before {
        return;
    }
    words.retain(|w| w.heard != heard);
    words.insert(
        0,
        LearnedWord {
            heard,
            written: written.to_string(),
        },
    );
    words.truncate(MAX_WORDS);
}

pub fn learn_all(app: &AppHandle, corrections: &[(String, String)]) {
    if corrections.is_empty() {
        return;
    }
    let result = update(app, |words| {
        for (heard, written) in corrections {
            learn(words, heard, written);
        }
    });
    match result {
        Ok(()) => log::info!("Learned from {} correction(s)", corrections.len()),
        Err(e) => log::warn!("{e}"),
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_learned_words() -> Vec<LearnedWord> {
    all()
}

#[tauri::command]
#[specta::specta]
pub fn add_learned_word(app: AppHandle, heard: String, written: String) -> Result<(), String> {
    let heard = words_of(&heard)
        .iter()
        .map(|w| w.core)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let written = written.split_whitespace().collect::<Vec<_>>().join(" ");
    if heard.is_empty() || written.is_empty() {
        return Err("Both words are needed".into());
    }
    if heard.chars().count() > MAX_LENGTH || written.chars().count() > MAX_LENGTH {
        return Err("That is too long for a word".into());
    }
    update(&app, |words| {
        words.retain(|w| w.heard != heard);
        words.insert(0, LearnedWord { heard, written });
        words.truncate(MAX_WORDS);
    })
}

#[tauri::command]
#[specta::specta]
pub fn remove_learned_word(app: AppHandle, heard: String) -> Result<(), String> {
    update(&app, |words| words.retain(|w| w.heard != heard))
}

/// A word in a text, without the punctuation around it.
#[derive(Clone, Copy, Debug)]
struct Word<'a> {
    core: &'a str,
    /// Where `core` starts in the text.
    start: usize,
    /// Whether punctuation separates it from the next word.
    closed: bool,
    /// Whether it starts a sentence, where a capital means nothing.
    opens_sentence: bool,
}

fn words_of(text: &str) -> Vec<Word<'_>> {
    let mut words = Vec::new();
    let mut position = 0;
    let mut opens_sentence = true;
    for piece in text.split_inclusive(char::is_whitespace) {
        let start = position;
        position += piece.len();
        let trimmed = piece.trim_end();
        let core = trimmed.trim_matches(|c: char| !c.is_alphanumeric());
        if !core.is_empty() {
            let offset = trimmed.find(core).unwrap_or(0);
            let tail = &trimmed[offset + core.len()..];
            words.push(Word {
                core,
                start: start + offset,
                closed: !tail.is_empty(),
                opens_sentence,
            });
            opens_sentence = tail.contains(['.', '!', '?', ':']);
        }
        opens_sentence |= piece.ends_with('\n');
    }
    words
}

/// Replaces what was heard with the user's spelling, longest phrases first.
pub fn apply(text: String) -> String {
    let words = all();
    if words.is_empty() {
        return text;
    }
    apply_words(&text, &words)
}

/// Whether `span` says `heard`, and if so, how much of its last word to
/// replace: a possessive keeps its "'s".
fn matched_length(span: &[Word], heard: &[&str]) -> Option<usize> {
    let (last, first) = span.split_last()?;
    let (last_heard, first_heard) = heard.split_last()?;
    let same = |word: &Word, heard: &str| !word.closed && word.core.to_lowercase() == heard;
    if first.len() != first_heard.len() || !first.iter().zip(first_heard).all(|(w, h)| same(w, h)) {
        return None;
    }
    if last.core.to_lowercase() == *last_heard {
        return Some(last.core.len());
    }
    let owner = last
        .core
        .strip_suffix("'s")
        .or_else(|| last.core.strip_suffix("’s"))?;
    (owner.to_lowercase() == *last_heard).then_some(owner.len())
}

fn apply_words(text: &str, learned: &[LearnedWord]) -> String {
    let words = words_of(text);
    let mut phrases: Vec<(Vec<&str>, &str)> = learned
        .iter()
        .map(|w| (w.heard.split(' ').collect(), w.written.as_str()))
        .collect();
    phrases.sort_by_key(|(heard, _)| std::cmp::Reverse(heard.len()));

    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < words.len() {
        let hit = phrases.iter().find_map(|(heard, written)| {
            let span = words.get(i..i + heard.len())?;
            Some((span, matched_length(span, heard)?, *written))
        });
        let Some((span, length, written)) = hit else {
            i += 1;
            continue;
        };
        result.push_str(&text[copied..span[0].start]);
        result.push_str(written);
        copied = span[span.len() - 1].start + length;
        i += span.len();
    }
    result.push_str(&text[copied..]);
    result
}

/// Pairs of equal words in `a` and `b`, in order (longest common subsequence).
fn align(a: &[Word], b: &[Word]) -> Vec<(usize, usize)> {
    let same = |i: usize, j: usize| a[i].core == b[j].core;
    let mut head = 0;
    while head < a.len() && head < b.len() && same(head, head) {
        head += 1;
    }
    let mut tail = 0;
    while tail < a.len() - head
        && tail < b.len() - head
        && same(a.len() - 1 - tail, b.len() - 1 - tail)
    {
        tail += 1;
    }
    let (rows, columns) = (a.len() - head - tail, b.len() - head - tail);
    let mut pairs: Vec<_> = (0..head).map(|i| (i, i)).collect();
    // Far more changed than a correction would; skip the quadratic part.
    if rows * columns <= 1_000_000 {
        let width = columns + 1;
        let mut length = vec![0u32; (rows + 1) * width];
        for i in (0..rows).rev() {
            for j in (0..columns).rev() {
                length[i * width + j] = if same(head + i, head + j) {
                    length[(i + 1) * width + j + 1] + 1
                } else {
                    length[(i + 1) * width + j].max(length[i * width + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < rows && j < columns {
            if same(head + i, head + j) {
                pairs.push((head + i, head + j));
                i += 1;
                j += 1;
            } else if length[(i + 1) * width + j] >= length[i * width + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    pairs.extend((0..tail).rev().map(|k| (a.len() - 1 - k, b.len() - 1 - k)));
    pairs
}

/// Whether most of the pasted text is still in `now`. If not, it was sent,
/// deleted or rewritten, and says nothing about spelling.
pub fn still_there(before: &str, pasted: Range<usize>, now: &str) -> bool {
    let old = words_of(before);
    let new = words_of(now);
    let inside = |i: usize| pasted.contains(&old[i].start);
    let total = (0..old.len()).filter(|i| inside(*i)).count();
    // Of one or two words, all may have been corrected.
    if total <= 2 {
        return !new.is_empty() && new.len() + 2 >= old.len();
    }
    let kept = align(&old, &new).iter().filter(|(i, _)| inside(*i)).count();
    kept * 2 >= total
}

/// The spelling corrections that turn `before` into `after`, looking only at
/// the `pasted` part of `before`. `is_common` tells whether a lowercase word is
/// an everyday one.
pub fn find_corrections(
    before: &str,
    pasted: Range<usize>,
    after: &str,
    is_common: &dyn Fn(&str) -> bool,
) -> Vec<(String, String)> {
    let old = words_of(before);
    let new = words_of(after);
    let mut found = Vec::new();
    let mut pairs = align(&old, &new);
    pairs.push((old.len(), new.len()));

    let (mut i, mut j) = (0, 0);
    for (next_i, next_j) in pairs {
        let (from, to) = (&old[i..next_i], &new[j..next_j]);
        (i, j) = (next_i + 1, next_j + 1);
        let fits = |side: &[Word]| (1..=MAX_PHRASE).contains(&side.len());
        if !fits(from) || !fits(to) || !from.iter().all(|w| pasted.contains(&w.start)) {
            continue;
        }
        let one_by_one: Vec<_> = if from.len() == to.len() {
            from.iter()
                .zip(to)
                .map(|(f, t)| correction(&[*f], &[*t], is_common))
                .collect()
        } else {
            Vec::new()
        };
        if !one_by_one.is_empty() && one_by_one.iter().all(Option::is_some) {
            found.extend(one_by_one.into_iter().flatten());
        } else if let Some(phrase) = correction(from, to, is_common) {
            found.push(phrase);
        } else {
            found.extend(one_by_one.into_iter().flatten());
        }
    }
    found
}

fn correction(
    from: &[Word],
    to: &[Word],
    is_common: &dyn Fn(&str) -> bool,
) -> Option<(String, String)> {
    let join = |words: &[Word]| words.iter().map(|w| w.core).collect::<Vec<_>>().join(" ");
    let letters = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let (heard, written) = (join(from).to_lowercase(), join(to));
    let (heard_letters, written_letters) = (letters(&heard), letters(&written.to_lowercase()));
    if written_letters.chars().count() < 2
        || !written.chars().any(char::is_alphabetic)
        || heard.chars().count() > MAX_LENGTH
        || written.chars().count() > MAX_LENGTH
    {
        return None;
    }

    // "GitHub", "iPhone": nobody capitalizes like that by accident.
    let deliberate =
        |w: &str| w.chars().skip(1).any(char::is_uppercase) && w.chars().any(char::is_lowercase);
    // A dictionary has nothing to say about "GPT4".
    let everyday =
        |w: &str| !w.contains(|c: char| c.is_ascii_digit()) && is_common(&w.to_lowercase());

    if heard == written.to_lowercase() {
        let capital = to[0].core.starts_with(char::is_uppercase) && !to[0].opens_sentence;
        let special = to.iter().any(|w| deliberate(w.core))
            || (capital && !to.iter().any(|w| everyday(w.core)));
        return special.then_some((heard, written));
    }

    let similar = strsim::normalized_levenshtein(&heard_letters, &written_letters) >= 0.5;
    let special = to.iter().any(|w| deliberate(w.core) || !everyday(w.core));
    // "candy" -> "Lanty" would ruin every later "candy".
    let safe = from.len() > 1 || !everyday(from[0].core);
    (similar && special && safe).then_some((heard, written))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DICTIONARY: &str = "a the i am using to is talk said say open app please my name great \
        good whisper flow of course their there house over it he his friend and now send for \
        candy land tea big work works hello new";

    fn common(word: &str) -> bool {
        DICTIONARY.split_whitespace().any(|w| w == word)
    }

    fn learned(before: &str, after: &str) -> Vec<(String, String)> {
        find_corrections(before, 0..before.len(), after, &common)
    }

    fn pair(heard: &str, written: &str) -> Vec<(String, String)> {
        vec![(heard.to_string(), written.to_string())]
    }

    fn word(heard: &str, written: &str) -> LearnedWord {
        LearnedWord {
            heard: heard.into(),
            written: written.into(),
        }
    }

    #[test]
    fn learns_a_respelled_name() {
        assert_eq!(
            learned("My name is Rohan.", "My name is Ruhan."),
            pair("rohan", "Ruhan")
        );
        assert_eq!(
            learned("I am using Lanti, please", "I am using Lanty, please"),
            pair("lanti", "Lanty")
        );
    }

    #[test]
    fn learns_split_and_joined_words() {
        assert_eq!(
            learned("open the land tea app", "open the Lanty app"),
            pair("land tea", "Lanty")
        );
        assert_eq!(
            learned("I am using whisper flow", "I am using Wispr Flow"),
            pair("whisper flow", "Wispr Flow")
        );
    }

    #[test]
    fn learns_two_fixes_side_by_side_separately() {
        assert_eq!(
            learned("I said Rohan Lanti now", "I said Ruhan Lanty now"),
            [pair("rohan", "Ruhan"), pair("lanti", "Lanty")].concat()
        );
    }

    #[test]
    fn learns_deliberate_capitals_but_not_ordinary_ones() {
        assert_eq!(
            learned("open github now", "open GitHub now"),
            pair("github", "GitHub")
        );
        assert!(learned("open the house", "Open the House").is_empty());
        assert!(learned("i said it works", "i said IT works").is_empty());
        // Splitting a sentence capitalizes its first word.
        assert!(learned("hello rohan works", "hello. Rohan works").is_empty());
    }

    #[test]
    fn rewording_teaches_nothing() {
        assert!(learned("it is good work", "it is great work").is_empty());
        assert!(learned("my friend is there", "my friend is their").is_empty());
        assert!(learned("send it to Rohan", "send it to Beatrix").is_empty());
        assert!(learned("send it now", "send it to my friend now").is_empty());
        assert!(learned("send it now please", "send it").is_empty());
    }

    #[test]
    fn never_replaces_an_everyday_word() {
        assert!(learned("I am using candy", "I am using Lanty").is_empty());
    }

    #[test]
    fn edits_outside_the_pasted_text_are_ignored() {
        let before = "hello Rohan. my name is Lanti";
        let after = "hello Ruhan. my name is Lanty";
        let pasted = before.find("my").unwrap()..before.len();
        assert_eq!(
            find_corrections(before, pasted, after, &common),
            pair("lanti", "Lanty")
        );
    }

    #[test]
    fn notices_when_the_text_is_gone() {
        let before = "please send it to my friend Rohan";
        let all = 0..before.len();
        assert!(still_there(
            before,
            all.clone(),
            "please send it to my friend Ruhan"
        ));
        assert!(!still_there(before, all.clone(), ""));
        assert!(!still_there(before, all, "Type a message"));
        assert!(still_there("Rohan", 0..5, "Ruhan"));
        assert!(!still_there("Rohan", 0..5, ""));
    }

    #[test]
    fn applies_words_and_keeps_everything_around_them() {
        let words = [
            word("rohan", "Ruhan"),
            word("whisper flow", "Wispr Flow"),
            word("lanti", "Lanty"),
        ];
        assert_eq!(
            apply_words("Hi Rohan, (rohan's)  whisper flow\nand LANTI!", &words),
            "Hi Ruhan, (Ruhan's)  Wispr Flow\nand Lanty!"
        );
        // Not inside other words, and not across punctuation.
        assert_eq!(
            apply_words("Rohanson whisper, flow", &words),
            "Rohanson whisper, flow"
        );
    }

    #[test]
    fn changing_a_word_back_forgets_it() {
        let mut words = Vec::new();
        learn(&mut words, "Rohan", "Ruhan");
        assert_eq!(words, [word("rohan", "Ruhan")]);
        learn(&mut words, "Rohan", "Rohaan");
        assert_eq!(words, [word("rohan", "Rohaan")]);
        learn(&mut words, "Rohaan", "Rohan");
        assert!(words.is_empty());
    }
}
