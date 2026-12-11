use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use super::AudioError;

/// Whisper (and most ASR models) expect 16 kHz mono f32 in [-1, 1].
pub const WHISPER_SAMPLE_RATE: u32 = 16_000;

/// Converts mono audio to 16 kHz using a band-limited FFT resampler, so
/// content above 8 kHz is filtered rather than aliased into the speech band.
pub fn to_whisper_rate(samples: &[f32], from_rate: u32) -> Result<Vec<f32>, AudioError> {
    resample(samples, from_rate, WHISPER_SAMPLE_RATE)
}

pub fn resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Result<Vec<f32>, AudioError> {
    if from_rate == to_rate || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    if from_rate == 0 || to_rate == 0 {
        return Err(AudioError::Resample("invalid sample rate".into()));
    }
    let err = |e: &dyn std::fmt::Display| AudioError::Resample(e.to_string());

    let mut resampler = Fft::<f32>::new(from_rate as usize, to_rate as usize, 1024, 1, FixedSync::Input)
        .map_err(|e| err(&e))?;
    let input = InterleavedSlice::new(samples, 1, samples.len()).map_err(|e| err(&e))?;
    let needed = resampler.process_all_needed_output_len(samples.len());
    let mut out = vec![0.0f32; needed];
    let (_, produced) = {
        let mut output = InterleavedSlice::new_mut(&mut out, 1, needed).map_err(|e| err(&e))?;
        resampler
            .process_all_into_buffer(&input, &mut output, samples.len(), None)
            .map_err(|e| err(&e))?
    };
    out.truncate(produced);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32, secs: f32) -> Vec<f32> {
        let n = (rate as f32 * secs) as usize;
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    /// Estimates frequency from positive-going zero crossings.
    fn estimate_freq(samples: &[f32], rate: u32) -> f32 {
        let crossings =
            samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32;
        crossings * rate as f32 / samples.len() as f32
    }

    #[test]
    fn preserves_duration_and_pitch_48k() {
        let input = sine(440.0, 48_000, 1.0);
        let out = to_whisper_rate(&input, 48_000).unwrap();
        assert!((out.len() as i64 - 16_000).abs() <= 2, "len {}", out.len());
        let f = estimate_freq(&out[1000..15_000], 16_000);
        assert!((f - 440.0).abs() < 3.0, "freq {f}");
    }

    #[test]
    fn handles_non_integer_ratio_44_1k() {
        let input = sine(1000.0, 44_100, 0.5);
        let out = to_whisper_rate(&input, 44_100).unwrap();
        assert!((out.len() as i64 - 8_000).abs() <= 2, "len {}", out.len());
        let f = estimate_freq(&out[500..7_500], 16_000);
        assert!((f - 1000.0).abs() < 5.0, "freq {f}");
    }

    #[test]
    fn filters_content_above_nyquist() {
        // A 12 kHz tone cannot be represented at 16 kHz; it must be removed,
        // not aliased down to 4 kHz.
        let out = to_whisper_rate(&sine(12_000.0, 48_000, 0.5), 48_000).unwrap();
        let rms = (out[500..7_500].iter().map(|s| s * s).sum::<f32>() / 7_000.0).sqrt();
        assert!(rms < 0.01, "aliasing rms {rms}");
    }

    #[test]
    fn passthrough_and_empty() {
        assert_eq!(to_whisper_rate(&[0.1, 0.2], 16_000).unwrap(), vec![0.1, 0.2]);
        assert!(to_whisper_rate(&[], 48_000).unwrap().is_empty());
    }
}
