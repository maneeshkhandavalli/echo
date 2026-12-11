import { useEffect } from "react";
import { Page } from "../../components/layout";
import { useEcho } from "../../state/EchoProvider";
import { DictationSection, MicrophoneSection } from "./DictationSections";
import { GeneralSection, PrivacySection } from "./GeneralSections";
import { ModelSection } from "./ModelSection";
import { InsertionSection, TextSection, VocabularySection } from "./TextSections";

export function SettingsView({ anchor }: { anchor: string | null }) {
  const { snapshot } = useEcho();

  useEffect(() => {
    if (anchor) document.getElementById(anchor)?.scrollIntoView({ block: "start" });
  }, [anchor]);

  return (
    <Page title="Settings" subtitle={`Echo ${snapshot.version} · All settings are stored on this PC.`}>
      <DictationSection />
      <MicrophoneSection />
      <ModelSection />
      <VocabularySection />
      <TextSection />
      <InsertionSection />
      <GeneralSection />
      <PrivacySection />
    </Page>
  );
}
