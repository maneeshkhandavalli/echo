//! Installed-model bookkeeping: listing, downloading, verifying, deleting.

pub mod catalog;
mod download;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use serde::Serialize;

pub use catalog::{CATALOG, ModelSpec};
pub use download::download;

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("Unknown model \"{0}\".")]
    Unknown(String),
    #[error("Download failed: {0}")]
    Network(String),
    #[error("The downloaded file failed verification and was deleted. Please try again.")]
    ChecksumMismatch,
    #[error("Download cancelled.")]
    Cancelled,
    #[error("This model is already downloading.")]
    AlreadyDownloading,
    #[error("Model storage error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    #[serde(flatten)]
    pub spec: ModelSpec,
    pub installed: bool,
    pub downloading: bool,
}

/// Owns the models directory and tracks in-flight downloads.
pub struct ModelStore {
    dir: PathBuf,
    downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl ModelStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, downloads: Mutex::new(HashMap::new()) }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path_for(&self, spec: &ModelSpec) -> PathBuf {
        self.dir.join(spec.file_name)
    }

    pub fn is_installed(&self, spec: &ModelSpec) -> bool {
        // A present file of the exact expected size was verified when it was
        // downloaded (it is only renamed into place after the hash matches).
        std::fs::metadata(self.path_for(spec)).is_ok_and(|m| m.len() == spec.size_bytes)
    }

    pub fn list(&self) -> Vec<ModelInfo> {
        let downloading = self.downloads.lock().map(|d| d.clone()).unwrap_or_default();
        CATALOG
            .iter()
            .map(|spec| ModelInfo {
                spec: spec.clone(),
                installed: self.is_installed(spec),
                downloading: downloading.contains_key(spec.id),
            })
            .collect()
    }

    /// Registers a download and returns its cancellation flag.
    pub fn begin_download(&self, id: &str) -> Result<Arc<AtomicBool>, ModelError> {
        let mut map = self.downloads.lock().map_err(|_| ModelError::Network("state poisoned".into()))?;
        if map.contains_key(id) {
            return Err(ModelError::AlreadyDownloading);
        }
        let flag = Arc::new(AtomicBool::new(false));
        map.insert(id.to_owned(), flag.clone());
        Ok(flag)
    }

    pub fn end_download(&self, id: &str) {
        if let Ok(mut map) = self.downloads.lock() {
            map.remove(id);
        }
    }

    pub fn cancel_download(&self, id: &str) {
        if let Ok(map) = self.downloads.lock() {
            if let Some(flag) = map.get(id) {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
    }

    pub fn delete(&self, spec: &ModelSpec) -> Result<(), ModelError> {
        match std::fs::remove_file(self.path_for(spec)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
