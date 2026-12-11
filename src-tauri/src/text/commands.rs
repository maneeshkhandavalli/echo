//! Spoken formatting commands ("new paragraph", "comma", …).
//!
//! Whisper already punctuates natural speech, so it often wraps a spoken
//! command in its own punctuation ("Hello. New paragraph. Thanks."). The
//! patterns absorb that surrounding punctuation so the output is clean.

use std::sync::LazyLock;

use regex::Regex;

static PARAGRAPH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[,;]?\s*\bnew\s+paragraph\b[.,;:!?]*\s*").unwrap());
static LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[,;]?\s*\bnew\s*line\b[.,;:!?]*\s*").unwrap());

pub fn apply_line_breaks(text: &str) -> String {
    let t = PARAGRAPH.replace_all(text, "\n\n");
    LINE.replace_all(&t, "\n").into_owned()
}

struct PunctuationCommand {
    pattern: Regex,
    symbol: &'static str,
}

static PUNCTUATION: LazyLock<Vec<PunctuationCommand>> = LazyLock::new(|| {
    [
        (r"question\s+mark", "?"),
        (r"exclamation\s+(?:mark|point)", "!"),
        (r"full\s+stop|period", "."),
        (r"comma", ","),
        (r"semi-?\s*colon", ";"),
        (r"colon", ":"),
    ]
    .into_iter()
    .map(|(words, symbol)| PunctuationCommand {
        // Optional punctuation the recognizer put around the command word is
        // swallowed together with it.
        pattern: Regex::new(&format!(r"(?i)[,.;:]?\s*\b(?:{words})\b[.,;:!?]*")).unwrap(),
        symbol,
    })
    .collect()
});

pub fn apply_punctuation(text: &str) -> String {
    let mut t = text.to_owned();
    for cmd in PUNCTUATION.iter() {
        t = cmd.pattern.replace_all(&t, cmd.symbol).into_owned();
    }
    capitalize_after_terminators(&t)
}

fn capitalize_after_terminators(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut capitalize_next = false;
    for c in text.chars() {
        if capitalize_next && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            capitalize_next = false;
            continue;
        }
        if matches!(c, '.' | '!' | '?') {
            capitalize_next = true;
        } else if !c.is_whitespace() {
            capitalize_next = false;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tidy;

    #[test]
    fn paragraph_and_line_commands() {
        assert_eq!(tidy(&apply_line_breaks("Hello there. New paragraph. How are you?")), "Hello there.\n\nHow are you?");
        assert_eq!(tidy(&apply_line_breaks("First item, new line, second item")), "First item\nsecond item");
        assert_eq!(tidy(&apply_line_breaks("one newline two")), "one\ntwo");
    }

    #[test]
    fn line_commands_need_whole_words() {
        assert_eq!(apply_line_breaks("renew lines of credit"), "renew lines of credit");
    }

    #[test]
    fn punctuation_words_absorb_recognizer_punctuation() {
        assert_eq!(tidy(&apply_punctuation("Hello, comma, how are you question mark")), "Hello, how are you?");
        assert_eq!(tidy(&apply_punctuation("Done period next")), "Done. Next");
        assert_eq!(tidy(&apply_punctuation("wow exclamation point")), "wow!");
        assert_eq!(tidy(&apply_punctuation("note colon buy milk")), "note: buy milk");
        assert_eq!(tidy(&apply_punctuation("a semicolon b")), "a; b");
    }
}
