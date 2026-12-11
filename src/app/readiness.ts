import type { AppSnapshot } from "../lib/types";

export type Tone = "ready" | "busy" | "live" | "off";

export interface Readiness {
  tone: Tone;
  label: string;
  detail: string | null;
}

/** One-line summary of whether dictation will work right now. */
export function describeReadiness(snapshot: AppSnapshot): Readiness {
  const { status, engine } = snapshot;
  if (status.phase === "recording") return { tone: "live", label: "Recording", detail: "Microphone is on" };
  if (status.phase === "processing") return { tone: "busy", label: "Transcribing", detail: "On this device" };

  switch (engine.state) {
    case "ready":
      return {
        tone: "ready",
        label: "Ready",
        detail: engine.backend ? `Local · ${engine.backend.device} · ${engine.backend.detail}` : "Local",
      };
    case "loading":
      return { tone: "busy", label: "Loading model", detail: null };
    case "failed":
      return { tone: "off", label: "Model failed to load", detail: engine.error };
    case "unloaded":
      return { tone: "off", label: "No model", detail: "Download one to start" };
  }
}
