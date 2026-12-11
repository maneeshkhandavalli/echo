//! Turns a finished recording into inserted text.
//!
//! Jobs run one at a time on a dedicated thread, so text is inserted in the
//! order it was spoken. Nothing here runs on the audio or UI threads.

use std::sync::mpsc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::audio::{self, Recording, WHISPER_SAMPLE_RATE};
use crate::engine::{EngineError, TranscribeRequest};
use crate::feedback::{self, Cue};
use crate::history::NewEntry;
use crate::insert::{self, InsertOutcome};
use crate::services::SharedServices;
use crate::text::{self, TextOptions};

use super::status::{Notice, Phase};

pub enum JobAudio {
    /// Freshly captured audio at the device sample rate.
    Captured(Recording),
    /// Previously prepared 16 kHz audio (retry of a failed job).
    Prepared(Vec<f32>),
}

pub struct Job {
    pub audio: JobAudio,
    /// Retries triggered from Echo's own UI copy the result instead of
    /// typing it into whatever happens to be focused.
    pub insert: bool,
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

pub fn spawn(services: SharedServices) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::Builder::new()
        .name("echo-pipeline".into())
        .spawn(move || {
            while let Ok(job) = rx.recv() {
                run(&services, job);
            }
        })
        .expect("failed to spawn pipeline thread");
    tx
}

fn fail(services: &SharedServices, message: String, retryable: bool) {
    if services.settings().sounds {
        feedback::play(Cue::Error);
    }
    services.status.finish(true, Phase::Error, Notice::Failed { message, retryable });
}

fn run(services: &SharedServices, job: Job) {
    let started = Instant::now();
    let settings = services.settings();

    // 1. Normalize audio to 16 kHz mono.
    let (audio16, interrupted) = match job.audio {
        JobAudio::Prepared(a) => (a, None),
        JobAudio::Captured(rec) => {
            if rec.dropped > 0 {
                log::warn!("{} samples dropped during capture", rec.dropped);
            }
            match audio::to_whisper_rate(&rec.samples, rec.sample_rate) {
                Ok(a) => (a, rec.interrupted),
                Err(e) => return fail(services, e.to_string(), false),
            }
        }
    };

    // 2. Reject silence before it reaches the model.
    let stats = audio::analyze(&audio16, WHISPER_SAMPLE_RATE);
    if !stats.has_speech {
        let notice = match interrupted {
            Some(reason) => Notice::Failed { message: format!("Recording stopped: {reason}"), retryable: false },
            None => Notice::NoSpeech,
        };
        let phase = if matches!(notice, Notice::NoSpeech) { Phase::Done } else { Phase::Error };
        services.status.finish(true, phase, notice);
        return;
    }
    let speech = audio::trim_silence(&audio16, WHISPER_SAMPLE_RATE).to_vec();
    let duration_ms = (speech.len() as i64 * 1000) / i64::from(WHISPER_SAMPLE_RATE);

    // 3. Transcribe. Audio is held until this succeeds so it can be retried.
    let request = TranscribeRequest {
        audio: speech,
        language: (settings.language != "auto").then(|| settings.language.clone()),
        prompt: text::build_prompt(&settings.vocabulary),
        high_accuracy: settings.high_accuracy,
    };
    let reply = services.engine.transcribe(request.clone());
    let transcript = match reply.recv().unwrap_or(Err(EngineError::Stopped)) {
        Ok(t) => t,
        Err(e) => {
            log::error!("transcription failed: {e}");
            // Every engine failure is retryable: e.g. after "no model", the
            // user can download one and retry without speaking again.
            services.recovery.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retry_audio =
                Some(request.audio);
            return fail(services, e.to_string(), true);
        }
    };
    log::info!(
        "transcribed {:.1}s of speech in {:?} (total pipeline {:?})",
        duration_ms as f64 / 1000.0,
        transcript.elapsed,
        started.elapsed()
    );

    // 4. Clean up text.
    let processed = text::process(
        &transcript.text,
        &TextOptions {
            settings: &settings.text,
            vocabulary: &settings.vocabulary,
            replacements: &settings.replacements,
        },
    );
    {
        let mut recovery = services.recovery.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        recovery.retry_audio = None;
        if !processed.is_empty() {
            recovery.last_text = Some(processed.clone());
        }
    }
    if processed.is_empty() {
        services.status.finish(true, Phase::Done, Notice::NoSpeech);
        return;
    }

    // 5. Deliver.
    let (outcome, reason) = if job.insert {
        let mut payload = processed.clone();
        if settings.text.trailing_space && !payload.ends_with('\n') {
            payload.push(' ');
        }
        insert::deliver(&payload, settings.insertion, settings.restore_clipboard)
    } else {
        match insert::copy_to_clipboard(&processed) {
            Ok(()) => (InsertOutcome::CopiedToClipboard, None),
            Err(e) => (InsertOutcome::Failed, Some(e)),
        }
    };

    // 6. Remember it.
    if settings.history_enabled {
        if let Some(history) = &services.history {
            let entry = NewEntry {
                created_at: now_ms(),
                text: &processed,
                raw_text: &transcript.text,
                duration_ms,
                model_id: settings.model_id.as_deref().unwrap_or("unknown"),
                language: transcript.language.as_deref(),
                inserted: outcome == InsertOutcome::Inserted,
            };
            match history.insert(&entry) {
                Ok(_) => services.notify_history_changed(),
                Err(e) => log::error!("failed to save history entry: {e}"),
            }
        }
    }

    let notice = match outcome {
        InsertOutcome::Inserted => Notice::Inserted { chars: processed.chars().count() },
        InsertOutcome::CopiedToClipboard => Notice::Copied {
            reason: reason.map_or_else(|| "Copied to clipboard".to_owned(), |e| e.to_string()),
        },
        InsertOutcome::Failed => Notice::Failed {
            message: reason.map_or_else(|| "Insertion failed".to_owned(), |e| e.to_string()),
            retryable: false,
        },
    };
    if outcome == InsertOutcome::Failed && settings.sounds {
        feedback::play(Cue::Error);
    }
    services.status.finish(true, outcome.into(), notice);
}
