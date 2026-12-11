//! Custom vocabulary and replacement rules.
//!
//! Vocabulary works in two layers:
//! 1. Before recognition, terms are passed to the model as a prompt, which
//!    biases it towards those spellings (Whisper's `initial_prompt`).
//! 2. After recognition, any case-insensitive match is rewritten with the
//!    canonical casing, including split forms such as "type script" →
//!    "TypeScript" or "A.P.I." → "API".

use regex::Regex;

use crate::settings::Replacement;

/// Whisper's prompt is limited to half its text context (~224 tokens).
const MAX_PROMPT_CHARS: usize = 600;

pub fn build_prompt(vocabulary: &[String]) -> Option<String> {
    if vocabulary.is_empty() {
        return None;
    }
    let mut prompt = String::from("Glossary: ");
    for (i, term) in vocabulary.iter().enumerate() {
        let sep = if i == 0 { "" } else { ", " };
        if prompt.len() + sep.len() + term.len() + 1 > MAX_PROMPT_CHARS {
            break;
        }
        prompt.push_str(sep);
        prompt.push_str(term);
    }
    prompt.push('.');
    Some(prompt)
}

/// Splits "TypeScript" into ["Type", "Script"], "GitHub" into ["Git", "Hub"].
fn camel_parts(term: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut prev_lower = false;
    for c in term.chars() {
        if c.is_uppercase() && prev_lower {
            parts.push(String::new());
        }
        match parts.last_mut() {
            Some(p) => p.push(c),
            None => parts.push(c.to_string()),
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
    }
    parts
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Wraps `body` in word boundaries where the term starts/ends with a word
/// character (terms like "C++" or ".NET" cannot use `\b` on that side).
fn bounded(term: &str, body: &str) -> String {
    let start = if term.chars().next().is_some_and(is_word_char) { r"\b" } else { "" };
    let end = if term.chars().last().is_some_and(is_word_char) { r"\b" } else { "" };
    format!("(?i){start}(?:{body}){end}")
}

fn is_acronym(term: &str) -> bool {
    term.len() >= 2 && term.chars().all(|c| c.is_ascii_uppercase())
}

fn term_pattern(term: &str) -> Option<Regex> {
    let mut alternatives = vec![regex::escape(term)];
    if !is_acronym(term) && !term.contains(char::is_whitespace) {
        let parts = camel_parts(term);
        if parts.len() > 1 {
            let escaped: Vec<String> = parts.iter().map(|p| regex::escape(p)).collect();
            alternatives.push(escaped.join(r"[\s-]?"));
        }
    }
    Regex::new(&bounded(term, &alternatives.join("|"))).ok()
}

/// Matches a spelled-out acronym: "A.P.I.", "A P I", "a.p.i". Captures the
/// final dot and the start of the following word so the dot is dropped
/// mid-sentence ("the A.P.I. is" → "the API is") but kept when it ends a
/// sentence ("call the A.P.I." → "call the API.").
fn spelled_acronym_pattern(term: &str) -> Option<Regex> {
    let letters: Vec<String> = term.chars().map(|c| c.to_string()).collect();
    let body = letters.join(r"\.?\s?");
    Regex::new(&format!(r"(?i)\b{body}\b(\.)?(\s+[a-z])?")).ok()
}

pub fn apply_vocabulary(text: &str, vocabulary: &[String]) -> String {
    let mut out = text.to_owned();
    for term in vocabulary {
        if is_acronym(term) {
            if let Some(re) = spelled_acronym_pattern(term) {
                out = re
                    .replace_all(&out, |caps: &regex::Captures<'_>| {
                        let next = caps.get(2).map_or("", |m| m.as_str());
                        let dot = if caps.get(1).is_some() && next.is_empty() { "." } else { "" };
                        format!("{term}{dot}{next}")
                    })
                    .into_owned();
            }
        } else if let Some(re) = term_pattern(term) {
            out = re.replace_all(&out, regex::NoExpand(term)).into_owned();
        }
    }
    out
}

pub fn apply_replacements(text: &str, replacements: &[Replacement]) -> String {
    let mut out = text.to_owned();
    for r in replacements {
        let pattern = bounded(&r.from, &regex::escape(&r.from));
        if let Ok(re) = Regex::new(&pattern) {
            out = re.replace_all(&out, regex::NoExpand(&r.to)).into_owned();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab(terms: &[&str]) -> Vec<String> {
        terms.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn fixes_casing_of_developer_terms() {
        let v = vocab(&["Rust", "TypeScript", "React", "Tauri", "GitHub", "API"]);
        assert_eq!(
            apply_vocabulary("i wrote it in typescript and rust, pushed to github via the api", &v),
            "i wrote it in TypeScript and Rust, pushed to GitHub via the API"
        );
    }

    #[test]
    fn joins_split_terms() {
        let v = vocab(&["TypeScript", "GitHub", "API"]);
        assert_eq!(apply_vocabulary("Type Script on Git Hub", &v), "TypeScript on GitHub");
        assert_eq!(apply_vocabulary("the A.P.I. is down", &v), "the API is down");
        assert_eq!(apply_vocabulary("git-hub", &v), "GitHub");
        assert_eq!(apply_vocabulary("Then call the A.P.I.", &v), "Then call the API.");
        assert_eq!(apply_vocabulary("an apiary and an api", &v), "an apiary and an API");
    }

    #[test]
    fn respects_word_boundaries() {
        let v = vocab(&["React", "API"]);
        assert_eq!(apply_vocabulary("reactive rapid", &v), "reactive rapid");
        let v = vocab(&["C++", ".NET"]);
        assert_eq!(apply_vocabulary("i like c++ and .net", &v), "i like C++ and .NET");
    }

    #[test]
    fn replacement_text_is_literal() {
        let r = vec![Replacement { from: "tory".into(), to: "Tauri $1".into() }];
        assert_eq!(apply_replacements("built with tory today", &r), "built with Tauri $1 today");
        assert_eq!(apply_replacements("history", &r), "history");
    }

    #[test]
    fn prompt_is_bounded() {
        assert_eq!(build_prompt(&[]), None);
        assert_eq!(build_prompt(&vocab(&["Rust", "Tauri"])).unwrap(), "Glossary: Rust, Tauri.");
        let many: Vec<String> = (0..500).map(|i| format!("Term{i}")).collect();
        assert!(build_prompt(&many).unwrap().len() <= MAX_PROMPT_CHARS);
    }
}
