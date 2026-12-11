use std::path::Path;
use std::sync::Once;
use std::time::Instant;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

use super::{BackendInfo, EngineError, TranscribeRequest, Transcript, Transcriber};

/// whisper.cpp needs at least one second of audio; shorter input is padded.
const MIN_SAMPLES: usize = 16_000 + 1_600;
/// Segments the model itself considers non-speech are dropped.
const NO_SPEECH_DROP: f32 = 0.8;

pub struct WhisperEngine {
    // `state` keeps the context alive through an internal Arc; the context is
    // held too so it is obviously owned by the engine.
    _ctx: WhisperContext,
    state: WhisperState,
    threads: i32,
    multilingual: bool,
}

fn silence_native_logging() {
    // Routes whisper.cpp/ggml logging away from stderr. Without the
    // `log_backend` feature the messages are discarded, which also guarantees
    // the native library never logs anything derived from user audio.
    static ONCE: Once = Once::new();
    if !diagnostics() {
        ONCE.call_once(whisper_rs::install_logging_hooks);
    }
}

/// Developer switch: `ECHO_WHISPER_DIAG=1` keeps whisper.cpp's native
/// logging and prints its timing breakdown after every transcription.
/// Never enable this for real use: native logs may include decoded text.
fn diagnostics() -> bool {
    std::env::var_os("ECHO_WHISPER_DIAG").is_some()
}

/// Note: shrinking the encoder window (`audio_ctx`) to the clip length was
/// evaluated and rejected: it is ~3x faster but caused repetition
/// hallucinations ("Yes. Yes. Yes.") on short clips.
fn inference_threads() -> i32 {
    // Developer override for benchmarking.
    // Beyond ~8 threads whisper.cpp gains little and hybrid CPUs start
    // scheduling work onto efficiency cores.
    if let Some(n) = std::env::var("ECHO_WHISPER_THREADS").ok().and_then(|v| v.parse::<i32>().ok()) {
        return n.clamp(1, 64);
    }
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    n.clamp(1, 8) as i32
}

impl WhisperEngine {
    pub fn load(path: &Path) -> Result<Self, EngineError> {
        silence_native_logging();
        let path_str = path
            .to_str()
            .ok_or_else(|| EngineError::Load("model path is not valid UTF-8".into()))?;
        let mut params = WhisperContextParameters::default();
        // Measured on CPU (i7-13700H, MSVC build): flash attention made
        // inference ~25% slower, so it stays off until a GPU backend exists.
        params.flash_attn(false);
        let ctx = WhisperContext::new_with_params(path_str, params)
            .map_err(|e| EngineError::Load(e.to_string()))?;
        let state = ctx.create_state().map_err(|e| EngineError::Load(e.to_string()))?;
        let multilingual = ctx.is_multilingual();
        let mut engine = Self { _ctx: ctx, state, threads: inference_threads(), multilingual };
        engine.warm_up();
        Ok(engine)
    }

    /// Runs one throwaway pass so the first real dictation doesn't pay for
    /// compute-buffer allocation and cold caches.
    fn warm_up(&mut self) {
        let started = Instant::now();
        let req = TranscribeRequest {
            audio: vec![0.0; MIN_SAMPLES],
            language: Some("en".into()),
            prompt: None,
            high_accuracy: false,
        };
        let _ = self.transcribe(&req);
        log::info!("whisper warm-up took {:?}", started.elapsed());
    }

    fn params<'a, 'b>(&self, req: &'a TranscribeRequest) -> FullParams<'a, 'b> {
        let strategy = if req.high_accuracy {
            SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 }
        } else {
            SamplingStrategy::Greedy { best_of: 1 }
        };
        let mut p = FullParams::new(strategy);
        p.set_n_threads(self.threads);
        p.set_translate(false);
        // English-only models must be told "en"; multilingual models may
        // auto-detect when no language is given.
        let language = if self.multilingual { req.language.as_deref() } else { Some("en") };
        p.set_language(language.or(Some("auto")));
        p.set_no_context(true);
        p.set_no_timestamps(true);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        p.set_print_special(false);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        if let Some(prompt) = req.prompt.as_deref().filter(|p| !p.is_empty()) {
            p.set_initial_prompt(prompt);
        }
        p
    }
}

impl Transcriber for WhisperEngine {
    fn transcribe(&mut self, req: &TranscribeRequest) -> Result<Transcript, EngineError> {
        let started = Instant::now();
        let padded;
        let audio: &[f32] = if req.audio.len() < MIN_SAMPLES {
            padded = {
                let mut v = req.audio.clone();
                v.resize(MIN_SAMPLES, 0.0);
                v
            };
            &padded
        } else {
            &req.audio
        };

        let params = self.params(req);
        if diagnostics() {
            self._ctx.reset_timings();
        }
        self.state
            .full(params, audio)
            .map_err(|e| EngineError::Inference(e.to_string()))?;
        if diagnostics() {
            self._ctx.print_timings();
        }

        let mut text = String::new();
        for segment in self.state.as_iter() {
            if segment.no_speech_probability() > NO_SPEECH_DROP {
                continue;
            }
            match segment.to_str_lossy() {
                Ok(s) => text.push_str(&s),
                Err(e) => return Err(EngineError::Inference(e.to_string())),
            }
        }
        let language = whisper_rs::get_lang_str(self.state.full_lang_id_from_state())
            .map(str::to_owned);

        Ok(Transcript { text: text.trim().to_owned(), language, elapsed: started.elapsed() })
    }

    fn backend(&self) -> BackendInfo {
        let info = whisper_rs::print_system_info();
        let simd = ["AVX512", "AVX2", "AVX", "NEON"]
            .into_iter()
            .find(|f| info.contains(&format!("{f} = 1")));
        let detail = match simd {
            Some(f) => format!("{f} · {} threads", self.threads),
            None => format!("{} threads", self.threads),
        };
        BackendInfo { device: "CPU".into(), detail }
    }
}
