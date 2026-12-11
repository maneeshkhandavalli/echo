import { X } from "lucide-react";
import { useState } from "react";
import s from "./Settings.module.css";

interface Props {
  values: string[];
  onChange: (values: string[]) => void;
  placeholder: string;
  label: string;
}

/** Free-form term list: type and press Enter or comma; Backspace removes the last. */
export function TagEditor({ values, onChange, placeholder, label }: Props) {
  const [draft, setDraft] = useState("");

  const commit = (raw: string) => {
    const terms = raw
      .split(",")
      .map((t) => t.trim())
      .filter(Boolean)
      .filter((t) => !values.some((v) => v.toLowerCase() === t.toLowerCase()));
    if (terms.length) onChange([...values, ...terms]);
    setDraft("");
  };

  return (
    <div className={s.tags} onClick={(e) => (e.currentTarget.querySelector("input") as HTMLInputElement | null)?.focus()}>
      {values.map((v) => (
        <span key={v} className={s.tag}>
          {v}
          <button
            type="button"
            className={s.tagRemove}
            aria-label={`Remove ${v}`}
            onClick={() => onChange(values.filter((x) => x !== v))}
          >
            <X size={11} />
          </button>
        </span>
      ))}
      <input
        className={s.tagInput}
        value={draft}
        placeholder={values.length ? "" : placeholder}
        aria-label={label}
        spellCheck={false}
        onChange={(e) => {
          const v = e.target.value;
          if (v.endsWith(",")) commit(v);
          else setDraft(v);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            commit(draft);
          } else if (e.key === "Backspace" && draft === "" && values.length) {
            onChange(values.slice(0, -1));
          }
        }}
        onBlur={() => draft && commit(draft)}
      />
    </div>
  );
}
