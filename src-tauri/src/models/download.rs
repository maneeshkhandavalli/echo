use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{ModelError, ModelSpec};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(200);
/// Hugging Face's CDN occasionally resets connections mid-transfer
/// (observed during development), so transient failures are retried and
/// the transfer resumes where it stopped.
const MAX_ATTEMPTS: u32 = 5;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub id: String,
    pub downloaded: u64,
    pub total: u64,
}

/// Downloads `spec` into `dir`, verifying size and SHA-256 before the file is
/// moved into place. Nothing unverified is ever visible at the final path.
pub async fn download<F>(
    spec: &ModelSpec,
    dir: &Path,
    cancel: Arc<AtomicBool>,
    on_progress: F,
) -> Result<PathBuf, ModelError>
where
    F: Fn(DownloadProgress),
{
    tokio::fs::create_dir_all(dir).await?;
    let final_path = dir.join(spec.file_name);
    let part_path = dir.join(format!("{}.part", spec.file_name));
    let client = client()?;

    let mut attempt = 0;
    let result = loop {
        attempt += 1;
        match fetch(&client, spec, &part_path, &cancel, &on_progress).await {
            Err(ModelError::Network(msg)) if attempt < MAX_ATTEMPTS && !cancel.load(Ordering::SeqCst) => {
                log::warn!("download of {} interrupted (attempt {attempt}): {msg}; retrying", spec.id);
                tokio::time::sleep(Duration::from_millis(500 * u64::from(attempt))).await;
            }
            other => break other,
        }
    };

    match result {
        Ok(()) => {
            tokio::fs::rename(&part_path, &final_path).await?;
            Ok(final_path)
        }
        Err(e) => {
            // Keep the partial file only for transient failures, so a later
            // attempt can resume. Anything suspicious is discarded.
            if !matches!(e, ModelError::Network(_)) {
                let _ = tokio::fs::remove_file(&part_path).await;
            }
            Err(e)
        }
    }
}

fn client() -> Result<reqwest::Client, ModelError> {
    reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .user_agent(concat!("Echo/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(net)
}

fn net(e: reqwest::Error) -> ModelError {
    ModelError::Network(e.without_url().to_string())
}

/// Hashes an existing partial file so a resumed download is still verified
/// end to end.
async fn hash_existing(path: &Path, hasher: &mut Sha256) -> Result<u64, ModelError> {
    let mut file = match tokio::fs::File::open(path).await {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e.into()),
    };
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok(total)
}

async fn fetch<F>(
    client: &reqwest::Client,
    spec: &ModelSpec,
    part_path: &Path,
    cancel: &AtomicBool,
    on_progress: &F,
) -> Result<(), ModelError>
where
    F: Fn(DownloadProgress),
{
    let mut hasher = Sha256::new();
    let mut downloaded = hash_existing(part_path, &mut hasher).await?;
    if downloaded > spec.size_bytes {
        hasher = Sha256::new();
        downloaded = 0;
    }

    let mut request = client.get(spec.url());
    if downloaded > 0 && downloaded < spec.size_bytes {
        request = request.header(reqwest::header::RANGE, format!("bytes={downloaded}-"));
    }
    let response = if downloaded == spec.size_bytes {
        None
    } else {
        Some(request.send().await.map_err(net)?.error_for_status().map_err(net)?)
    };

    let mut file = tokio::fs::OpenOptions::new().create(true).append(true).open(part_path).await?;
    if let Some(response) = response {
        if downloaded > 0 && response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            // The server ignored the range request: start over.
            file.set_len(0).await?;
            hasher = Sha256::new();
            downloaded = 0;
        }
        if let Some(len) = response.content_length() {
            if downloaded + len != spec.size_bytes {
                file.set_len(0).await?;
                return Err(ModelError::Network(format!(
                    "unexpected file size ({} bytes, expected {})",
                    downloaded + len,
                    spec.size_bytes
                )));
            }
        }

        let mut last_report = Instant::now() - PROGRESS_INTERVAL;
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::SeqCst) {
                drop(file);
                let _ = tokio::fs::remove_file(part_path).await;
                return Err(ModelError::Cancelled);
            }
            let chunk = chunk.map_err(net)?;
            downloaded += chunk.len() as u64;
            if downloaded > spec.size_bytes {
                return Err(ModelError::ChecksumMismatch);
            }
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            if last_report.elapsed() >= PROGRESS_INTERVAL {
                last_report = Instant::now();
                on_progress(DownloadProgress { id: spec.id.into(), downloaded, total: spec.size_bytes });
            }
        }
    }
    file.flush().await?;
    file.sync_all().await?;
    drop(file);

    on_progress(DownloadProgress { id: spec.id.into(), downloaded, total: spec.size_bytes });
    if downloaded != spec.size_bytes {
        return Err(ModelError::Network("the download ended early".into()));
    }
    if !hex::encode(hasher.finalize()).eq_ignore_ascii_case(spec.sha256) {
        return Err(ModelError::ChecksumMismatch);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::catalog;

    /// Real network test: a partial download must resume with an HTTP range
    /// request and still be verified end to end.
    /// `cargo test --release download_resumes -- --ignored --nocapture`
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "downloads ~110 MB from huggingface.co"]
    async fn download_resumes_and_verifies() {
        let spec = catalog::find("whisper-base-en").unwrap();
        let full_dir = tempfile::tempdir().unwrap();
        let full = download(spec, full_dir.path(), Arc::new(AtomicBool::new(false)), |_| {}).await.expect("download");

        // Simulate a connection that dropped after 10 MB.
        let resume_dir = tempfile::tempdir().unwrap();
        let bytes = std::fs::read(&full).unwrap();
        let part = resume_dir.path().join(format!("{}.part", spec.file_name));
        std::fs::write(&part, &bytes[..10_000_000]).unwrap();

        let first = std::sync::Mutex::new(None);
        let path = download(spec, resume_dir.path(), Arc::new(AtomicBool::new(false)), |p| {
            first.lock().unwrap().get_or_insert(p.downloaded);
        })
        .await
        .expect("resume");
        let first = first.into_inner().unwrap().unwrap();
        eprintln!("resumed; first progress report at {first} bytes");
        assert!(first >= 10_000_000, "did not resume from the partial file");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(!part.exists());

        // A corrupted partial file must be caught by the hash check.
        let mut corrupt = bytes[..10_000_000].to_vec();
        corrupt[5_000_000] ^= 0xFF;
        let bad_dir = tempfile::tempdir().unwrap();
        std::fs::write(bad_dir.path().join(format!("{}.part", spec.file_name)), corrupt).unwrap();
        let err = download(spec, bad_dir.path(), Arc::new(AtomicBool::new(false)), |_| {}).await;
        assert!(matches!(err, Err(ModelError::ChecksumMismatch)), "{err:?}");
        assert!(!bad_dir.path().join(spec.file_name).exists());
    }
}
