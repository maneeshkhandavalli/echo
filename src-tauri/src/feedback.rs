//! Short, soft audio cues for recording state changes.
//!
//! Cues are synthesized once into in-memory WAV files and played
//! asynchronously, so they never delay recording.

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy)]
pub enum Cue {
    Start,
    Stop,
    Error,
}

const RATE: u32 = 44_100;

/// (frequency Hz, duration ms) pairs played back to back.
fn notes(cue: Cue) -> &'static [(f32, u32)] {
    match cue {
        Cue::Start => &[(784.0, 55), (1046.5, 85)],
        Cue::Stop => &[(1046.5, 55), (784.0, 85)],
        Cue::Error => &[(392.0, 90), (0.0, 40), (392.0, 120)],
    }
}

fn synthesize(cue: Cue) -> Vec<u8> {
    let mut pcm: Vec<i16> = Vec::new();
    for &(freq, ms) in notes(cue) {
        let n = (RATE * ms / 1000) as usize;
        let attack = (RATE as usize * 6 / 1000).max(1);
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            // Short attack, exponential release: a soft "blip", not a beep.
            let env = (i as f32 / attack as f32).min(1.0) * (-(i as f32) / n as f32 * 4.0).exp();
            let s = if freq > 0.0 {
                (2.0 * std::f32::consts::PI * freq * t).sin() * 0.6
                    + (4.0 * std::f32::consts::PI * freq * t).sin() * 0.08
            } else {
                0.0
            };
            pcm.push((s * env * 0.22 * f32::from(i16::MAX)) as i16);
        }
    }
    wav(&pcm)
}

fn wav(pcm: &[i16]) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn cached(cue: Cue) -> &'static [u8] {
    static START: OnceLock<Vec<u8>> = OnceLock::new();
    static STOP: OnceLock<Vec<u8>> = OnceLock::new();
    static ERROR: OnceLock<Vec<u8>> = OnceLock::new();
    let cell = match cue {
        Cue::Start => &START,
        Cue::Stop => &STOP,
        Cue::Error => &ERROR,
    };
    cell.get_or_init(|| synthesize(cue))
}

/// Pre-renders all cues so the first one plays without delay.
pub fn prepare() {
    for cue in [Cue::Start, Cue::Stop, Cue::Error] {
        cached(cue);
    }
}

#[cfg(windows)]
pub fn play(cue: Cue) {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    use windows::core::PCWSTR;
    let bytes = cached(cue);
    // SAFETY: the buffer is 'static, so it outlives the asynchronous playback.
    unsafe {
        let _ = PlaySoundW(PCWSTR(bytes.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

#[cfg(not(windows))]
pub fn play(_cue: Cue) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_consistent() {
        let bytes = synthesize(Cue::Start);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        let riff_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(riff_len + 8, bytes.len());
    }
}
