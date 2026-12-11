// Typed wrappers around the backend's commands and events.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSnapshot,
  DictationStatus,
  DownloadProgress,
  EngineStatus,
  HistoryEntry,
  InputDevice,
  ModelInfo,
  Settings,
} from "./types";

export const api = {
  snapshot: () => invoke<AppSnapshot>("get_snapshot"),
  updateSettings: (settings: Settings) => invoke<Settings>("update_settings", { settings }),
  listMicrophones: () => invoke<InputDevice[]>("list_microphones"),
  listModels: () => invoke<ModelInfo[]>("list_models"),
  downloadModel: (id: string) => invoke<void>("download_model", { id }),
  cancelDownload: (id: string) => invoke<void>("cancel_download", { id }),
  deleteModel: (id: string) => invoke<void>("delete_model", { id }),
  listHistory: (query: string | null, limit = 100, offset = 0) =>
    invoke<HistoryEntry[]>("list_history", { query, limit, offset }),
  deleteHistoryEntry: (id: number) => invoke<void>("delete_history_entry", { id }),
  clearHistory: () => invoke<void>("clear_history"),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  toggleDictation: () => invoke<void>("toggle_dictation"),
  retryLast: () => invoke<void>("retry_last"),
  frontendReady: () => invoke<void>("frontend_ready"),
};

interface EventMap {
  "dictation://status": DictationStatus;
  "audio://level": number;
  "engine://status": EngineStatus;
  "models://progress": DownloadProgress;
  "models://changed": null;
  "history://changed": null;
  "settings://changed": Settings;
}

export type EventName = keyof EventMap;

/** Subscribes to a backend event; returns a synchronous cleanup function. */
export function subscribe<E extends EventName>(event: E, handler: (payload: EventMap[E]) => void): () => void {
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  void listen<EventMap[E]>(event, (e) => handler(e.payload)).then((fn) => {
    if (disposed) fn();
    else unlisten = fn;
  });
  return () => {
    disposed = true;
    unlisten?.();
  };
}

/** Errors from commands arrive as plain strings. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong.";
}
