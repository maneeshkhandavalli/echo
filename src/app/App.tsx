import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { useEcho } from "../state/EchoProvider";
import { useThemeEffect } from "../state/hooks";
import { HistoryView } from "../views/history/HistoryView";
import { OverviewView } from "../views/overview/OverviewView";
import { SettingsView } from "../views/settings/SettingsView";
import s from "./App.module.css";
import { Sidebar, type ViewId } from "./Sidebar";

export function App() {
  const { snapshot } = useEcho();
  const [view, setView] = useState<ViewId>("overview");
  const [settingsAnchor, setSettingsAnchor] = useState<string | null>(null);
  useThemeEffect(snapshot.settings.theme);

  // Reveal the window only after the first render, so it never flashes blank.
  useEffect(() => {
    // Not requestAnimationFrame: WebView2 pauses it while the window is hidden.
    const id = setTimeout(() => void api.frontendReady(), 0);
    return () => clearTimeout(id);
  }, []);

  const openSettings = (anchor?: string) => {
    setSettingsAnchor(anchor ?? null);
    setView("settings");
  };

  return (
    <div className={s.shell}>
      <Sidebar view={view} onNavigate={setView} />
      <main className={s.content}>
        {view === "overview" && <OverviewView onOpenSettings={openSettings} onOpenHistory={() => setView("history")} />}
        {view === "history" && <HistoryView onOpenSettings={openSettings} />}
        {view === "settings" && <SettingsView anchor={settingsAnchor} />}
      </main>
    </div>
  );
}
