// Mirrors the serde types exposed by the Rust backend (camelCase).

export type RecordingMode = "pushToTalk" | "toggle";
export type InsertionMethod = "paste" | "type";
export type ThemePreference = "system" | "light" | "dark";

export interface TextSettings {
  capitalizeFirst: boolean;
  removeFillers: boolean;
  spokenLineBreaks: boolean;
  spokenPunctuation: boolean;
  trailingSpace: boolean;
}

export interface Replacement {
  from: string;
  to: string;
}

export interface Settings {
  hotkey: string;
  mode: RecordingMode;
  microphone: string | null;
  modelId: string | null;
  language: string;
  text: TextSettings;
  vocabulary: string[];
  replacements: Replacement[];
  insertion: InsertionMethod;
  restoreClipboard: boolean;
  launchAtStartup: boolean;
  theme: ThemePreference;
  sounds: boolean;
  showIndicator: boolean;
  historyEnabled: boolean;
  historyRetentionDays: number | null;
  highAccuracy: boolean;
}

export type Phase = "idle" | "recording" | "processing" | "done" | "error";

export type Notice =
  | { kind: "inserted"; chars: number }
  | { kind: "copied"; reason: string }
  | { kind: "noSpeech" }
  | { kind: "tooShort" }
  | { kind: "cancelled" }
  | { kind: "failed"; message: string; retryable: boolean };

export interface DictationStatus {
  phase: Phase;
  notice: Notice | null;
  recordingSince: number | null;
  queued: number;
}

export type LoadState = "unloaded" | "loading" | "ready" | "failed";

export interface BackendInfo {
  device: string;
  detail: string;
}

export interface EngineStatus {
  state: LoadState;
  modelId: string | null;
  backend: BackendInfo | null;
  error: string | null;
}

export interface LastResult {
  text: string | null;
  canRetry: boolean;
}

export interface AppSnapshot {
  version: string;
  settings: Settings;
  status: DictationStatus;
  engine: EngineStatus;
  lastResult: LastResult;
  hotkeyError: string | null;
  dataDir: string;
  historyAvailable: boolean;
}

export interface InputDevice {
  name: string;
  isDefault: boolean;
}

export type Speed = "fastest" | "balanced" | "slow";

export interface ModelInfo {
  id: string;
  name: string;
  description: string;
  engine: "whisper";
  fileName: string;
  sizeBytes: number;
  ramMb: number;
  multilingual: boolean;
  speed: Speed;
  accuracy: number;
  recommended: boolean;
  installed: boolean;
  downloading: boolean;
}

export interface DownloadProgress {
  id: string;
  downloaded: number;
  total: number;
}

export interface HistoryEntry {
  id: number;
  createdAt: number;
  text: string;
  durationMs: number;
  modelId: string;
  language: string | null;
  inserted: boolean;
}
