//! Speech recognition engines.
//!
//! The rest of the app talks to recognition only through [`Transcriber`] and
//! [`EngineWorker`], so adding another engine (e.g. Parakeet via
//! sherpa-onnx) means adding one module, not changing the pipeline.

mod whisper;
mod worker;

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

pub use worker::{EngineStatus, EngineWorker, LoadState};

#[derive(Debug, Clone, thiserror::Error)]
pub enum EngineError {
    #[error("No speech model is loaded. Download or select a model in Settings.")]
    NoModel,
    #[error("The speech model could not be loaded: {0}")]
    Load(String),
    #[error("Transcription failed: {0}")]
    Inference(String),
    #[error("The speech engine stopped unexpectedly.")]
    Stopped,
}

/// One transcription job. Audio is 16 kHz mono f32.
#[derive(Debug, Clone)]
pub struct TranscribeRequest {
    pub audio: Vec<f32>,
    /// ISO-639-1 code; `None` = auto-detect.
    pub language: Option<String>,
    /// Context the decoder is conditioned on (custom vocabulary).
    pub prompt: Option<String>,
    pub high_accuracy: bool,
}

#[derive(Debug, Clone)]
pub struct Transcript {
    pub text: String,
    pub language: Option<String>,
    pub elapsed: Duration,
}

/// Where inference runs, for display in the UI.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackendInfo {
    /// "CPU" or a GPU API name.
    pub device: String,
    /// e.g. "AVX2 · 8 threads".
    pub detail: String,
}

pub trait Transcriber: Send {
    fn transcribe(&mut self, request: &TranscribeRequest) -> Result<Transcript, EngineError>;
    fn backend(&self) -> BackendInfo;
}

/// Engine families a model can belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EngineKind {
    Whisper,
}

pub fn load(kind: EngineKind, path: &Path) -> Result<Box<dyn Transcriber>, EngineError> {
    match kind {
        EngineKind::Whisper => Ok(Box::new(whisper::WhisperEngine::load(path)?)),
    }
}
