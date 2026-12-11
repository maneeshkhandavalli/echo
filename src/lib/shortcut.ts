// Converts between browser keyboard events and the accelerator strings the
// backend's global-shortcut parser understands (e.g. "Ctrl+Shift+Space").

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
  "OSLeft",
  "OSRight",
]);

/** Keys that may be used without a modifier because nothing else uses them. */
const STANDALONE_KEYS = new Set(["Pause", "ScrollLock", ...Array.from({ length: 12 }, (_, i) => `F${i + 13}`)]);

export interface KeyLike {
  code: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  if (/^Numpad[0-9]$/.test(code)) return code;
  const named: Record<string, string> = {
    Space: "Space",
    Enter: "Enter",
    Tab: "Tab",
    Backquote: "Backquote",
    Minus: "Minus",
    Equal: "Equal",
    BracketLeft: "BracketLeft",
    BracketRight: "BracketRight",
    Backslash: "Backslash",
    Semicolon: "Semicolon",
    Quote: "Quote",
    Comma: "Comma",
    Period: "Period",
    Slash: "Slash",
    Insert: "Insert",
    Delete: "Delete",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
    Pause: "Pause",
    ScrollLock: "ScrollLock",
  };
  return named[code] ?? null;
}

export type CaptureResult =
  | { kind: "pending" }
  | { kind: "invalid"; reason: string }
  | { kind: "shortcut"; value: string };

/** Interprets a keydown during shortcut recording. */
export function captureShortcut(e: KeyLike): CaptureResult {
  if (MODIFIER_CODES.has(e.code)) return { kind: "pending" };
  const key = keyName(e.code);
  if (!key) return { kind: "invalid", reason: "That key can't be used in a shortcut." };

  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");

  if (mods.length === 0 && !STANDALONE_KEYS.has(key)) {
    return { kind: "invalid", reason: "Add a modifier such as Ctrl, Alt or Shift." };
  }
  if (mods.length === 1 && mods[0] === "Shift" && /^[A-Z0-9]$/.test(key)) {
    return { kind: "invalid", reason: "Shift plus a letter would block typing capitals." };
  }
  return { kind: "shortcut", value: [...mods, key].join("+") };
}

const DISPLAY: Record<string, string> = {
  super: "Win",
  meta: "Win",
  cmd: "Win",
  command: "Win",
  control: "Ctrl",
  ctrl: "Ctrl",
  option: "Alt",
  alt: "Alt",
  shift: "Shift",
  up: "↑",
  down: "↓",
  left: "←",
  right: "→",
  backquote: "`",
  minus: "-",
  equal: "=",
  bracketleft: "[",
  bracketright: "]",
  backslash: "\\",
  semicolon: ";",
  quote: "'",
  comma: ",",
  period: ".",
  slash: "/",
  pageup: "Page Up",
  pagedown: "Page Down",
  scrolllock: "Scroll Lock",
};

/** Splits an accelerator into human-readable key labels. */
export function shortcutKeys(accelerator: string): string[] {
  return accelerator
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const mapped = DISPLAY[part.toLowerCase()];
      if (mapped) return mapped;
      if (/^key[a-z]$/i.test(part)) return part.slice(3).toUpperCase();
      if (/^digit[0-9]$/i.test(part)) return part.slice(5);
      if (part.length === 1) return part.toUpperCase();
      return part.charAt(0).toUpperCase() + part.slice(1);
    });
}
