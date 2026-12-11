//! Microphone capture, resampling and lightweight signal analysis.

mod analysis;
mod capture;
mod devices;
mod resample;

pub use analysis::{analyze, trim_silence};
pub use capture::{CaptureSession, Recording};
pub use devices::{InputDevice, list_input_devices};
pub use resample::{WHISPER_SAMPLE_RATE, to_whisper_rate};

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("No microphone was found. Connect one and try again.")]
    NoDevice,
    #[error("The selected microphone \"{0}\" is not connected.")]
    DeviceMissing(String),
    #[error("Microphone error: {0}")]
    Device(String),
    #[error("Microphone access is blocked. Allow desktop apps to use the microphone in Windows Settings → Privacy & security → Microphone.")]
    PermissionDenied,
    #[error("Resampling failed: {0}")]
    Resample(String),
}

impl From<cpal::Error> for AudioError {
    fn from(e: cpal::Error) -> Self {
        match e.kind() {
            cpal::ErrorKind::PermissionDenied => AudioError::PermissionDenied,
            _ => AudioError::Device(e.to_string()),
        }
    }
}
