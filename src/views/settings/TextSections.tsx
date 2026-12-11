import { Plus, X } from "lucide-react";
import { useState } from "react";
import { Button, Segmented, Switch, TextInput } from "../../components/controls";
import { Row, Section } from "../../components/layout";
import type { InsertionMethod, Replacement, TextSettings } from "../../lib/types";
import { useSettings } from "../../state/EchoProvider";
import s from "./Settings.module.css";
import { TagEditor } from "./TagEditor";

const SUGGESTED = ["TypeScript", "JavaScript", "React", "Rust", "Tauri", "GitHub", "API", "JSON", "SQL", "npm"];

export function VocabularySection() {
  const [settings, update] = useSettings();
  const missingSuggestions = SUGGESTED.filter(
    (t) => !settings.vocabulary.some((v) => v.toLowerCase() === t.toLowerCase()),
  );

  return (
    <Section
      id="vocabulary"
      title="Vocabulary"
      description="Names and technical terms Echo should recognize and always spell exactly as written here."
    >
      <div className={s.block}>
        <TagEditor
          label="Vocabulary terms"
          values={settings.vocabulary}
          onChange={(vocabulary) => void update({ vocabulary })}
          placeholder="Add a word and press Enter"
        />
        {missingSuggestions.length > 0 && (
          <div className={s.suggestions}>
            <span className={s.suggestionsLabel}>Suggestions</span>
            {missingSuggestions.map((t) => (
              <button
                key={t}
                type="button"
                className={s.suggestion}
                onClick={() => void update((cur) => ({ ...cur, vocabulary: [...cur.vocabulary, t] }))}
              >
                <Plus size={11} />
                {t}
              </button>
            ))}
          </div>
        )}
      </div>
      <ReplacementsEditor
        values={settings.replacements}
        onChange={(replacements) => void update({ replacements })}
      />
    </Section>
  );
}

function ReplacementsEditor({ values, onChange }: { values: Replacement[]; onChange: (v: Replacement[]) => void }) {
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const add = () => {
    if (!from.trim()) return;
    onChange([...values.filter((r) => r.from.toLowerCase() !== from.trim().toLowerCase()), { from: from.trim(), to: to.trim() }]);
    setFrom("");
    setTo("");
  };
  return (
    <div className={s.block}>
      <div className={s.blockLabel}>Replacements</div>
      <div className={s.blockDescription}>
        Swap a heard word or phrase for your own text, e.g. “tory” → “Tauri”. Whole words only.
      </div>
      {values.length > 0 && (
        <ul className={s.replacements}>
          {values.map((r) => (
            <li key={r.from} className={s.replacement}>
              <span className={s.replacementFrom}>{r.from}</span>
              <span className={s.arrow}>→</span>
              <span className={s.replacementTo}>{r.to || <em>remove</em>}</span>
              <Button
                size="sm"
                variant="ghost"
                aria-label={`Remove replacement for ${r.from}`}
                icon={<X size={13} />}
                onClick={() => onChange(values.filter((x) => x.from !== r.from))}
              />
            </li>
          ))}
        </ul>
      )}
      <form
        className={s.replacementForm}
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <TextInput placeholder="When I say…" value={from} onChange={(e) => setFrom(e.target.value)} aria-label="Heard text" />
        <span className={s.arrow}>→</span>
        <TextInput placeholder="Write…" value={to} onChange={(e) => setTo(e.target.value)} aria-label="Replacement text" />
        <Button size="sm" type="submit" disabled={!from.trim()}>
          Add
        </Button>
      </form>
    </div>
  );
}

const TEXT_OPTIONS: { key: keyof TextSettings; label: string; description: string }[] = [
  { key: "capitalizeFirst", label: "Capitalize first letter", description: "Start each dictation with a capital." },
  { key: "removeFillers", label: "Remove filler words", description: "Drop “um”, “uh” and similar hesitations." },
  {
    key: "spokenLineBreaks",
    label: "Spoken line breaks",
    description: "Say “new line” or “new paragraph” to break lines.",
  },
  {
    key: "spokenPunctuation",
    label: "Spoken punctuation",
    description: "Say “comma”, “period”, “question mark”… Punctuation is otherwise added automatically.",
  },
  {
    key: "trailingSpace",
    label: "Add space after dictation",
    description: "So consecutive dictations don't run together.",
  },
];

export function TextSection() {
  const [settings, update] = useSettings();
  return (
    <Section
      id="text"
      title="Text formatting"
      description="Simple, predictable rules. Echo never rewrites what you said."
    >
      {TEXT_OPTIONS.map((o) => (
        <Row key={o.key} label={o.label} description={o.description}>
          <Switch
            label={o.label}
            checked={settings.text[o.key]}
            onChange={(v) => void update((cur) => ({ ...cur, text: { ...cur.text, [o.key]: v } }))}
          />
        </Row>
      ))}
    </Section>
  );
}

export function InsertionSection() {
  const [settings, update] = useSettings();
  return (
    <Section
      id="insertion"
      title="Text insertion"
      description="If text can't be inserted, it is copied to the clipboard instead. Nothing is ever lost."
    >
      <Row
        label="Method"
        description={
          settings.insertion === "paste"
            ? "Pastes instantly via the clipboard. Works with almost every app, any length of text."
            : "Types character by character. Never touches the clipboard, but slower for long text."
        }
      >
        <Segmented<InsertionMethod>
          label="Insertion method"
          value={settings.insertion}
          onChange={(insertion) => void update({ insertion })}
          options={[
            { value: "paste", label: "Paste" },
            { value: "type", label: "Type" },
          ]}
        />
      </Row>
      {settings.insertion === "paste" && (
        <Row
          label="Restore clipboard"
          description="Put back what was on your clipboard after pasting. Dictations are never added to clipboard history."
        >
          <Switch
            label="Restore clipboard"
            checked={settings.restoreClipboard}
            onChange={(restoreClipboard) => void update({ restoreClipboard })}
          />
        </Row>
      )}
    </Section>
  );
}
