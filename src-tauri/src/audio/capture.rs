//! Real-time microphone capture.
//!
//! The cpal data callback only downmixes to mono and pushes samples into a
//! lock-free SPSC ring buffer: no locks, no allocation, no I/O. A dedicated
//! "collector" thread owns the stream, drains the ring buffer into the
//! recording, and reports input levels for the UI meter.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use super::AudioError;
use super::devices::{device_name, resolve};

const DRAIN_INTERVAL: Duration = Duration::from_millis(15);
const LEVEL_INTERVAL: Duration = Duration::from_millis(33);
const OPEN_TIMEOUT: Duration = Duration::from_secs(4);

/// Captured mono audio at the device's native sample rate.
#[derive(Debug, Clone)]
pub struct Recording {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    /// Samples lost because the collector fell behind (should stay 0).
    pub dropped: usize,
    /// Set when the device failed mid-recording; `samples` holds what was
    /// captured up to that point.
    pub interrupted: Option<String>,
}

/// A running capture. Dropping it without calling [`CaptureSession::stop`]
/// stops the stream and discards the audio.
pub struct CaptureSession {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<Recording>>,
    pub device: String,
    pub sample_rate: u32,
}

struct Shared {
    stop: Arc<AtomicBool>,
    dropped: AtomicUsize,
    failed: AtomicBool,
    failure: std::sync::Mutex<Option<String>>,
}

impl CaptureSession {
    /// Opens the microphone and starts recording. Returns once the stream is
    /// running so the caller can report failures immediately.
    pub fn start<F>(device_name: Option<&str>, on_level: F) -> Result<Self, AudioError>
    where
        F: Fn(f32) + Send + 'static,
    {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(String, u32), AudioError>>(1);
        let wanted = device_name.map(str::to_owned);
        let thread_stop = stop.clone();

        let handle = std::thread::Builder::new()
            .name("echo-audio".into())
            .spawn(move || collector(wanted, thread_stop, ready_tx, on_level))
            .map_err(|e| AudioError::Device(e.to_string()))?;

        match ready_rx.recv_timeout(OPEN_TIMEOUT) {
            Ok(Ok((device, sample_rate))) => {
                Ok(Self { stop, handle: Some(handle), device, sample_rate })
            }
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                stop.store(true, Ordering::SeqCst);
                Err(AudioError::Device("the microphone did not start in time".into()))
            }
        }
    }

    /// Whether the device reported a fatal error (e.g. it was unplugged).
    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Stops the stream and returns everything captured.
    pub fn stop(mut self) -> Recording {
        self.stop.store(true, Ordering::SeqCst);
        let handle = self.handle.take().expect("capture handle present until stop");
        handle.join().unwrap_or_else(|_| Recording {
            samples: Vec::new(),
            sample_rate: self.sample_rate,
            dropped: 0,
            interrupted: Some("the audio thread crashed".into()),
        })
    }
}

impl Drop for CaptureSession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn collector<F: Fn(f32)>(
    wanted: Option<String>,
    stop: Arc<AtomicBool>,
    ready: mpsc::SyncSender<Result<(String, u32), AudioError>>,
    on_level: F,
) -> Recording {
    let shared = Arc::new(Shared {
        stop,
        dropped: AtomicUsize::new(0),
        failed: AtomicBool::new(false),
        failure: std::sync::Mutex::new(None),
    });

    let opened = open_stream(wanted.as_deref(), shared.clone());
    let (stream, mut consumer, device, sample_rate) = match opened {
        Ok(v) => v,
        Err(e) => {
            let _ = ready.send(Err(e));
            return Recording {
                samples: Vec::new(),
                sample_rate: 0,
                dropped: 0,
                interrupted: None,
            };
        }
    };
    let _ = ready.send(Ok((device, sample_rate)));

    // Pre-allocate ~30 s so typical dictations never reallocate.
    let mut samples: Vec<f32> = Vec::with_capacity(sample_rate as usize * 30);
    let mut last_level = Instant::now();
    let mut peak_since_report = 0.0f32;

    loop {
        let finished = shared.stop.load(Ordering::SeqCst) || shared.failed.load(Ordering::SeqCst);
        let available = consumer.slots();
        if available > 0 {
            if let Ok(chunk) = consumer.read_chunk(available) {
                let (a, b) = chunk.as_slices();
                for &s in a.iter().chain(b) {
                    peak_since_report = peak_since_report.max(s.abs());
                }
                samples.extend_from_slice(a);
                samples.extend_from_slice(b);
                chunk.commit_all();
            }
        }
        if last_level.elapsed() >= LEVEL_INTERVAL {
            on_level(peak_since_report.min(1.0));
            peak_since_report = 0.0;
            last_level = Instant::now();
        }
        if finished {
            break;
        }
        std::thread::sleep(DRAIN_INTERVAL);
    }

    drop(stream);
    // Collect anything pushed between the last drain and the stream closing.
    while let Ok(s) = consumer.pop() {
        samples.push(s);
    }
    on_level(0.0);

    let interrupted = if shared.failed.load(Ordering::SeqCst) {
        Some(
            shared
                .failure
                .lock()
                .ok()
                .and_then(|g| g.clone())
                .unwrap_or_else(|| "the microphone stopped unexpectedly".into()),
        )
    } else {
        None
    };

    Recording {
        samples,
        sample_rate,
        dropped: shared.dropped.load(Ordering::Relaxed),
        interrupted,
    }
}

