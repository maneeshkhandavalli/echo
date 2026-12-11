//! Cheap energy-based speech detection.
//!
//! Whisper tends to "hallucinate" text ("Thank you.") on silent input, so
//! recordings without meaningful speech energy are rejected before
//! inference. Leading/trailing silence is trimmed to shorten inference.

const FRAME_MS: usize = 20;
/// Absolute floor below which a frame is never speech (~ -50 dBFS).
const MIN_SPEECH_RMS: f32 = 0.003;
/// A frame counts as voiced if it is this much louder than the noise floor.
const SPEECH_OVER_NOISE: f32 = 3.0;
/// Total voiced time required to treat a recording as containing speech.
const MIN_VOICED_MS: usize = 120;
const TRIM_PADDING_MS: usize = 250;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeechStats {
    pub voiced_ms: usize,
    pub peak: f32,
    pub has_speech: bool,
}

fn frame_rms(samples: &[f32], rate: u32) -> Vec<f32> {
    let frame = (rate as usize * FRAME_MS / 1000).max(1);
    samples
        .chunks(frame)
        .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
        .collect()
}

fn speech_threshold(rms: &[f32]) -> f32 {
    // Noise floor estimate: 10th percentile of frame energies.
    let mut sorted = rms.to_vec();
    sorted.sort_by(f32::total_cmp);
    let floor = sorted.get(sorted.len() / 10).copied().unwrap_or(0.0);
    (floor * SPEECH_OVER_NOISE).max(MIN_SPEECH_RMS)
}

pub fn analyze(samples: &[f32], rate: u32) -> SpeechStats {
    let rms = frame_rms(samples, rate);
    let threshold = speech_threshold(&rms);
    let voiced_ms = rms.iter().filter(|&&r| r >= threshold).count() * FRAME_MS;
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    SpeechStats { voiced_ms, peak, has_speech: voiced_ms >= MIN_VOICED_MS }
}

/// Returns the sub-slice from shortly before the first voiced frame to
/// shortly after the last one.
pub fn trim_silence(samples: &[f32], rate: u32) -> &[f32] {
    let rms = frame_rms(samples, rate);
    let threshold = speech_threshold(&rms);
    let frame = (rate as usize * FRAME_MS / 1000).max(1);
    let pad = rate as usize * TRIM_PADDING_MS / 1000;
    let first = rms.iter().position(|&r| r >= threshold);
    let last = rms.iter().rposition(|&r| r >= threshold);
    match (first, last) {
        (Some(f), Some(l)) => {
            let start = (f * frame).saturating_sub(pad);
            let end = ((l + 1) * frame + pad).min(samples.len());
            &samples[start..end]
        }
        _ => samples,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 16_000;

    fn tone(secs: f32, amp: f32) -> Vec<f32> {
        (0..(RATE as f32 * secs) as usize)
            .map(|i| (i as f32 * 0.07).sin() * amp)
            .collect()
    }

    fn noise(secs: f32, amp: f32) -> Vec<f32> {
        // Deterministic pseudo-noise.
        let mut x: u32 = 12345;
        (0..(RATE as f32 * secs) as usize)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                ((x >> 16) as f32 / 32768.0 - 1.0) * amp
            })
            .collect()
    }

    #[test]
    fn silence_has_no_speech() {
        assert!(!analyze(&vec![0.0; 32_000], RATE).has_speech);
        assert!(!analyze(&noise(2.0, 0.002), RATE).has_speech);
    }

    #[test]
    fn steady_room_noise_is_not_speech() {
        // Loud but constant background noise: everything sits at the floor.
        let stats = analyze(&noise(2.0, 0.05), RATE);
        assert!(!stats.has_speech, "{stats:?}");
    }

    #[test]
    fn speech_over_noise_is_detected() {
        let mut s = noise(1.0, 0.005);
        s.extend(tone(0.5, 0.3));
        s.extend(noise(1.0, 0.005));
        let stats = analyze(&s, RATE);
        assert!(stats.has_speech, "{stats:?}");
        assert!(stats.voiced_ms >= 400);
    }

    #[test]
    fn trim_keeps_speech_with_padding() {
        let mut s = vec![0.0; RATE as usize * 2];
        s.extend(tone(0.5, 0.3));
        s.extend(vec![0.0; RATE as usize * 2]);
        let trimmed = trim_silence(&s, RATE);
        let secs = trimmed.len() as f32 / RATE as f32;
        assert!((0.9..1.1).contains(&secs), "{secs}");
    }
}
