// The keyboard shortcuts (step 80): one list for the key handlers of the shell and the screen
// that shows them. Keys follow ProseMirror's notation: `Mod` is Ctrl, or ⌘ on a Mac.
// Kept free of imports beyond types, so `node --test` reads it.

import type { Key } from "./i18n";

/** What a shortcut of the shell does. The editor's own are only shown: Tiptap handles them. */
export type Action = "search" | "newPage" | "sidebar" | "editor" | "settings" | "help";

export interface Shortcut {
  /** One way to press it, or several, as `Mod-Shift-z` and `Mod-y`. A space separates keys
   * pressed one after the other. */
  keys: string[];
  does: Key;
  action?: Action;
}

export const shortcuts: { name: Key; items: Shortcut[] }[] = [
  {
    name: "shortcuts.everywhere",
    items: [
      { keys: ["Mod-k"], does: "shortcuts.search", action: "search" },
      { keys: ["Mod-Alt-n"], does: "shortcuts.newPage", action: "newPage" },
      { keys: ["Mod-Alt-b"], does: "shortcuts.sidebar", action: "sidebar" },
      { keys: ["Mod-Alt-e"], does: "shortcuts.editor", action: "editor" },
      { keys: ["Mod-Alt-s"], does: "shortcuts.settings", action: "settings" },
      { keys: ["?"], does: "shortcuts.help", action: "help" },
    ],
  },
  {
    name: "shortcuts.inEditor",
    items: [
      { keys: ["/"], does: "shortcuts.slash" },
      { keys: ["Mod-b"], does: "shortcuts.bold" },
      { keys: ["Mod-i"], does: "shortcuts.italic" },
      { keys: ["Mod-u"], does: "shortcuts.underline" },
      { keys: ["Mod-Shift-s"], does: "shortcuts.strike" },
      { keys: ["Mod-e"], does: "shortcuts.code" },
      { keys: ["Mod-Alt-0"], does: "shortcuts.paragraph" },
      { keys: ["Mod-Alt-1…6"], does: "shortcuts.heading" },
      { keys: ["Mod-Shift-8"], does: "shortcuts.bulletList" },
      { keys: ["Mod-Shift-7"], does: "shortcuts.orderedList" },
      { keys: ["Mod-Shift-9"], does: "shortcuts.taskList" },
      { keys: ["Mod-Shift-b"], does: "shortcuts.quote" },
      { keys: ["Mod-Alt-c"], does: "shortcuts.codeBlock" },
      { keys: ["Shift-Enter"], does: "shortcuts.lineBreak" },
      { keys: ["Mod-z"], does: "shortcuts.undo" },
      { keys: ["Mod-Shift-z", "Mod-y"], does: "shortcuts.redo" },
      { keys: ["Tab"], does: "shortcuts.indent" },
      { keys: ["Shift-Tab"], does: "shortcuts.outdent" },
      { keys: ["Escape Tab"], does: "shortcuts.leaveCode" }, // i18n-ignore: keys
    ],
  },
];

export const isMac = (platform: string) => /Mac|iPhone|iPad|iPod/.test(platform);

const MAC: Record<string, string> = { Mod: "⌘", Alt: "⌥", Shift: "⇧", Escape: "Esc" };
const OTHER: Record<string, string> = { Mod: "Ctrl", Escape: "Esc" };

/** The keys of one way to press a shortcut, as written on the keyboard. */
export function keyNames(keys: string, mac: boolean): string[] {
  const names = mac ? MAC : OTHER;
  return keys
    .split(" ")
    .flatMap((step) => step.split("-"))
    .map((key) => names[key] ?? (key.length === 1 ? key.toUpperCase() : key));
}

type Press = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;

/** Whether a key press is this single key with its modifiers, and no others. */
export function matches(event: Press, keys: string, mac: boolean): boolean {
  const parts = keys.split("-");
  const key = parts.pop()!;
  const has = (name: string) => parts.includes(name);
  const mod = mac ? event.metaKey : event.ctrlKey;
  const other = mac ? event.ctrlKey : event.metaKey;
  if (mod !== has("Mod") || other || event.altKey !== has("Alt")) return false;
  // A typed sign like `?` takes Shift on some layouts and not on others.
  const letter = /^[a-z0-9]$/.test(key);
  if (letter && event.shiftKey !== has("Shift")) return false;
  if (event.key.toLowerCase() === key) return true;
  // ⌥ turns a letter into another sign on a Mac. Ctrl Alt is AltGr on Windows, where the sign
  // is what was typed, so only a Mac falls back to the place of the key.
  return mac && letter && event.code === (/\d/.test(key) ? `Digit${key}` : `Key${key.toUpperCase()}`);
}

/** Whether the key press lands where text is typed: there, a key without Ctrl or ⌘ types it. */
export function inText(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
}

const MODIFIERS = ["Mod", "Alt", "Shift"];

/**
 * One key press written one way: modifiers in a fixed order, the key lowercased as `matches`
 * reads it. `null` for what `matches` cannot read, such as `Ctrl` or two presses.
 */
export function pressOf(keys: string): string | null {
  const parts = keys.split("-");
  const key = parts.pop()?.toLowerCase();
  if (!key || /\s/.test(key) || new Set(parts).size !== parts.length) return null;
  if (parts.some((part) => !MODIFIERS.includes(part))) return null;
  return [...MODIFIERS.filter((name) => parts.includes(name)), key].join("-");
}
