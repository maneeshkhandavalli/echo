//! The user-visible dictation state, derived from recorder + pipeline state.
//!
//! "Recording" always wins (the mic is live, which the user must be able to
//! see at a glance), then "processing" while any job is queued, then the
//! result of the last job is shown briefly before returning to "idle".

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;

use crate::insert::InsertOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Idle,
    Recording,
    Processing,
    Done,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Notice {
    /// Text was typed into the focused application.
    Inserted { chars: usize },
    /// Insertion was impossible; text is on the clipboard.
    Copied { reason: String },
    /// Recording contained no speech.
    NoSpeech,
    /// Shortcut was released too quickly to be intentional.
    TooShort,
    Cancelled,
    /// Something failed; `retryable` when the audio was kept for a retry.
    Failed { message: String, retryable: bool },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictationStatus {
    pub phase: Phase,
    pub notice: Option<Notice>,
    /// Epoch ms when the current recording started.
    pub recording_since: Option<i64>,
    pub queued: usize,
}

#[derive(Default)]
struct Inner {
    recording_since: Option<i64>,
    queued: usize,
    last: Option<(Phase, Notice)>,
    generation: u64,
}

/// Thread-safe status tracker that notifies a listener on every change.
#[derive(Clone)]
pub struct StatusHub {
    inner: Arc<Mutex<Inner>>,
    listener: Arc<dyn Fn(&DictationStatus) + Send + Sync>,
}

impl StatusHub {
    pub fn new(listener: impl Fn(&DictationStatus) + Send + Sync + 'static) -> Self {
        Self { inner: Arc::new(Mutex::new(Inner::default())), listener: Arc::new(listener) }
    }

    fn compute(inner: &Inner) -> DictationStatus {
        let (phase, notice) = if inner.recording_since.is_some() {
            (Phase::Recording, None)
        } else if inner.queued > 0 {
            (Phase::Processing, None)
        } else if let Some((phase, notice)) = &inner.last {
            (*phase, Some(notice.clone()))
        } else {
            (Phase::Idle, None)
        };
        DictationStatus { phase, notice, recording_since: inner.recording_since, queued: inner.queued }
    }

    pub fn current(&self) -> DictationStatus {
        Self::compute(&self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    fn update(&self, f: impl FnOnce(&mut Inner)) {
        let status = {
            let mut inner = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            f(&mut inner);
            inner.generation += 1;
            Self::compute(&inner)
        };
        (self.listener)(&status);
    }

    pub fn recording_started(&self, at_ms: i64) {
        self.update(|i| {
            i.recording_since = Some(at_ms);
            i.last = None;
        });
    }

    pub fn recording_stopped(&self, queued_job: bool) {
        self.update(|i| {
            i.recording_since = None;
            if queued_job {
                i.queued += 1;
            }
        });
    }

    pub fn job_queued(&self) {
        self.update(|i| i.queued += 1);
    }

    /// Records a terminal result and schedules the return to idle.
    pub fn finish(&self, finished_job: bool, phase: Phase, notice: Notice) {
        let linger = match phase {
            Phase::Error => Duration::from_millis(4500),
            _ if matches!(notice, Notice::Copied { .. }) => Duration::from_millis(4500),
            _ => Duration::from_millis(1400),
        };
        let mut generation = 0;
        self.update(|i| {
            if finished_job {
                i.queued = i.queued.saturating_sub(1);
            }
            i.last = Some((phase, notice));
            generation = i.generation + 1;
        });
        let hub = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(linger);
            let mut inner = hub.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            // Only clear if nothing else happened in the meantime.
            if inner.generation == generation {
                inner.last = None;
                inner.generation += 1;
                let status = Self::compute(&inner);
                drop(inner);
                (hub.listener)(&status);
            }
        });
    }
}

impl From<InsertOutcome> for Phase {
    fn from(o: InsertOutcome) -> Self {
        match o {
            InsertOutcome::Inserted | InsertOutcome::CopiedToClipboard => Phase::Done,
            InsertOutcome::Failed => Phase::Error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    fn hub() -> (StatusHub, Arc<StdMutex<Vec<Phase>>>) {
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let s = seen.clone();
        (StatusHub::new(move |st| s.lock().unwrap().push(st.phase)), seen)
    }

    #[test]
    fn recording_takes_precedence_over_processing() {
        let (h, _) = hub();
        h.recording_started(1);
        h.recording_stopped(true);
        assert_eq!(h.current().phase, Phase::Processing);
        h.recording_started(2);
        assert_eq!(h.current().phase, Phase::Recording);
        h.finish(true, Phase::Done, Notice::Inserted { chars: 3 });
        assert_eq!(h.current().phase, Phase::Recording);
        h.recording_stopped(false);
        assert_eq!(h.current().phase, Phase::Done);
    }

    #[test]
    fn terminal_state_returns_to_idle() {
        let (h, seen) = hub();
        h.finish(false, Phase::Done, Notice::TooShort);
        assert_eq!(h.current().phase, Phase::Done);
        std::thread::sleep(Duration::from_millis(1600));
        assert_eq!(h.current().phase, Phase::Idle);
        assert_eq!(seen.lock().unwrap().last(), Some(&Phase::Idle));
    }
}
