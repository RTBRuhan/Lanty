//! Smart spacing: make a transcript fit the text it's pasted into.
//!
//! Speech models write every transcript as a sentence of its own. Pasted into
//! the middle of something, that gives "helloHow are you." So before pasting,
//! Lanty looks at the text on both sides of the cursor and
//!
//! - adds the space that's missing before or after it,
//! - starts with a small letter when a sentence is already under way, and
//! - leaves out the final period when that sentence goes on.
//!
//! The surrounding text is only looked at, never stored or logged. When an app
//! doesn't tell what's there, the transcript is pasted as it is.

#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

/// The text next to the cursor, or next to the selection it will replace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    pub before: String,
    pub after: String,
}

/// Letters and digits of scripts that put spaces between words.
fn is_word(c: char) -> bool {
    let unspaced = matches!(c,
        '\u{0E00}'..='\u{0EFF}'     // Thai, Lao
        | '\u{1000}'..='\u{109F}'   // Burmese
        | '\u{1780}'..='\u{17FF}'   // Khmer
        | '\u{2E80}'..='\u{9FFF}'   // Chinese, Japanese
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FF00}'..='\u{FFEF}'
        | '\u{20000}'..='\u{3FFFF}');
    c.is_alphanumeric() && !unspaced
}

fn opens(c: char) -> bool {
    matches!(c, '(' | '[' | '{' | '“' | '‘' | '«' | '¿' | '¡')
}

fn closes(c: char) -> bool {
    matches!(
        c,
        '.' | ',' | '!' | '?' | ';' | ':' | ')' | ']' | '}' | '”' | '’' | '»' | '…' | '%'
    )
}

/// Whether a word typed right after `before` would be glued to it.
fn needs_space_after(before: &str) -> bool {
    let mut back = before.chars().rev();
    let Some(last) = back.next() else {
        return false;
    };
    if matches!(last, '"' | '\'') {
        // Straight quotes look the same on both ends: an opening one has
        // nothing in front of it.
        return back.next().is_some_and(|c| !c.is_whitespace() && !opens(c));
    }
    // Not after "/", "@", "-" and the like: that's an address or a compound.
    is_word(last) || closes(last)
}

/// Whether the sentence in `before` is still under way.
fn is_mid_sentence(before: &str) -> bool {
    before
        .chars()
        .rev()
        .find(|c| *c == '\n' || !c.is_whitespace())
        .is_some_and(|c| is_word(c) || matches!(c, ',' | ';'))
}

/// `text` starting with a small letter, unless its first word is a name, an
/// abbreviation or "I". `is_everyday` knows ordinary lowercase words.
fn uncapitalized(text: &str, is_everyday: &dyn Fn(&str) -> bool) -> String {
    let end = text
        .find(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .unwrap_or(text.len());
    let (word, rest) = text.split_at(end);
    let mut letters = word.chars();
    let starts_big = letters.next().is_some_and(char::is_uppercase);
    let is_i = matches!(word.split(['\'', '’']).next(), Some("I"));
    if !starts_big || is_i || letters.any(char::is_uppercase) {
        return text.to_string();
    }
    let small = word.to_lowercase();
    if is_everyday(&small) {
        small + rest
    } else {
        text.to_string()
    }
}

/// Adapts `text` to where it's about to go.
pub fn fit(text: &str, around: &Surroundings, is_everyday: &dyn Fn(&str) -> bool) -> String {
    let mut fitted = if is_mid_sentence(&around.before) {
        uncapitalized(text, is_everyday)
    } else {
        text.to_string()
    };

    // The next thing on the same line, past any spaces.
    let goes_on = around
        .after
        .chars()
        .find(|c| *c == '\n' || !c.is_whitespace())
        .is_some_and(|c| c.is_lowercase() || matches!(c, '.' | ',' | ';' | ':' | '!' | '?'));
    if goes_on && fitted.ends_with('.') && !fitted.ends_with("..") {
        fitted.pop();
    }

    let first = fitted.chars().next();
    if needs_space_after(&around.before)
        && first
            .is_some_and(|c| is_word(c) || opens(c) || matches!(c, '"' | '\'' | '$' | '#' | '@'))
    {
        fitted.insert(0, ' ');
    }
    let last = fitted.chars().next_back();
    if last.is_some_and(|c| is_word(c) || closes(c) || c == '"')
        && around.after.starts_with(|c| is_word(c) || opens(c))
    {
        fitted.push(' ');
    }
    fitted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everyday(word: &str) -> bool {
        "how are you and then the this is it's we go send so"
            .split(' ')
            .any(|w| w == word)
    }

    fn fitted(before: &str, text: &str, after: &str) -> String {
        let around = Surroundings {
            before: before.into(),
            after: after.into(),
        };
        fit(text, &around, &everyday)
    }

    #[test]
    fn adds_the_missing_space() {
        assert_eq!(fitted("Hello.", "How are you?", ""), " How are you?");
        assert_eq!(fitted("I think", "So.", ""), " so.");
        assert_eq!(fitted("(see above)", "Then", ""), " Then");
        assert_eq!(fitted("", "And then", "we go"), "And then ");
    }

    #[test]
    fn leaves_good_spacing_alone() {
        assert_eq!(fitted("", "How are you?", ""), "How are you?");
        assert_eq!(fitted("Hello. ", "How are you?", ""), "How are you?");
        assert_eq!(fitted("Hello.\n", "How are you?", ""), "How are you?");
        assert_eq!(fitted("", "Then", " we go"), "Then");
        // Nothing to add before a comma.
        assert_eq!(fitted("Hello", ", you", ""), ", you");
    }

    #[test]
    fn no_space_where_it_would_break_something() {
        for before in ["(", "“", "https://", "user@", "well-", "say \"", "#"] {
            assert_eq!(fitted(before, "Ruhan", ""), "Ruhan", "{before:?}");
        }
        assert_eq!(fitted("he said \"hi\"", "Ruhan", ""), " Ruhan");
    }

    #[test]
    fn continues_a_sentence_in_small_letters() {
        assert_eq!(fitted("I wonder ", "How are you?", ""), "how are you?");
        assert_eq!(fitted("Well,", "This is it.", ""), " this is it.");
        // Sentences and lines start with a capital.
        assert_eq!(fitted("Done. ", "This is it.", ""), "This is it.");
        assert_eq!(fitted("Dear Sam\n", "This is it.", ""), "This is it.");
    }

    #[test]
    fn names_and_i_keep_their_capital() {
        for text in ["Ruhan is", "I am", "I'm", "I’ll go", "NASA is", "GitHub is"] {
            assert_eq!(fitted("and ", text, ""), text);
        }
    }

    #[test]
    fn drops_the_period_when_the_sentence_goes_on() {
        assert_eq!(fitted("", "Send this.", " and go"), "Send this");
        assert_eq!(fitted("so ", "This.", "."), "this");
        assert_eq!(fitted("", "This is it.", " Then we go"), "This is it.");
        assert_eq!(fitted("", "This is it.", "\nthen"), "This is it.");
        assert_eq!(fitted("", "This is it...", " and"), "This is it...");
        assert_eq!(fitted("", "How are you?", " and"), "How are you?");
    }

    #[test]
    fn scripts_without_spaces_get_none() {
        assert_eq!(fitted("你好", "世界", "吗"), "世界");
        assert_eq!(fitted("สวัสดี", "ครับ", ""), "ครับ");
    }
}
