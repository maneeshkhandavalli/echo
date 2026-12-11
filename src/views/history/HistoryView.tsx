import { Check, Copy, History, Search, SearchX, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Button, TextInput } from "../../components/controls";
import { EmptyState, Page } from "../../components/layout";
import { api } from "../../lib/api";
import { dayLabel, formatDuration, formatTime } from "../../lib/format";
import type { HistoryEntry } from "../../lib/types";
import { useSettings } from "../../state/EchoProvider";
import { useHistory } from "../../state/hooks";
import s from "./History.module.css";

export function HistoryView({ onOpenSettings }: { onOpenSettings: (anchor?: string) => void }) {
  const [settings] = useSettings();
  const [query, setQuery] = useState("");
  const { entries } = useHistory(query);
  const [confirmClear, setConfirmClear] = useState(false);

  useEffect(() => {
    if (!confirmClear) return;
    const t = window.setTimeout(() => setConfirmClear(false), 3000);
    return () => window.clearTimeout(t);
  }, [confirmClear]);

  const groups = useMemo(() => groupByDay(entries ?? []), [entries]);
  const hasAny = (entries?.length ?? 0) > 0 || query !== "";

  const clearAll = async () => {
    if (!confirmClear) {
      setConfirmClear(true);
      return;
    }
    setConfirmClear(false);
    await api.clearHistory();
  };

  return (
    <Page
      title="History"
      subtitle={
        settings.historyEnabled
          ? settings.historyRetentionDays
            ? `Stored on this PC for ${settings.historyRetentionDays} days. Audio is never saved.`
            : "Stored on this PC until you delete it. Audio is never saved."
          : "History is turned off. New dictations are not saved."
      }
      actions={
        hasAny && (
          <Button variant="danger" size="sm" icon={<Trash2 size={13} />} onClick={() => void clearAll()}>
            {confirmClear ? "Click again to clear all" : "Clear all"}
          </Button>
        )
      }
    >
      {hasAny && (
        <div className={s.search}>
          <Search size={14} className={s.searchIcon} />
          <TextInput
            className={s.searchInput}
            placeholder="Search dictations"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label="Search history"
          />
        </div>
      )}

      {entries === null ? null : entries.length === 0 ? (
        query ? (
          <EmptyState icon={<SearchX size={18} />} title="No matches" body={`Nothing in your history contains “${query}”.`} />
        ) : (
          <EmptyState
            icon={<History size={18} />}
            title={settings.historyEnabled ? "No dictations yet" : "History is off"}
            body={
              settings.historyEnabled
                ? "Dictations you make anywhere on your PC will appear here, so you can find and copy them later."
                : "Turn history on to keep a searchable record of your dictations on this PC."
            }
            action={
              !settings.historyEnabled && (
                <Button size="sm" onClick={() => onOpenSettings("privacy")}>
                  Privacy settings
                </Button>
              )
            }
          />
        )
      ) : (
        groups.map(([day, items]) => (
          <section key={day} className={s.group} aria-label={day}>
            <h2 className={s.day}>{day}</h2>
            <ul className={s.list}>
              {items.map((e) => (
                <HistoryItem key={e.id} entry={e} />
              ))}
            </ul>
          </section>
        ))
      )}
    </Page>
  );
}

function groupByDay(entries: HistoryEntry[]): [string, HistoryEntry[]][] {
  const groups = new Map<string, HistoryEntry[]>();
  for (const e of entries) {
    const label = dayLabel(e.createdAt);
    const list = groups.get(label);
    if (list) list.push(e);
    else groups.set(label, [e]);
  }
  return [...groups.entries()];
}

function HistoryItem({ entry }: { entry: HistoryEntry }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    await api.copyText(entry.text);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1400);
  };
  return (
    <li className={s.item}>
      <time className={s.time} dateTime={new Date(entry.createdAt).toISOString()}>
        {formatTime(entry.createdAt)}
      </time>
      <div className={s.body}>
        <p className={`${s.text} selectable`}>{entry.text}</p>
        <div className={s.meta}>
          {formatDuration(entry.durationMs)}
          {!entry.inserted && <span className={s.flag}>Not inserted</span>}
        </div>
      </div>
      <div className={s.actions}>
        <Button
          size="sm"
          variant="ghost"
          aria-label="Copy"
          title="Copy"
          icon={copied ? <Check size={14} /> : <Copy size={14} />}
          onClick={() => void copy()}
        />
        <Button
          size="sm"
          variant="ghost"
          aria-label="Delete"
          title="Delete"
          icon={<Trash2 size={14} />}
          onClick={() => void api.deleteHistoryEntry(entry.id)}
        />
      </div>
    </li>
  );
}
