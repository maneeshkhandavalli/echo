import { Check, ClipboardCheck, Info, TriangleAlert, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, subscribe } from "../lib/api";
import { formatClock } from "../lib/format";
import { describeNotice } from "../lib/notice";
import type { DictationStatus, Notice } from "../lib/types";

const BARS = 9;

/**
 * The floating recording indicator. Lives in its own transparent,
 * click-through, non-activating window; only this pill is ever visible.
 */
export function Indicator() {
  const [status, setStatus] = useState<DictationStatus | null>(null);
  const [enabled, setEnabled] = useState(true);

  useEffect(() => {
    void api.snapshot().then((snap) => {
      setStatus(snap.status);
      setEnabled(snap.settings.showIndicator);
    });
    const offs = [
      subscribe("dictation://status", setStatus),
      subscribe("settings://changed", (s) => setEnabled(s.showIndicator)),
    ];
    return () => offs.forEach((off) => off());
  }, []);

  const phase = status?.phase ?? "idle";
  const visible = enabled && phase !== "idle";

  return (
    <div className="stage">
      <div className="pill" data-visible={visible || undefined} data-phase={phase} role="status" aria-live="polite">
        {phase === "recording" && <Recording since={status?.recordingSince ?? Date.now()} />}
        {phase === "processing" && <Processing />}
        {(phase === "done" || phase === "error") && status?.notice && <Result notice={status.notice} />}
      </div>
    </div>
  );
}

function Recording({ since }: { since: number }) {
  const [levels, setLevels] = useState<number[]>(() => Array(BARS).fill(0));
  const [now, setNow] = useState(Date.now());
  const latest = useRef(0);

  useEffect(() => subscribe("audio://level", (l) => (latest.current = l)), []);
  useEffect(() => {
    // Sample on animation frames at most 30x/s for a smooth, cheap meter.
    const id = window.setInterval(() => {
      setLevels((prev) => [...prev.slice(1), latest.current]);
      setNow(Date.now());
    }, 33);
    return () => window.clearInterval(id);
  }, []);

  return (
    <>
      <span className="live-dot" />
      <span className="wave" aria-hidden>
        {levels.map((l, i) => {
          // sqrt for perceptual loudness; centre bars slightly taller.
          const shape = 1 - Math.abs(i - (BARS - 1) / 2) / BARS;
          const h = 3 + Math.min(1, Math.sqrt(l) * 1.8) * 17 * (0.55 + shape * 0.45);
          return <span key={i} className="bar" style={{ height: `${h}px` }} />;
        })}
      </span>
      <span className="clock">{formatClock(now - since)}</span>
    </>
  );
}

function Processing() {
  return (
    <>
      <span className="dots" aria-hidden>
        <span />
        <span />
        <span />
      </span>
      <span className="label">Transcribing</span>
    </>
  );
}

function Result({ notice }: { notice: Notice }) {
  const text = describeNotice(notice);
  const icon =
    notice.kind === "inserted" ? (
      <Check size={15} strokeWidth={2.5} />
    ) : notice.kind === "copied" ? (
      <ClipboardCheck size={15} />
    ) : notice.kind === "cancelled" ? (
      <X size={15} />
    ) : text.tone === "error" ? (
      <TriangleAlert size={15} />
    ) : (
      <Info size={15} />
    );
  const label =
    notice.kind === "copied" ? "Copied · press Ctrl+V" : notice.kind === "failed" ? notice.message : text.title;
  return (
    <>
      <span className={`result-icon tone-${text.tone}`}>{icon}</span>
      <span className="label" title={label}>
        {label}
      </span>
    </>
  );
}
