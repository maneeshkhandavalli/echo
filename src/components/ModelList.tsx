import { Check, Download, Trash2, X } from "lucide-react";
import { formatBytes } from "../lib/format";
import type { ModelInfo, Speed } from "../lib/types";
import { useEcho } from "../state/EchoProvider";
import { useModels } from "../state/hooks";
import { Button } from "./controls";
import s from "./ModelList.module.css";

const SPEED_LABEL: Record<Speed, string> = {
  fastest: "Fastest",
  balanced: "Moderate",
  slow: "Slow on CPU",
};

interface Props {
  /** Only show these models (e.g. the recommended one during setup). */
  filter?: (m: ModelInfo) => boolean;
}

export function ModelList({ filter }: Props) {
  const { snapshot, updateSettings } = useEcho();
  const { models, progress, errors, download, remove, cancel } = useModels();
  const activeId = snapshot.settings.modelId;
  const engine = snapshot.engine;
  const visible = filter ? models.filter(filter) : models;

  return (
    <div className={s.list}>
      {visible.map((m) => {
        const p = progress[m.id];
        const pct = p ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : 0;
        const active = m.installed && m.id === activeId;
        const loading = active && engine.modelId === m.id && engine.state === "loading";
        return (
          <div key={m.id} className={s.model} data-active={active || undefined}>
            <div className={s.info}>
              <div className={s.titleLine}>
                <span className={s.name}>{m.name}</span>
                {m.recommended && <span className={`${s.badge} ${s.badgeAccent}`}>Recommended</span>}
                <span className={s.badge}>{m.multilingual ? "99 languages" : "English"}</span>
              </div>
              <div className={s.description}>{m.description}</div>
              <div className={s.meta}>
                <span>{formatBytes(m.sizeBytes)}</span>
                <span>~{m.ramMb >= 1000 ? `${(m.ramMb / 1000).toFixed(1)} GB` : `${m.ramMb} MB`} memory</span>
                <span>{SPEED_LABEL[m.speed]}</span>
                <AccuracyMeter value={m.accuracy} />
              </div>
              {m.downloading && (
                <div className={s.progress} aria-label={`Downloading ${pct}%`}>
                  <div className={s.progressTrack}>
                    <div className={s.progressFill} style={{ width: `${pct}%` }} />
                  </div>
                  <span className={s.progressText}>
                    {p ? `${formatBytes(p.downloaded)} of ${formatBytes(p.total)}` : "Starting…"}
                  </span>
                </div>
              )}
              {errors[m.id] && (
                <div className={s.error} role="alert">
                  {errors[m.id]}
                </div>
              )}
            </div>
            <div className={s.actions}>
              {m.downloading ? (
                <Button size="sm" variant="ghost" icon={<X size={14} />} onClick={() => void cancel(m.id)}>
                  Cancel
                </Button>
              ) : !m.installed ? (
                <Button
                  size="sm"
                  variant={m.recommended ? "primary" : "secondary"}
                  icon={<Download size={14} />}
                  onClick={() => void download(m.id)}
                >
                  Download
                </Button>
              ) : active ? (
                <span className={s.inUse}>
                  <Check size={14} /> {loading ? "Loading…" : "In use"}
                </span>
              ) : (
                <Button size="sm" onClick={() => void updateSettings({ modelId: m.id })}>
                  Use
                </Button>
              )}
              {m.installed && !m.downloading && (
                <Button
                  size="sm"
                  variant="ghost"
                  aria-label={`Remove ${m.name}`}
                  title="Remove from this PC"
                  icon={<Trash2 size={14} />}
                  onClick={() => void remove(m.id)}
                />
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}

function AccuracyMeter({ value }: { value: number }) {
  return (
    <span className={s.accuracy} aria-label={`Accuracy ${value} of 5`} title="Relative accuracy">
      Accuracy
      <span className={s.pips}>
        {[1, 2, 3, 4, 5].map((i) => (
          <span key={i} className={s.pip} data-on={i <= value || undefined} />
        ))}
      </span>
    </span>
  );
}
