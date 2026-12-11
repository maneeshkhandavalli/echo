import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, subscribe } from "../lib/api";
import type { DownloadProgress, HistoryEntry, InputDevice, ModelInfo, ThemePreference } from "../lib/types";

/** Live microphone peak level (0–1) while recording. */
export function useAudioLevel(): number {
  const [level, setLevel] = useState(0);
  useEffect(() => subscribe("audio://level", setLevel), []);
  return level;
}

export function useModels() {
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [progress, setProgress] = useState<Record<string, DownloadProgress>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});

  const reload = useCallback(() => {
    api.listModels().then(setModels, () => undefined);
  }, []);

  useEffect(() => {
    reload();
    const offs = [
      subscribe("models://changed", reload),
      subscribe("models://progress", (p) => setProgress((prev) => ({ ...prev, [p.id]: p }))),
    ];
    return () => offs.forEach((off) => off());
  }, [reload]);

  const download = useCallback(async (id: string) => {
    setErrors(({ [id]: _, ...rest }) => rest);
    try {
      await api.downloadModel(id);
    } catch (e) {
      setErrors((prev) => ({ ...prev, [id]: errorMessage(e) }));
    } finally {
      setProgress(({ [id]: _, ...rest }) => rest);
    }
  }, []);

  const remove = useCallback(async (id: string) => {
    try {
      await api.deleteModel(id);
    } catch (e) {
      setErrors((prev) => ({ ...prev, [id]: errorMessage(e) }));
    }
  }, []);

  return { models, progress, errors, download, remove, cancel: api.cancelDownload };
}

export function useHistory(query: string, limit = 200) {
  const [entries, setEntries] = useState<HistoryEntry[] | null>(null);

  const reload = useCallback(() => {
    api.listHistory(query.trim() || null, limit).then(setEntries, () => setEntries([]));
  }, [query, limit]);

  useEffect(() => {
    const t = window.setTimeout(reload, query ? 120 : 0);
    return () => window.clearTimeout(t);
  }, [reload, query]);

  useEffect(() => subscribe("history://changed", reload), [reload]);

  return { entries, reload };
}

export function useMicrophones() {
  const [devices, setDevices] = useState<InputDevice[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const reload = useCallback(() => {
    api.listMicrophones().then(
      (d) => {
        setDevices(d);
        setError(null);
      },
      (e) => setError(errorMessage(e)),
    );
  }, []);
  useEffect(reload, [reload]);
  return { devices, error, reload };
}

/** Applies the theme preference to the document, following the OS when "system". */
export function useThemeEffect(preference: ThemePreference) {
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const resolved = preference === "system" ? (media.matches ? "dark" : "light") : preference;
      document.documentElement.dataset.theme = resolved;
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [preference]);
}

/** Re-renders every `intervalMs` while `active`, for live clocks. */
export function useTicker(active: boolean, intervalMs = 250): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const id = window.setInterval(() => setNow(Date.now()), intervalMs);
    return () => window.clearInterval(id);
  }, [active, intervalMs]);
  return now;
}
