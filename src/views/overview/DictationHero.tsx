import { Check, Copy, Loader2, Mic, RotateCcw, Square, TriangleAlert } from "lucide-react";
import { Button, Keys } from "../../components/controls";
import { api } from "../../lib/api";
import { formatClock } from "../../lib/format";
import { describeNotice } from "../../lib/notice";
import { useEcho } from "../../state/EchoProvider";
import { useAudioLevel, useTicker } from "../../state/hooks";
import s from "./Overview.module.css";

export function DictationHero() {
  const { snapshot } = useEcho();
  const { status, settings, engine, lastResult } = snapshot;
  const recording = status.phase === "recording";
  const processing = status.phase === "processing";
  const level = useAudioLevel();
  const now = useTicker(recording);
  const notice = status.notice ? describeNotice(status.notice) : null;
  const ready = engine.state === "ready" || engine.state === "loading";

  let title: React.ReactNode;
  let detail: React.ReactNode;
  if (recording) {
    title = "Listening…";
    detail = (
      <>
        {formatClock(now - (status.recordingSince ?? now))} ·{" "}
        {settings.mode === "pushToTalk" ? "release to finish" : "press the shortcut again to finish"} · Esc to cancel
      </>
    );
  } else if (processing) {
    title = "Transcribing on this PC…";
    detail = status.queued > 1 ? `${status.queued} dictations queued` : "This usually takes a second or two";
  } else if (notice) {
    title = notice.title;
    detail = notice.detail;
  } else if (!ready) {
    title = engine.state === "failed" ? "The speech model failed to load" : "Select a speech model";
    detail = engine.error ?? "Choose an installed model in Settings.";
  } else {
    title = (
      <span className={s.heroPrompt}>
        {settings.mode === "pushToTalk" ? "Hold" : "Press"} <Keys accelerator={settings.hotkey} large /> and speak
      </span>
    );
    detail = "Your words appear wherever you're typing.";
  }

  const orbState = recording ? "recording" : processing ? "processing" : notice?.tone === "error" ? "error" : notice ? "done" : "idle";
  // Perceptual scaling: quiet speech should still move the orb visibly.
  const scale = recording ? 1 + Math.min(1, Math.sqrt(level) * 1.6) * 0.22 : 1;

  return (
    <section className={s.hero} data-state={orbState} aria-live="polite">
      <div className={s.orbWrap}>
        <div className={s.orbHalo} style={{ transform: `scale(${scale * 1.18})` }} />
        <div className={s.orb} style={{ transform: `scale(${scale})` }}>
          {recording ? (
            <Mic size={26} />
          ) : processing ? (
            <Loader2 size={26} className={s.spin} />
          ) : orbState === "error" ? (
            <TriangleAlert size={24} />
          ) : orbState === "done" ? (
            <Check size={26} />
          ) : (
            <Mic size={26} />
          )}
        </div>
      </div>
      <div className={s.heroText}>
        <div className={s.heroTitle}>{title}</div>
        {detail && <div className={s.heroDetail}>{detail}</div>}
        <div className={s.heroActions}>
          {status.notice?.kind === "failed" && lastResult.canRetry && (
            <Button size="sm" icon={<RotateCcw size={13} />} onClick={() => void api.retryLast()}>
              Retry transcription
            </Button>
          )}
          {lastResult.text && !recording && !processing && (
            <Button
              size="sm"
              variant="ghost"
              icon={<Copy size={13} />}
              onClick={() => lastResult.text && void api.copyText(lastResult.text)}
            >
              Copy last dictation
            </Button>
          )}
        </div>
      </div>
      <Button
        variant={recording ? "danger" : "secondary"}
        icon={recording ? <Square size={12} fill="currentColor" /> : <Mic size={14} />}
        onClick={() => void api.toggleDictation()}
        disabled={!ready && !recording}
        className={s.heroButton}
      >
        {recording ? "Stop" : "Start"}
      </Button>
    </section>
  );
}
