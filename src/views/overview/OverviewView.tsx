import { ArrowRight, Copy, Keyboard, Mic, Sparkles } from "lucide-react";
import { useState } from "react";
import { Keys } from "../../components/controls";
import { Page } from "../../components/layout";
import { ModelList } from "../../components/ModelList";
import { api } from "../../lib/api";
import { relativeTime } from "../../lib/format";
import { useEcho } from "../../state/EchoProvider";
import { useHistory, useModels } from "../../state/hooks";
import { DictationHero } from "./DictationHero";
import s from "./Overview.module.css";

interface Props {
  onOpenSettings: (anchor?: string) => void;
  onOpenHistory: () => void;
}

export function OverviewView({ onOpenSettings, onOpenHistory }: Props) {
  const { snapshot } = useEcho();
  const { models } = useModels();
  const { settings, engine } = snapshot;
  const hasModel = models.some((m) => m.installed);
  const activeModel = models.find((m) => m.id === settings.modelId);

  return (
    <Page title="Overview" subtitle="Dictate into any app. Everything stays on this PC.">
      {snapshot.hotkeyError && (
        <div className={s.alert} role="alert">
          {snapshot.hotkeyError}{" "}
          <button type="button" className={s.link} onClick={() => onOpenSettings("dictation")}>
            Choose another shortcut
          </button>
        </div>
      )}

      {models.length > 0 && !hasModel ? (
        <section className={s.setup} aria-label="Set up">
          <div className={s.setupHeader}>
            <div className={s.setupIcon}>
              <Sparkles size={18} />
            </div>
            <div>
              <h2 className={s.setupTitle}>Download a speech model to get started</h2>
              <p className={s.setupBody}>
                Speech recognition runs entirely on this PC. Downloading a model is the only time Echo uses the
                network, and every file is verified before use.
              </p>
            </div>
          </div>
          <div className={s.setupModels}>
            <ModelList filter={(m) => m.recommended} />
          </div>
          <button type="button" className={s.link} onClick={() => onOpenSettings("models")}>
            See all models <ArrowRight size={13} />
          </button>
        </section>
      ) : (
        <DictationHero />
      )}

      <div className={s.tiles}>
        <Tile
          icon={<Keyboard size={15} />}
          label="Shortcut"
          onClick={() => onOpenSettings("dictation")}
          value={<Keys accelerator={settings.hotkey} />}
          detail={settings.mode === "pushToTalk" ? "Hold to talk" : "Press to start and stop"}
        />
        <Tile
          icon={<Mic size={15} />}
          label="Microphone"
          onClick={() => onOpenSettings("microphone")}
          value={settings.microphone ?? "System default"}
          detail="Only active while recording"
        />
        <Tile
          icon={<Sparkles size={15} />}
          label="Model"
          onClick={() => onOpenSettings("models")}
          value={activeModel?.installed ? activeModel.name : "None"}
          detail={engine.backend ? `${engine.backend.device} · ${engine.backend.detail}` : engineLabel(engine.state)}
        />
      </div>

      {settings.historyEnabled && <RecentDictations onOpenHistory={onOpenHistory} />}
    </Page>
  );
}

function engineLabel(state: string): string {
  return state === "loading" ? "Loading…" : state === "failed" ? "Failed to load" : "Not loaded";
}

function Tile({ icon, label, value, detail, onClick }: {
  icon: React.ReactNode;
  label: string;
  value: React.ReactNode;
  detail: string;
  onClick: () => void;
}) {
  return (
    <button type="button" className={s.tile} onClick={onClick}>
      <span className={s.tileLabel}>
        {icon}
        {label}
      </span>
      <span className={s.tileValue}>{value}</span>
      <span className={s.tileDetail}>{detail}</span>
    </button>
  );
}

function RecentDictations({ onOpenHistory }: { onOpenHistory: () => void }) {
  const { entries } = useHistory("", 5);
  const [copied, setCopied] = useState<number | null>(null);
  if (!entries || entries.length === 0) return null;

  const copy = async (id: number, text: string) => {
    await api.copyText(text);
    setCopied(id);
    window.setTimeout(() => setCopied((c) => (c === id ? null : c)), 1400);
  };

  return (
    <section className={s.recent} aria-label="Recent dictations">
      <header className={s.recentHeader}>
        <h2 className={s.recentTitle}>Recent</h2>
        <button type="button" className={s.link} onClick={onOpenHistory}>
          View all <ArrowRight size={13} />
        </button>
      </header>
      <ul className={s.recentList}>
        {entries.map((e) => (
          <li key={e.id} className={s.recentItem}>
            <p className={`${s.recentText} selectable`}>{e.text}</p>
            <span className={s.recentTime}>{relativeTime(e.createdAt)}</span>
            <button
              type="button"
              className={s.recentCopy}
              aria-label="Copy"
              title="Copy"
              onClick={() => void copy(e.id, e.text)}
            >
              {copied === e.id ? "Copied" : <Copy size={13} />}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
