use serde::{Serialize, Serializer};

/// Application-level error surfaced to the frontend as a plain message.
///
/// Messages must never contain transcription text or audio-derived data:
/// they can end up in logs.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Audio(#[from] crate::audio::AudioError),
    #[error("{0}")]
    Engine(#[from] crate::engine::EngineError),
    #[error("{0}")]
    Model(#[from] crate::models::ModelError),
    #[error("{0}")]
    Insert(#[from] crate::insert::InsertError),
    #[error("history: {0}")]
    History(#[from] rusqlite::Error),
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("settings: {0}")]
    Settings(String),
    #[error("{0}")]
    Shortcut(String),
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
