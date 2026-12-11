import { useState } from "react";
import { Button, Segmented, Select, Switch } from "../../components/controls";
import { Row, Section } from "../../components/layout";
import { api } from "../../lib/api";
import type { ThemePreference } from "../../lib/types";
import { useEcho } from "../../state/EchoProvider";
import s from "./Settings.module.css";

export function GeneralSection() {
  const { snapshot, updateSettings } = useEcho();
  const [startupError, setStartupError] = useState<string | null>(null);
  const { settings } = snapshot;
  return (
    <Section id="general" title="General">
      <Row label="Start with Windows" description="Echo starts quietly in the tray when you sign in." error={startupError}>
        <Switch
          label="Start with Windows"
          checked={settings.launchAtStartup}
          onChange={async (launchAtStartup) => setStartupError(await updateSettings({ launchAtStartup }))}
        />
      </Row>
      <Row label="Appearance">
        <Segmented<ThemePreference>
          label="Theme"
          value={settings.theme}
          onChange={(theme) => void updateSettings({ theme })}
          options={[
            { value: "system", label: "System" },
            { value: "light", label: "Light" },
            { value: "dark", label: "Dark" },
          ]}
        />
      </Row>
    </Section>
  );
}

const RETENTION: { value: string; label: string }[] = [
  { value: "1", label: "1 day" },
  { value: "7", label: "7 days" },
  { value: "30", label: "30 days" },
  { value: "90", label: "90 days" },
  { value: "forever", label: "Until I delete it" },
];

export function PrivacySection() {
  const { snapshot, updateSettings } = useEcho();
  const { settings } = snapshot;
  const [cleared, setCleared] = useState(false);

  return (
    <Section
      id="privacy"
      title="Privacy"
      description="Audio is processed in memory and never saved or sent anywhere. Echo has no accounts, analytics or telemetry."
    >
      <Row label="Keep history" description="Save dictated text on this PC so you can search and copy it later.">
        <Switch
          label="Keep history"
          checked={settings.historyEnabled}
          onChange={(historyEnabled) => void updateSettings({ historyEnabled })}
        />
      </Row>
      {settings.historyEnabled && (
        <Row label="Delete history after">
          <Select
            label="History retention"
            value={settings.historyRetentionDays ? String(settings.historyRetentionDays) : "forever"}
            options={RETENTION}
            onChange={(v) => void updateSettings({ historyRetentionDays: v === "forever" ? null : Number(v) })}
          />
        </Row>
      )}
      <Row label="Clear history" description="Permanently delete all saved dictations.">
        <Button
          variant="danger"
          size="sm"
          onClick={async () => {
            await api.clearHistory();
            setCleared(true);
            window.setTimeout(() => setCleared(false), 2000);
          }}
        >
          {cleared ? "Cleared" : "Clear history"}
        </Button>
      </Row>
      <Row
        label="Network access"
        description="Only when you download a model (huggingface.co). Dictation works fully offline."
      />
      <Row label="Data location" description={<span className={`${s.path} selectable`}>{snapshot.dataDir}</span>} />
    </Section>
  );
}
