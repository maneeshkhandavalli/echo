import { useEffect, useRef, useState } from "react";
import { Keys } from "../../components/controls";
import { captureShortcut } from "../../lib/shortcut";
import s from "./Settings.module.css";

interface Props {
  value: string;
  onChange: (accelerator: string) => Promise<string | null>;
}

/**
 * Click, then press the new combination. Esc cancels. The backend registers
 * the shortcut before it is saved, so a combination already owned by another
 * app is rejected with a clear message and the old shortcut stays active.
 */
export function ShortcutRecorder({ value, onChange }: Props) {
  const [recording, setRecording] = useState(false);
  const [hint, setHint] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const ref = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!recording) return;
    const onKey = async (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
        setRecording(false);
        setHint(null);
        return;
      }
      const result = captureShortcut(e);
      if (result.kind === "pending") return;
      if (result.kind === "invalid") {
        setHint(result.reason);
        return;
      }
      setRecording(false);
      setHint(null);
      setError(await onChange(result.value));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [recording, onChange]);

  return (
    <div className={s.recorderWrap}>
      <button
        ref={ref}
        type="button"
        className={s.recorder}
        data-recording={recording || undefined}
        onClick={() => {
          setError(null);
          setHint(null);
          setRecording((r) => !r);
        }}
        onBlur={() => setRecording(false)}
        aria-label={recording ? "Press the new shortcut" : `Change shortcut, currently ${value}`}
      >
        {recording ? <span className={s.recorderPrompt}>Press keys…</span> : <Keys accelerator={value} />}
      </button>
      {(hint || error) && (
        <div className={error ? s.fieldError : s.fieldHint} role={error ? "alert" : undefined}>
          {error ?? hint}
        </div>
      )}
    </div>
  );
}
