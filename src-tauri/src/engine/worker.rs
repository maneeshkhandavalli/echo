//! A dedicated thread that owns the loaded model.
//!
//! Models are loaded once and reused for every dictation. Jobs are processed
//! strictly in order, so dictations are inserted in the order they were
//! spoken even if the user starts talking again while one is still running.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::{BackendInfo, EngineError, EngineKind, TranscribeRequest, Transcriber, Transcript};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoadState {
    Unloaded,
    Loading,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub state: LoadState,
    pub model_id: Option<String>,
    pub backend: Option<BackendInfo>,
    pub error: Option<String>,
}

impl EngineStatus {
    fn unloaded() -> Self {
        Self { state: LoadState::Unloaded, model_id: None, backend: None, error: None }
    }
}

type Reply = mpsc::Sender<Result<Transcript, EngineError>>;

enum Msg {
    Load { model_id: String, kind: EngineKind, path: PathBuf },
    Unload,
    Transcribe { request: TranscribeRequest, reply: Reply },
}

#[derive(Clone)]
pub struct EngineWorker {
    tx: mpsc::Sender<Msg>,
    status: Arc<Mutex<EngineStatus>>,
}

impl EngineWorker {
    pub fn spawn<F>(on_status: F) -> Self
    where
        F: Fn(&EngineStatus) + Send + 'static,
    {
        let (tx, rx) = mpsc::channel::<Msg>();
        let status = Arc::new(Mutex::new(EngineStatus::unloaded()));
        let thread_status = status.clone();
        std::thread::Builder::new()
            .name("echo-engine".into())
            .spawn(move || run(rx, thread_status, on_status))
            .expect("failed to spawn engine thread");
        Self { tx, status }
    }

    pub fn status(&self) -> EngineStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_else(|_| EngineStatus::unloaded())
    }

    /// Loads a model in the background, replacing the current one.
    pub fn load(&self, model_id: String, kind: EngineKind, path: PathBuf) {
        let _ = self.tx.send(Msg::Load { model_id, kind, path });
    }

    pub fn unload(&self) {
        let _ = self.tx.send(Msg::Unload);
    }

    /// Queues a job. The caller waits on the returned receiver from its own
    /// (non-UI) thread.
    pub fn transcribe(&self, request: TranscribeRequest) -> mpsc::Receiver<Result<Transcript, EngineError>> {
        let (reply, rx) = mpsc::channel();
        if let Err(mpsc::SendError(Msg::Transcribe { reply, .. })) =
            self.tx.send(Msg::Transcribe { request, reply })
        {
            let _ = reply.send(Err(EngineError::Stopped));
        }
        rx
    }
}

fn run<F: Fn(&EngineStatus)>(rx: mpsc::Receiver<Msg>, status: Arc<Mutex<EngineStatus>>, on_status: F) {
    let mut engine: Option<Box<dyn Transcriber>> = None;
    let publish = |s: EngineStatus| {
        if let Ok(mut guard) = status.lock() {
            *guard = s.clone();
        }
        on_status(&s);
    };

    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Load { model_id, kind, path } => {
                // Free the old model first so two never sit in memory at once.
                engine = None;
                publish(EngineStatus {
                    state: LoadState::Loading,
                    model_id: Some(model_id.clone()),
                    backend: None,
                    error: None,
                });
                let started = std::time::Instant::now();
                let loaded = catch_unwind(AssertUnwindSafe(|| super::load(kind, &path)))
                    .unwrap_or_else(|_| Err(EngineError::Load("the engine crashed while loading".into())));
                match loaded {
                    Ok(e) => {
                        log::info!("model {model_id} ready in {:?}", started.elapsed());
                        let backend = e.backend();
                        engine = Some(e);
                        publish(EngineStatus {
                            state: LoadState::Ready,
                            model_id: Some(model_id),
                            backend: Some(backend),
                            error: None,
                        });
                    }
                    Err(e) => {
                        log::error!("model {model_id} failed to load: {e}");
                        publish(EngineStatus {
                            state: LoadState::Failed,
                            model_id: Some(model_id),
                            backend: None,
                            error: Some(e.to_string()),
                        });
                    }
                }
            }
            Msg::Unload => {
                engine = None;
                publish(EngineStatus::unloaded());
            }
            Msg::Transcribe { request, reply } => {
                let result = match engine.as_mut() {
                    None => Err(EngineError::NoModel),
                    Some(e) => catch_unwind(AssertUnwindSafe(|| e.transcribe(&request)))
                        .unwrap_or_else(|_| Err(EngineError::Inference("the engine crashed".into()))),
                };
                let _ = reply.send(result);
            }
        }
    }
}
