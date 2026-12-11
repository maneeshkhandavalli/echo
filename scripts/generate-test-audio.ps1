# Regenerates the synthetic speech fixtures used by the ignored end-to-end
# pipeline test (src-tauri/src/pipeline_tests.rs). Uses the Windows built-in
# speech synthesizer: no personal voice data, no network.
#
#   powershell -NoProfile -File scripts/generate-test-audio.ps1
#
# Output is 48 kHz mono 16-bit PCM on purpose, to exercise resampling.
# Note: the exact bytes depend on the installed SAPI voice.
param([string]$OutDir = (Join-Path $PSScriptRoot "..\src-tauri\tests\fixtures\audio"))
Add-Type -AssemblyName System.Speech
New-Item -ItemType Directory -Force $OutDir | Out-Null
$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(48000,
  [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,
  [System.Speech.AudioFormat.AudioChannel]::Mono)
$samples = [ordered]@{
  "tech"      = "I pushed the TypeScript changes to GitHub, and the Rust backend now builds with Tauri. The API is ready."
  "paragraph" = "Hello there. New paragraph. How are you doing today?"
  "short"     = "Yes."
}
foreach ($name in $samples.Keys) {
  $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
  $synth.SetOutputToWaveFile((Join-Path $OutDir "$name.wav"), $fmt)
  $synth.Speak($samples[$name])
  $synth.Dispose()
}
Get-ChildItem $OutDir -Filter *.wav | Select-Object Name, Length
