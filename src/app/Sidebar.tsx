import { AudioLines, History, Settings2 } from "lucide-react";
import type { ReactNode } from "react";
import { useEcho } from "../state/EchoProvider";
import { describeReadiness } from "./readiness";
import s from "./App.module.css";

export type ViewId = "overview" | "history" | "settings";

const NAV: { id: ViewId; label: string; icon: ReactNode }[] = [
  { id: "overview", label: "Overview", icon: <AudioLines size={16} /> },
  { id: "history", label: "History", icon: <History size={16} /> },
  { id: "settings", label: "Settings", icon: <Settings2 size={16} /> },
];

export function BrandMark({ className }: { className?: string }) {
  const bars = [
    { x: 23, h: 22 },
    { x: 36.5, h: 40 },
    { x: 50, h: 58 },
    { x: 63.5, h: 40 },
    { x: 77, h: 22 },
  ];
  return (
    <svg viewBox="0 0 100 100" className={className} aria-hidden>
      <defs>
        <linearGradient id="brand-bg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#7C6CFF" />
          <stop offset="1" stopColor="#4B3BD6" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="96" height="96" rx="24" fill="url(#brand-bg)" />
      {bars.map(({ x, h }) => (
        <rect key={x} x={x - 4.5} y={50 - h / 2} width={9} height={h} rx={4.5} fill="#fff" />
      ))}
    </svg>
  );
}

export function Sidebar({ view, onNavigate }: { view: ViewId; onNavigate: (v: ViewId) => void }) {
  const { snapshot } = useEcho();
  const readiness = describeReadiness(snapshot);
  const dotClass = {
    ready: s.dotReady,
    busy: s.dotBusy,
    live: s.dotLive,
    off: s.dotOff,
  }[readiness.tone];

  return (
    <aside className={s.sidebar}>
      <div className={s.brand}>
        <BrandMark className={s.brandMark} />
        Echo
      </div>
      <nav className={s.nav} aria-label="Main">
        {NAV.map((item) => (
          <button
            key={item.id}
            type="button"
            className={s.navItem}
            aria-current={view === item.id ? "page" : undefined}
            onClick={() => onNavigate(item.id)}
          >
            {item.icon}
            {item.label}
          </button>
        ))}
      </nav>
      <div className={s.sidebarFooter} aria-live="polite">
        <div className={s.engineStatus}>
          <span className={`${s.dot} ${dotClass}`} />
          {readiness.label}
        </div>
        {readiness.detail && <div className={s.engineDetail}>{readiness.detail}</div>}
      </div>
    </aside>
  );
}
