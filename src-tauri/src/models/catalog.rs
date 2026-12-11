//! The models Echo knows how to download.
//!
//! URLs are pinned to an immutable Hugging Face commit and every file is
//! verified against its published SHA-256 (the Git LFS object id) before it
//! is used. Hashes were taken from the repository's LFS metadata.

use serde::Serialize;

use crate::engine::EngineKind;

const WHISPER_REPO: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve";
const WHISPER_REVISION: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Speed {
    Fastest,
    Balanced,
    Slow,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub engine: EngineKind,
    pub file_name: &'static str,
    pub size_bytes: u64,
    #[serde(skip)]
    pub sha256: &'static str,
    /// Approximate memory needed while loaded.
    pub ram_mb: u32,
    pub multilingual: bool,
    pub speed: Speed,
    /// Relative accuracy, 1–5, for display.
    pub accuracy: u8,
    pub recommended: bool,
}

impl ModelSpec {
    pub fn url(&self) -> String {
        format!("{WHISPER_REPO}/{WHISPER_REVISION}/{}", self.file_name)
    }
}

pub const CATALOG: &[ModelSpec] = &[
    ModelSpec {
        id: "whisper-base-en",
        name: "Base",
        description: "Fast on any CPU and accurate for clear English dictation.",
        engine: EngineKind::Whisper,
        file_name: "ggml-base.en-q5_1.bin",
        size_bytes: 59_721_011,
        sha256: "4baf70dd0d7c4247ba2b81fafd9c01005ac77c2f9ef064e00dcf195d0e2fdd2f",
        ram_mb: 200,
        multilingual: false,
        speed: Speed::Fastest,
        accuracy: 3,
        recommended: true,
    },
    ModelSpec {
        id: "whisper-small-en",
        name: "Small",
        description: "More robust with accents and noise. About 3x slower without a GPU.",
        engine: EngineKind::Whisper,
        file_name: "ggml-small.en-q5_1.bin",
        size_bytes: 190_098_681,
        sha256: "bfdff4894dcb76bbf647d56263ea2a96645423f1669176f4844a1bf8e478ad30",
        ram_mb: 450,
        multilingual: false,
        speed: Speed::Balanced,
        accuracy: 4,
        recommended: false,
    },
    ModelSpec {
        id: "whisper-small",
        name: "Small Multilingual",
        description: "Dictation in 99 languages.",
        engine: EngineKind::Whisper,
        file_name: "ggml-small-q5_1.bin",
        size_bytes: 190_085_487,
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        ram_mb: 450,
        multilingual: true,
        speed: Speed::Balanced,
        accuracy: 3,
        recommended: false,
    },
    ModelSpec {
        id: "whisper-large-v3-turbo",
        name: "Large v3 Turbo",
        description: "Highest accuracy, 99 languages. Slower without a GPU.",
        engine: EngineKind::Whisper,
        file_name: "ggml-large-v3-turbo-q5_0.bin",
        size_bytes: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        ram_mb: 1_100,
        multilingual: true,
        speed: Speed::Slow,
        accuracy: 5,
        recommended: false,
    },
];

pub fn find(id: &str) -> Option<&'static ModelSpec> {
    CATALOG.iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_well_formed() {
        let mut ids = std::collections::HashSet::new();
        for m in CATALOG {
            assert!(ids.insert(m.id), "duplicate id {}", m.id);
            assert_eq!(m.sha256.len(), 64, "{}", m.id);
            assert!(m.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(m.url().starts_with("https://"));
            assert!(m.file_name.ends_with(".bin"));
        }
        assert_eq!(CATALOG.iter().filter(|m| m.recommended).count(), 1);
    }
}
