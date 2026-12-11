//! End-to-end tests of the recognition pipeline on real speech.
//!
//! These need a downloaded model and WAV files, so they are `#[ignore]`d.
//! Run them with:
//!
//! ```text
//! ECHO_TEST_MODEL=path/to/ggml-small.en-q5_1.bin \
//! ECHO_TEST_AUDIO=path/to/dir-with-wavs \
//! cargo test --release pipeline_tests -- --ignored --nocapture
//! ```
//!
//! Expected files: `tech.wav`, `paragraph.wav`, `short.wav` (16-bit PCM, any
//! sample rate, mono). See docs/DEVELOPMENT.md for generating them.

use std::path::PathBuf;
use std::time::Instant;

use crate::audio::{self, WHISPER_SAMPLE_RATE};
use crate::engine::{self, EngineKind, TranscribeRequest};
use crate::settings::TextSettings;
use crate::text::{self, TextOptions};

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

/// Minimal reader for 16-bit PCM mono WAV files.
fn read_wav(path: &std::path::Path) -> (Vec<f32>, u32) {
    let bytes = std::fs::read(path).expect("read wav");
    assert_eq!(&bytes[0..4], b"RIFF");
    let mut pos = 12;
    let mut rate = 0;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &bytes[pos + 8..(pos + 8 + len).min(bytes.len())];
        if id == b"fmt " {
            assert_eq!(u16::from_le_bytes([body[2], body[3]]), 1, "mono expected");
            rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            assert_eq!(u16::from_le_bytes([body[14], body[15]]), 16, "16-bit expected");
        } else if id == b"data" {
            let samples = body.chunks_exact(2).map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0).collect();
            return (samples, rate);
        }
        pos += 8 + len + (len % 2);
    }
    panic!("no data chunk");
}

fn vocab() -> Vec<String> {
    ["TypeScript", "GitHub", "Rust", "Tauri", "API"].iter().map(|s| s.to_string()).collect()
}

#[test]
#[ignore = "needs ECHO_TEST_MODEL and ECHO_TEST_AUDIO"]
fn transcribes_real_speech_end_to_end() {
    let (Some(model), Some(audio_dir)) = (env_path("ECHO_TEST_MODEL"), env_path("ECHO_TEST_AUDIO")) else {
        eprintln!("ECHO_TEST_MODEL / ECHO_TEST_AUDIO not set; skipping");
        return;
    };

    let t = Instant::now();
    let mut engine = engine::load(EngineKind::Whisper, &model).expect("model loads");
    eprintln!("load + warm-up: {:?} on {:?}", t.elapsed(), engine.backend());

    let vocabulary = vocab();
    let settings = TextSettings::default();
    let opts = TextOptions { settings: &settings, vocabulary: &vocabulary, replacements: &[] };

    let mut transcribe = |name: &str| -> String {
        let (samples, rate) = read_wav(&audio_dir.join(name));
        let t = Instant::now();
        let audio16 = audio::to_whisper_rate(&samples, rate).unwrap();
        let stats = audio::analyze(&audio16, WHISPER_SAMPLE_RATE);
        assert!(stats.has_speech, "{name}: speech not detected ({stats:?})");
        let speech = audio::trim_silence(&audio16, WHISPER_SAMPLE_RATE).to_vec();
        let secs = speech.len() as f32 / WHISPER_SAMPLE_RATE as f32;
        let prep = t.elapsed();
        let result = engine
            .transcribe(&TranscribeRequest {
                audio: speech,
                language: Some("en".into()),
                prompt: text::build_prompt(&vocabulary),
                high_accuracy: false,
            })
            .expect("transcription succeeds");
        let processed = text::process(&result.text, &opts);
        eprintln!(
            "{name}: {secs:.1}s audio ({rate} Hz) | prep {prep:?} | inference {:?}\n  raw:  {:?}\n  text: {:?}",
            result.elapsed, result.text, processed
        );
        processed
    };

    let tech = transcribe("tech.wav");
    for term in ["TypeScript", "GitHub", "Rust", "Tauri", "API"] {
        assert!(tech.contains(term), "missing {term} in {tech:?}");
    }

    let para = transcribe("paragraph.wav");
    assert!(para.contains("\n\n"), "paragraph command not applied: {para:?}");
    assert!(!para.to_lowercase().contains("new paragraph"), "{para:?}");

    let short = transcribe("short.wav");
    assert!(short.to_lowercase().starts_with("yes"), "{short:?}");

    // Pure silence must be rejected before it reaches the model.
    assert!(!audio::analyze(&vec![0.0; 32_000], WHISPER_SAMPLE_RATE).has_speech);
}
