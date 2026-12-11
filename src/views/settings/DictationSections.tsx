import { RefreshCw } from "lucide-react";
import { useCallback } from "react";
import { Button, Segmented, Select, Switch } from "../../components/controls";
import { Row, Section } from "../../components/layout";
import type { RecordingMode } from "../../lib/types";
import { useSettings } from "../../state/EchoProvider";
import { useMicrophones } from "../../state/hooks";
import { ShortcutRecorder } from "./ShortcutRecorder";

export function DictationSection() {
  const [settings, update] = useSettings();
  const setHotkey = useCallback((hotkey: string) => update({ hotkey }), [update]);

  return (
    <Section id="dictation" title="Dictation">
      <Row
        label="Shortcut"
        description="Works in every app. Echo only listens while you use it."
      >
        <ShortcutRecorder value={settings.hotkey} onChange={setHotkey} />
      </Row>
      <Row
        label="Recording mode"
        description={
          settings.mode === "pushToTalk"
            ? "Hold the shortcut while speaking; release to insert. Quick taps are ignored."
            : "Press once to start and again to stop. Press Esc to cancel."
        }
      >
        <Segmented<RecordingMode>
          label="Recording mode"
          value={settings.mode}
          onChange={(mode) => void update({ mode })}
          options={[
            { value: "pushToTalk", label: "Push to talk" },
            { value: "toggle", label: "Toggle" },
          ]}
        />
      </Row>
      <Row label="Sounds" description="Soft cues when recording starts and stops.">
        <Switch label="Sounds" checked={settings.sounds} onChange={(sounds) => void update({ sounds })} />
      </Row>
      <Row label="Floating indicator" description="Shows recording state near the bottom of the screen.">
        <Switch
          label="Floating indicator"
          checked={settings.showIndicator}
          onChange={(showIndicator) => void update({ showIndicator })}
        />
      </Row>
    </Section>
  );
}

const DEFAULT_MIC = "__default__";

export function MicrophoneSection() {
  const [settings, update] = useSettings();
  const { devices, error, reload } = useMicrophones();
  const selected = settings.microphone ?? DEFAULT_MIC;
  const defaultName = devices?.find((d) => d.isDefault)?.name;
  const missing = settings.microphone && devices && !devices.some((d) => d.name === settings.microphone);

  const options = [
    { value: DEFAULT_MIC, label: defaultName ? `System default (${defaultName})` : "System default" },
    ...(devices ?? []).map((d) => ({ value: d.name, label: d.name })),
    ...(missing && settings.microphone ? [{ value: settings.microphone, label: `${settings.microphone} (disconnected)` }] : []),
  ];

  return (
    <Section id="microphone" title="Microphone">
      <Row
        label="Input device"
        description="The microphone turns on only while you dictate."
        error={error ?? (missing ? "This microphone is not connected. Echo will report an error until it is." : null)}
      >
        <Select
          label="Microphone"
          value={selected}
          options={options}
          onChange={(v) => void update({ microphone: v === DEFAULT_MIC ? null : v })}
        />
        <Button variant="ghost" aria-label="Refresh devices" title="Refresh devices" icon={<RefreshCw size={14} />} onClick={reload} />
      </Row>
    </Section>
  );
}
