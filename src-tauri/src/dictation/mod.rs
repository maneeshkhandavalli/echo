//! Dictation control: shortcut events in, recordings out.
//!
//! A single controller thread owns the microphone session, which keeps the
//! state machine trivially race-free:
//!
//! ```text
//!   Idle ──press──▶ Recording ──release/toggle──▶ (job queued) ──▶ Processing ──▶ Done/Error ──▶ Idle
//!                       │                                                  ▲
//!                       └── Esc / too short / device error ────────────────┘
//! ```

mod pipeline;
mod status;

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

pub use pipeline::now_ms;
pub use status::{DictationStatus, Notice, Phase, StatusHub};

use crate::audio::CaptureSession;
use crate::engine::LoadState;
use crate::feedback::{self, Cue};
use crate::services::{SharedServices, events};
use crate::settings::RecordingMode;
use pipeline::{Job, JobAudio};

/// Push-to-talk presses shorter than this are treated as accidental.
const MIN_HOLD: Duration = Duration::from_millis(300);
/// Recordings are stopped automatically after this long.
const MAX_RECORDING: Duration = Duration::from_secs(10 * 60);
const POLL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy)]
pub enum Command {
    /// Global shortcut pressed.
    Press,
    /// Global shortcut released.
    Release,
    /// Start or stop from the tray or UI, independent of the mode.
    Toggle,
    /// Discard the current recording (Esc).
    Cancel,
    /// Re-run the last failed transcription.
    Retry,
}

/// Side effects the controller needs from the desktop shell.
pub trait Shell: Send + 'static {
    fn recording_changed(&self, recording: bool);
}

#[derive(Clone)]
pub struct Dictation {
    tx: mpsc::Sender<Command>,
}

impl Dictation {
    pub fn spawn(services: SharedServices, shell: impl Shell) -> Self {
        let (tx, rx) = mpsc::channel();
        let jobs = pipeline::spawn(services.clone());
        std::thread::Builder::new()
            .name("echo-dictation".into())
            .spawn(move || Controller { services, shell, jobs, session: None }.run(rx))
            .expect("failed to spawn dictation thread");
        Self { tx }
    }

    pub fn send(&self, command: Command) {
        let _ = self.tx.send(command);
    }
}

struct Active {
    capture: CaptureSession,
    started: Instant,
}

struct Controller<S: Shell> {
    services: SharedServices,
    shell: S,
    jobs: mpsc::Sender<Job>,
    session: Option<Active>,
}

impl<S: Shell> Controller<S> {
    fn run(mut self, rx: mpsc::Receiver<Command>) {
        loop {
            let timeout = if self.session.is_some() { POLL } else { Duration::from_secs(3600) };
            match rx.recv_timeout(timeout) {
                Ok(cmd) => self.handle(cmd),
                Err(RecvTimeoutError::Timeout) => self.watchdog(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.discard();
    }

    fn handle(&mut self, cmd: Command) {
        let mode = self.services.settings().mode;
        match (cmd, self.session.is_some()) {
            (Command::Press, false) => self.start(),
            (Command::Press, true) if mode == RecordingMode::Toggle => self.stop(false),
            (Command::Release, true) if mode == RecordingMode::PushToTalk => self.stop(true),
            (Command::Toggle, false) => self.start(),
            (Command::Toggle, true) => self.stop(false),
            (Command::Cancel, true) => {
                self.discard();
                self.services.status.finish(false, Phase::Done, Notice::Cancelled);
            }
            (Command::Retry, _) => self.retry(),
            _ => {}
        }
    }

    /// Stops recordings that hit the length limit or lost their device.
    fn watchdog(&mut self) {
        let Some(active) = &self.session else { return };
        if active.capture.is_finished() || active.started.elapsed() >= MAX_RECORDING {
            self.stop(false);
        }
    }

    fn start(&mut self) {
        let settings = self.services.settings();
        let engine = self.services.engine.status();
        let model_available = matches!(engine.state, LoadState::Ready | LoadState::Loading)
            || self.services.load_selected_model().is_some();
        if !model_available {
            self.services.status.finish(
                false,
                Phase::Error,
                Notice::Failed {
                    message: "No speech model is installed. Open Echo to download one.".into(),
                    retryable: false,
                },
            );
            if settings.sounds {
                feedback::play(Cue::Error);
            }
            return;
        }

        if settings.sounds {
            feedback::play(Cue::Start);
        }
        let services = self.services.clone();
        let level = move |peak: f32| services.emit(events::AUDIO_LEVEL, peak);
        match CaptureSession::start(settings.microphone.as_deref(), level) {
            Ok(capture) => {
                log::info!("recording from \"{}\" at {} Hz", capture.device, capture.sample_rate);
                self.session = Some(Active { capture, started: Instant::now() });
                self.shell.recording_changed(true);
                self.services.status.recording_started(now_ms());
            }
            Err(e) => {
                log::error!("could not start recording: {e}");
                if settings.sounds {
                    feedback::play(Cue::Error);
                }
                self.services.status.finish(
                    false,
                    Phase::Error,
                    Notice::Failed { message: e.to_string(), retryable: false },
                );
            }
        }
    }

    fn stop(&mut self, push_to_talk_release: bool) {
        let Some(active) = self.session.take() else { return };
        let held = active.started.elapsed();
        let recording = active.capture.stop();
        self.shell.recording_changed(false);
        let settings = self.services.settings();

        if push_to_talk_release && held < MIN_HOLD {
            self.services.status.recording_stopped(false);
            self.services.status.finish(false, Phase::Done, Notice::TooShort);
            return;
        }
        if settings.sounds {
            feedback::play(Cue::Stop);
        }
        self.services.status.recording_stopped(true);
        if self.jobs.send(Job { audio: JobAudio::Captured(recording), insert: true }).is_err() {
            self.services.status.finish(
                true,
                Phase::Error,
                Notice::Failed { message: "The processing thread stopped.".into(), retryable: false },
            );
        }
    }

    fn discard(&mut self) {
        if let Some(active) = self.session.take() {
            drop(active.capture.stop());
            self.services.status.recording_stopped(false);
            self.shell.recording_changed(false);
        }
    }

    fn retry(&mut self) {
        let audio = self
            .services
            .recovery
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retry_audio
            .take();
        if let Some(audio) = audio {
            self.services.load_selected_model();
            self.services.status.job_queued();
            let _ = self.jobs.send(Job { audio: JobAudio::Prepared(audio), insert: false });
        }
    }
}
