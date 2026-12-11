import { Select, Switch } from "../../components/controls";
import { Row, Section } from "../../components/layout";
import { ModelList } from "../../components/ModelList";
import { useEcho } from "../../state/EchoProvider";
import { useModels } from "../../state/hooks";
import s from "./Settings.module.css";

// Whisper supports ~99 languages; these are the ones most people need, with
// auto-detection for everything else.
const LANGUAGES: [string, string][] = [
  ["auto", "Detect automatically"],
  ["en", "English"],
  ["es", "Spanish"],
  ["fr", "French"],
  ["de", "German"],
  ["it", "Italian"],
  ["pt", "Portuguese"],
  ["nl", "Dutch"],
  ["pl", "Polish"],
  ["sv", "Swedish"],
  ["tr", "Turkish"],
  ["ru", "Russian"],
  ["uk", "Ukrainian"],
  ["hi", "Hindi"],
  ["te", "Telugu"],
  ["ta", "Tamil"],
  ["ar", "Arabic"],
  ["zh", "Chinese"],
  ["ja", "Japanese"],
  ["ko", "Korean"],
  ["vi", "Vietnamese"],
  ["id", "Indonesian"],
];

export function ModelSection() {
  const { snapshot, updateSettings } = useEcho();
  const { settings, engine } = snapshot;
  const { models } = useModels();
  const active = models.find((m) => m.id === settings.modelId);
  const multilingual = active?.multilingual ?? false;

  return (
    <Section
      id="models"
      title="Speech recognition"
      description={
        <>
          Models run locally with whisper.cpp
          {engine.backend ? ` on your ${engine.backend.device} (${engine.backend.detail})` : ""}. Downloads come from
          Hugging Face and are verified with SHA-256.
        </>
      }
    >
      <ModelList />
      <Row
        label="Language"
        description={
          multilingual
            ? "Choosing your language is faster and more accurate than detection."
            : "The selected model understands English only. Choose a multilingual model for other languages."
        }
      >
        {multilingual ? (
          <Select
            label="Language"
            value={settings.language}
            options={LANGUAGES.map(([value, label]) => ({ value, label }))}
            onChange={(language) => void updateSettings({ language })}
          />
        ) : (
          <span className={s.staticValue}>English</span>
        )}
      </Row>
      <Row label="High accuracy decoding" description="Beam search. Slightly more accurate, noticeably slower.">
        <Switch
          label="High accuracy decoding"
          checked={settings.highAccuracy}
          onChange={(highAccuracy) => void updateSettings({ highAccuracy })}
        />
      </Row>
    </Section>
  );
}