type Opened = (cpal::Stream, rtrb::Consumer<f32>, String, u32);

fn open_stream(wanted: Option<&str>, shared: Arc<Shared>) -> Result<Opened, AudioError> {
    let host = cpal::default_host();
    let device = resolve(&host, wanted)?;
    let name = device_name(&device).unwrap_or_else(|| "Microphone".into());
    let supported = device.default_input_config()?;
    let sample_rate = supported.sample_rate();
    let channels = usize::from(supported.channels().max(1));
    let config = supported.config();

    // Two seconds of headroom: the collector drains every ~15 ms.
    let (producer, consumer) = rtrb::RingBuffer::<f32>::new(sample_rate as usize * 2);

    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config, channels, producer, shared),
        SampleFormat::I16 => build::<i16>(&device, &config, channels, producer, shared),
        SampleFormat::I32 => build::<i32>(&device, &config, channels, producer, shared),
        SampleFormat::U16 => build::<u16>(&device, &config, channels, producer, shared),
        SampleFormat::U8 => build::<u8>(&device, &config, channels, producer, shared),
        SampleFormat::I8 => build::<i8>(&device, &config, channels, producer, shared),
        SampleFormat::F64 => build::<f64>(&device, &config, channels, producer, shared),
        other => {
            return Err(AudioError::Device(format!("unsupported sample format {other:?}")));
        }
    }?;
    stream.play()?;
    Ok((stream, consumer, name, sample_rate))
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    mut producer: rtrb::Producer<f32>,
    shared: Arc<Shared>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let cb_shared = shared.clone();
    let inv_channels = 1.0 / channels as f32;
    let data_cb = move |data: &[T], _: &cpal::InputCallbackInfo| {
        // Real-time context: arithmetic and a wait-free push only.
        for frame in data.chunks_exact(channels) {
            let mut sum = 0.0f32;
            for &s in frame {
                sum += f32::from_sample_(s);
            }
            if producer.push(sum * inv_channels).is_err() {
                cb_shared.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    };
    let err_cb = move |err: cpal::Error| {
        use cpal::ErrorKind as K;
        match err.kind() {
            // Recoverable or informational: the stream keeps running.
            K::Xrun | K::DeviceChanged | K::RealtimeDenied => {}
            _ => {
                if let Ok(mut slot) = shared.failure.lock() {
                    slot.get_or_insert_with(|| err.to_string());
                }
                shared.failed.store(true, Ordering::SeqCst);
            }
        }
    };
    Ok(device.build_input_stream::<T, _, _>(*config, data_cb, err_cb, None)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records ~2 s from the default microphone and reports levels only.
    /// `cargo test --release capture_default_mic -- --ignored --nocapture`
    #[test]
    #[ignore = "uses the real microphone"]
    fn capture_default_mic() {
        let levels = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = levels.clone();
        let started = Instant::now();
        let session = CaptureSession::start(None, move |l| sink.lock().unwrap().push(l)).expect("mic opens");
        let open_latency = started.elapsed();
        eprintln!("opened \"{}\" at {} Hz in {open_latency:?}", session.device, session.sample_rate);
        std::thread::sleep(Duration::from_secs(2));
        let rec = session.stop();
        let secs = rec.samples.len() as f32 / rec.sample_rate as f32;
        let peak = rec.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let n = levels.lock().unwrap().len();
        eprintln!("captured {secs:.2}s, dropped {}, peak {peak:.4}, {n} level reports", rec.dropped);
        assert!((1.8..2.4).contains(&secs), "{secs}");
        assert_eq!(rec.dropped, 0);
        assert!(rec.interrupted.is_none());
        assert!(n > 40, "level reports {n}");
    }
}
