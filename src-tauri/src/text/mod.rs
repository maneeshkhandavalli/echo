//! Deterministic post-processing of recognizer output.
//!
//! Every transformation here is rule-based, individually switchable in
//! Settings, and covered by tests. Nothing rewrites what the user said;
//! the raw recognizer output is kept alongside the processed text.

mod commands;
mod vocabulary;

use std::sync::LazyLock;

use regex::Regex;

use crate::settings::{Replacement, TextSettings};

pub use vocabulary::build_prompt;

pub struct TextOptions<'a> {
    pub settings: &'a TextSettings,
    pub vocabulary: &'a [String],
    pub replacements: &'a [Replacement],
}

/// Turns raw recognizer output into the text that gets inserted.
pub fn process(raw: &str, opts: &TextOptions<'_>) -> String {
    let mut text = strip_non_speech(raw);
    if opts.settings.remove_fillers {
        text = remove_fillers(&text);
    }
    if opts.settings.spoken_line_breaks {
        text = commands::apply_line_breaks(&text);
    }
    if opts.settings.spoken_punctuation {
        text = commands::apply_punctuation(&text);
    }
    text = vocabulary::apply_vocabulary(&text, opts.vocabulary);
    text = vocabulary::apply_replacements(&text, opts.replacements);
    text = tidy(&text);
    if opts.settings.capitalize_first {
        text = capitalize_lines(&text);
    }
    text
}

static BRACKETED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[[^\]]*\]|♪+").unwrap());
static PAREN_NON_SPEECH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)[(*]\s*(?:[a-z]+\s+)?(?:music|laughs?|laughter|applause|silence|inaudible|noise|coughs?|coughing|sighs?|breathing|clears throat|background noise|blank_audio|no speech|static|beeps?|clicking|typing)\s*[)*]",
    )
    .unwrap()
});

/// Removes annotations such as `[BLANK_AUDIO]`, `(music)` or `*laughs*`
/// that Whisper emits for non-speech audio.
pub fn strip_non_speech(text: &str) -> String {
    let t = BRACKETED.replace_all(text, " ");
    PAREN_NON_SPEECH.replace_all(&t, " ").into_owned()
}

static FILLERS: LazyLock<Regex> = LazyLock::new(|| {
    // A filler word with an optional comma after it, and optionally a comma
    // before it when it sits mid-sentence: "So, um, we" → "So, we".
    Regex::new(r"(?i)(,?)\s*\b(?:u+m+|u+h+m*|e+r+m+|e+r+|a+h+|h+m+|m+h*m+)\b[,.]?").unwrap()
});

pub fn remove_fillers(text: &str) -> String {
    FILLERS
        .replace_all(text, |caps: &regex::Captures<'_>| {
            if caps.get(1).is_some_and(|m| !m.is_empty()) { "," } else { "" }
        })
        .into_owned()
}

static SPACE_BEFORE_PUNCT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+([,.;:!?])").unwrap());
static MULTI_SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]{2,}").unwrap());
static DUP_COMMA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",\s*,").unwrap());
static LEADING_PUNCT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\s,;:]+").unwrap());
static COMMA_BEFORE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",([.!?])").unwrap());

/// Normalizes spacing around punctuation and line breaks.
pub fn tidy(text: &str) -> String {
    let t = DUP_COMMA.replace_all(text, ",");
    let t = COMMA_BEFORE_END.replace_all(&t, "$1");
    let t = SPACE_BEFORE_PUNCT.replace_all(&t, "$1");
    let t = MULTI_SPACE.replace_all(&t, " ");
    let lines: Vec<String> = t
        .split('\n')
        .map(|line| LEADING_PUNCT.replace(line.trim(), "").into_owned())
        .collect();
    lines.join("\n").trim_matches(|c: char| c == ' ' || c == '\t').trim_start_matches('\n').trim_end().to_owned()
}

/// Uppercases the first letter of the text and of every line.
pub fn capitalize_lines(text: &str) -> String {
    text.split('\n').map(capitalize_first).collect::<Vec<_>>().join("\n")
}

fn capitalize_first(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut done = false;
    for c in s.chars() {
        if !done && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            done = true;
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(raw: &str, settings: TextSettings) -> String {
        process(raw, &TextOptions { settings: &settings, vocabulary: &[], replacements: &[] })
    }

    #[test]
    fn strips_non_speech_annotations() {
        assert_eq!(run("[BLANK_AUDIO]", TextSettings::default()), "");
        assert_eq!(run(" (upbeat music) Hello there. [Music]", TextSettings::default()), "Hello there.");
        assert_eq!(run("*laughs* okay", TextSettings::default()), "Okay");
        // Real parenthetical speech is kept.
        assert_eq!(run("Call foo (the helper) first.", TextSettings::default()), "Call foo (the helper) first.");
    }

    #[test]
    fn removes_fillers_cleanly() {
        let s = TextSettings::default();
        assert_eq!(run("So, um, I think we should, uh, ship it.", s.clone()), "So, I think we should, ship it.");
        assert_eq!(run("Um, hello.", s.clone()), "Hello.");
        assert_eq!(run("Hmm. Okay then.", s.clone()), "Okay then.");
        // Words that merely contain filler letters survive.
        assert_eq!(run("Umbrella under the summer sun.", s), "Umbrella under the summer sun.");
    }

    #[test]
    fn filler_removal_can_be_disabled() {
        let s = TextSettings { remove_fillers: false, ..TextSettings::default() };
        assert_eq!(run("Um, hello.", s), "Um, hello.");
    }

    #[test]
    fn preserves_unicode_and_punctuation() {
        let s = TextSettings::default();
        assert_eq!(run("Café — naïve résumé, 東京!", s.clone()), "Café — naïve résumé, 東京!");
        assert_eq!(run("¿qué tal?", s), "¿Qué tal?");
    }

    #[test]
    fn tidy_fixes_spacing() {
        assert_eq!(tidy("hello ,  world ."), "hello, world.");
        assert_eq!(tidy("a,, b"), "a, b");
        assert_eq!(tidy(" one\n  two "), "one\ntwo");
    }

    #[test]
    fn capitalization_is_optional() {
        let s = TextSettings { capitalize_first: false, ..TextSettings::default() };
        assert_eq!(run("hello world", s), "hello world");
        assert_eq!(run("hello world", TextSettings::default()), "Hello world");
    }
}
