import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, errorMessage, subscribe } from "../lib/api";
import type { AppSnapshot, DictationStatus, EngineStatus, Settings } from "../lib/types";

interface EchoState {
  snapshot: AppSnapshot;
  /** Applies a settings change optimistically. Resolves to an error message, or null on success. */
  updateSettings: (change: Partial<Settings> | ((s: Settings) => Settings)) => Promise<string | null>;
  refresh: () => Promise<void>;
}

const EchoContext = createContext<EchoState | null>(null);

export function useEcho(): EchoState {
  const ctx = useContext(EchoContext);
  if (!ctx) throw new Error("useEcho must be used inside <EchoProvider>");
  return ctx;
}

export function useSettings(): [Settings, EchoState["updateSettings"]] {
  const { snapshot, updateSettings } = useEcho();
  return [snapshot.settings, updateSettings];
}

export function EchoProvider({ children, fallback }: { children: ReactNode; fallback: ReactNode }) {
  const [snapshot, setSnapshot] = useState<AppSnapshot | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  // Latest settings, for building updates without stale closures.
  const settingsRef = useRef<Settings | null>(null);

  const refresh = useCallback(async () => {
    try {
      const snap = await api.snapshot();
      settingsRef.current = snap.settings;
      setSnapshot(snap);
    } catch (e) {
      setLoadError(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    void refresh();
    const patch = (p: Partial<AppSnapshot>) => setSnapshot((s) => (s ? { ...s, ...p } : s));
    const offs = [
      subscribe("dictation://status", (status: DictationStatus) => {
        patch({ status });
        // A finished dictation may have produced a new "last result".
        if (status.phase === "done" || status.phase === "error") void refresh();
      }),
      subscribe("engine://status", (engine: EngineStatus) => patch({ engine })),
      subscribe("settings://changed", (settings: Settings) => {
        settingsRef.current = settings;
        patch({ settings });
      }),
    ];
    return () => offs.forEach((off) => off());
  }, [refresh]);

  // Errors must still reveal the window (it is shown only after first render).
  useEffect(() => {
    if (loadError) void api.frontendReady();
  }, [loadError]);

  const updateSettings = useCallback<EchoState["updateSettings"]>(async (change) => {
    const current = settingsRef.current;
    if (!current) return "Settings are not loaded yet.";
    const next = typeof change === "function" ? change(current) : { ...current, ...change };
    settingsRef.current = next;
    setSnapshot((s) => (s ? { ...s, settings: next } : s));
    try {
      const saved = await api.updateSettings(next);
      settingsRef.current = saved;
      setSnapshot((s) => (s ? { ...s, settings: saved, hotkeyError: null } : s));
      return null;
    } catch (e) {
      settingsRef.current = current;
      setSnapshot((s) => (s ? { ...s, settings: current } : s));
      return errorMessage(e);
    }
  }, []);

  const value = useMemo(
    () => (snapshot ? { snapshot, updateSettings, refresh } : null),
    [snapshot, updateSettings, refresh],
  );

  if (!value) {
    return loadError ? <div style={{ padding: 32 }}>Echo could not start: {loadError}</div> : <>{fallback}</>;
  }
  return <EchoContext.Provider value={value}>{children}</EchoContext.Provider>;
}
