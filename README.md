# Echo

Local-first, system-wide voice typing for Windows. Hold a shortcut, speak, release: Echo transcribes on your PC and types the text into whatever app has focus. Nothing leaves your machine. The only network use is downloading a speech model, which is pinned and SHA-256 verified.

Stack: Tauri 2 · Rust · React + TypeScript · CPAL · whisper.cpp (whisper-rs) · SQLite.

> Status: early development. The first milestone, end-to-end dictation, works. Fuller docs (architecture, decisions, models, roadmap) are still to come.

## Prerequisites (Windows)

- **Node.js** 20+ and npm
- **Rust** (stable, via rustup) with the MSVC toolchain
- **Visual Studio 2022 Build Tools** with:
  - Desktop development with C++ (MSVC v143, Windows 11 SDK)
  - C++ CMake tools for Windows
  - C++ Clang compiler for Windows (provides libclang for bindgen)
- WebView2 runtime (preinstalled on Windows 11)

whisper-rs builds whisper.cpp from source and generates bindings with bindgen, so it needs to find CMake and libclang. Set these in the shell you build from (paths for a default Build Tools install):

```sh
# Git Bash
VS="C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools"
export CMAKE="$VS/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe"
export LIBCLANG_PATH="$VS/VC/Tools/Llvm/x64/bin"
```

```powershell
# PowerShell
$VS = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools"
$env:CMAKE = "$VS\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe"
$env:LIBCLANG_PATH = "$VS\VC\Tools\Llvm\x64\bin"
```

`.cargo/config.toml` sets `CL=/O2 /DNDEBUG`. Without it, MSVC builds of whisper.cpp come out unoptimized and run about 10× slower (see the comment in that file). If you change it, run `cargo clean -p whisper-rs-sys`.

## Build and run

```sh
npm install
npm run tauri dev                    # development
npx tauri build --no-bundle          # release exe: src-tauri/target/release/echo.exe
npx tauri build                      # NSIS/MSI installers
```

On first launch, download a model from the Overview page. Base (≈60 MB) is the recommended default.

## Tests

```sh
npm run typecheck && npm test                       # frontend
cd src-tauri && cargo test --release                # Rust unit tests
cargo clippy --release --all-targets
```

Ignored tests need real hardware, a network connection or a model. Run them explicitly:

| Test | Command (from `src-tauri/`) | Needs |
|---|---|---|
| End-to-end transcription | `ECHO_TEST_MODEL=<path to ggml-*.bin> ECHO_TEST_AUDIO=tests/fixtures/audio cargo test --release pipeline_tests -- --ignored --nocapture` | a model file |
| Model download resume and verification | `cargo test --release download_resumes -- --ignored --nocapture` | network (~120 MB) |
| Microphone capture | `cargo test --release capture_default_mic -- --ignored --nocapture` | a microphone |
| Text insertion into a real window | `cargo test --release insert::tests -- --ignored --nocapture --test-threads=1` | an idle desktop (it takes focus and types) |

The audio fixtures in `src-tauri/tests/fixtures/audio/` are synthetic text-to-speech, not recordings of a person. Regenerate them with `scripts/generate-test-audio.ps1`.

## Where things live

| What | Location | In git? |
|---|---|---|
| Settings | `%APPDATA%\app.echo.dictation\settings.json` | no |
| Downloaded models | `%APPDATA%\app.echo.dictation\models\` | no |
| Dictation history (text only) | `%APPDATA%\app.echo.dictation\history.sqlite3` | no |
| Logs (no transcript text) | `%LOCALAPPDATA%\app.echo.dictation\logs\` | no |

## Privacy

- Audio is processed in memory and never written to disk or sent anywhere.
- No telemetry or analytics.
- The only network traffic is model downloads from Hugging Face. Files are pinned to a specific commit and verified against SHA-256 before use.
- History is local, can be turned off, and is pruned after a retention period.
