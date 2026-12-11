import { describe, expect, it } from "vitest";
import { captureShortcut, shortcutKeys, type KeyLike } from "./shortcut";

const key = (code: string, mods: Partial<KeyLike> = {}): KeyLike => ({
  code,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  metaKey: false,
  ...mods,
});

describe("captureShortcut", () => {
  it("builds accelerators in backend format", () => {
    expect(captureShortcut(key("Space", { ctrlKey: true, shiftKey: true }))).toEqual({
      kind: "shortcut",
      value: "Ctrl+Shift+Space",
    });
    expect(captureShortcut(key("KeyD", { altKey: true, metaKey: true }))).toEqual({
      kind: "shortcut",
      value: "Alt+Super+D",
    });
    expect(captureShortcut(key("ArrowUp", { ctrlKey: true }))).toEqual({ kind: "shortcut", value: "Ctrl+Up" });
  });

  it("waits while only modifiers are held", () => {
    expect(captureShortcut(key("ControlLeft", { ctrlKey: true }))).toEqual({ kind: "pending" });
  });

  it("rejects shortcuts that would break normal typing", () => {
    expect(captureShortcut(key("KeyA")).kind).toBe("invalid");
    expect(captureShortcut(key("Space")).kind).toBe("invalid");
    expect(captureShortcut(key("KeyA", { shiftKey: true })).kind).toBe("invalid");
  });

  it("allows otherwise-unused keys on their own", () => {
    expect(captureShortcut(key("F13"))).toEqual({ kind: "shortcut", value: "F13" });
    expect(captureShortcut(key("Pause"))).toEqual({ kind: "shortcut", value: "Pause" });
  });
});

describe("shortcutKeys", () => {
  it("renders readable labels", () => {
    expect(shortcutKeys("Ctrl+Shift+Space")).toEqual(["Ctrl", "Shift", "Space"]);
    expect(shortcutKeys("super+alt+KeyD")).toEqual(["Win", "Alt", "D"]);
    expect(shortcutKeys("Ctrl+Period")).toEqual(["Ctrl", "."]);
  });
});
