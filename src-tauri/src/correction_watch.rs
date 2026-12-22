//! Watches a freshly pasted transcript for spelling corrections.
//!
//! After a paste, the text box is read now and then until the user sends the
//! text, leaves the box, dictates again or [`LONGEST_WATCH`] passes. The last
//! version is compared with the pasted one by `learned_words`. Password fields
//! are never read, and the text itself is neither stored nor logged.

use crate::learned_words::{find_corrections, learn_all, still_there};
use crate::paste_target::{same, start_automation};
use log::{debug, info};
use std::collections::HashSet;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tauri::AppHandle;
use windows::core::HSTRING;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Globalization::{ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory};
use windows::Win32::System::Com::{CoCreateInstance, CoUninitialize, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_TextPatternId,
    UIA_ValuePatternId,
};

const LONGEST_WATCH: Duration = Duration::from_secs(180);
/// Longer texts are documents: slow to read, and mostly not the transcript.
const MAX_TEXT: usize = 20_000;

/// Goes up with every dictation; a watch ends when it's no longer the latest.
static LATEST: AtomicU64 = AtomicU64::new(0);

/// Ends the current watch, which still learns from what it saw. Call when a
/// new dictation starts.
pub fn finish() {
    LATEST.fetch_add(1, Ordering::SeqCst);
}

/// Watches the focused text box, where `pasted` just landed.
pub fn start(app: AppHandle, pasted: String) {
    let id = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
    let started = thread::Builder::new()
        .name("correction-watch".into())
        .spawn(move || {
            // SAFETY: COM is initialized on this thread by `start_automation`,
            // and every COM object is dropped inside `watch`.
            unsafe {
                let corrections = watch(id, &pasted);
                learn_all(&app, &corrections);
                CoUninitialize();
            }
        });
    if let Err(e) = started {
        log::warn!("[corrections] couldn't start watching: {e}");
    }
}

unsafe fn watch(id: u64, pasted: &str) -> Vec<(String, String)> {
    let Ok(automation) = start_automation() else {
        return Vec::new();
    };
    let Ok(element) = automation.GetFocusedElement() else {
        return Vec::new();
    };
    if element.CurrentIsPassword().is_ok_and(|p| p.as_bool()) {
        return Vec::new();
    }
    let Some((baseline, range)) = wait_for_paste(&element, &normalize(pasted)) else {
        debug!("[corrections] can't find the paste in the text box; not watching");
        return Vec::new();
    };
    debug!("[corrections] watching");

    let began = Instant::now();
    let mut previous = baseline.clone();
    // The latest text that stayed the same between two looks, so not one the
    // user was in the middle of typing.
    let mut settled = baseline.clone();
    let last = loop {
        let pause = if began.elapsed() < Duration::from_secs(30) {
            400
        } else {
            1000
        };
        thread::sleep(Duration::from_millis(pause));
        let Some(now) = read(&element) else {
            break settled;
        };
        if now != previous && !still_there(&baseline, range.clone(), &now) {
            break settled;
        }
        let moved_on = LATEST.load(Ordering::SeqCst) != id
            || !automation
                .GetFocusedElement()
                .is_ok_and(|focused| same(&automation, &focused, &element));
        if moved_on || began.elapsed() >= LONGEST_WATCH {
            break now;
        }
        if now == previous {
            settled = now;
        } else {
            previous = now;
        }
    };
    debug!("[corrections] done watching; edited: {}", last != baseline);
    if last == baseline {
        return Vec::new();
    }
    let Some(dictionary) = Dictionary::open() else {
        info!("[corrections] no Windows dictionary; can't tell names from everyday words");
        return Vec::new();
    };
    find_corrections(&baseline, range, &last, &|word| dictionary.has(word))
}

/// The text box's content once the paste shows up in it, and where it is.
unsafe fn wait_for_paste(
    element: &IUIAutomationElement,
    pasted: &str,
) -> Option<(String, Range<usize>)> {
    let pasted = pasted.trim();
    if pasted.is_empty() {
        return None;
    }
    for _ in 0..10 {
        let text = read(element)?;
        if let Some(start) = text.rfind(pasted) {
            return Some((text, start..start + pasted.len()));
        }
        thread::sleep(Duration::from_millis(150));
    }
    None
}

unsafe fn read(element: &IUIAutomationElement) -> Option<String> {
    let value = element
        .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        .and_then(|value| value.CurrentValue())
        .or_else(|_| {
            element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)?
                .DocumentRange()?
                .GetText(MAX_TEXT as i32 + 1)
        })
        .ok()?;
    let text = normalize(&value.to_string());
    (text.len() <= MAX_TEXT).then_some(text)
}

/// Text boxes change line breaks and spaces, and rich ones add placeholders.
fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{a0}', " ")
        .replace(['\u{fffc}', '\u{200b}'], "")
}

/// Windows' own spell checker, to tell everyday words from names and terms.
pub(crate) struct Dictionary {
    checkers: Vec<ISpellChecker>,
    /// Words the user added to Windows' dictionary: names and terms, not
    /// everyday words, though the checkers accept them.
    added: HashSet<String>,
}

impl Dictionary {
    /// COM must be set up on the calling thread.
    pub(crate) unsafe fn open() -> Option<Self> {
        let factory: ISpellCheckerFactory =
            CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let checkers: Vec<_> = crate::system_languages::system_languages()
            .iter()
            .map(String::as_str)
            .chain(["en-US"])
            .filter_map(|language| factory.CreateSpellChecker(&HSTRING::from(language)).ok())
            // A checker for another script passes every Latin word unchecked.
            .filter(|checker| !knows(checker, "xqzvbrlt"))
            .collect();
        (!checkers.is_empty()).then(|| Self {
            checkers,
            added: words_added_by_user(),
        })
    }

    /// Whether `word`, in lowercase, is an everyday one.
    pub(crate) fn has(&self, word: &str) -> bool {
        !self.added.contains(word) && self.checkers.iter().any(|checker| knows(checker, word))
    }
}

/// Everything in the user's own Windows dictionaries, in lowercase.
fn words_added_by_user() -> HashSet<String> {
    let Some(folder) = std::env::var_os("APPDATA")
        .map(|appdata| std::path::PathBuf::from(appdata).join(r"Microsoft\Spelling"))
    else {
        return HashSet::new();
    };
    let languages = std::fs::read_dir(folder).into_iter().flatten().flatten();
    languages
        .filter_map(|language| std::fs::read(language.path().join("default.dic")).ok())
        .flat_map(|bytes| {
            // UTF-16, after a byte order mark.
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16_lossy(&units)
                .lines()
                .map(|line| line.trim_matches(['\u{feff}', ' ']).to_lowercase())
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether `checker` finds nothing wrong with `word`. A failed check counts as
/// known, so that nothing is learned on a guess.
fn knows(checker: &ISpellChecker, word: &str) -> bool {
    let word = HSTRING::from(word);
    // SAFETY: `word` is a valid string for the length of the call.
    unsafe {
        let Ok(errors) = checker.Check(&word) else {
            return true;
        };
        let mut error = None;
        errors.Next(&mut error) != S_OK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_knows_everyday_words_and_not_names() {
        // SAFETY: COM is initialized first, on this test's own thread.
        unsafe {
            start_automation().unwrap();
            // Windows installs without any spelling language have no dictionary.
            let Some(dictionary) = Dictionary::open() else {
                return;
            };
            for word in ["candy", "whisper", "there", "using"] {
                assert!(dictionary.has(word), "{word}");
            }
            for word in ["lanty", "ruhan", "wispr"] {
                assert!(!dictionary.has(word), "{word}");
            }
        }
    }
}
