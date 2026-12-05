import assert from "node:assert/strict";
import { test } from "node:test";

import { keyNames, matches, pressOf, shortcuts } from "../src/lib/shortcuts.ts";

const press = (key: string, extra: Partial<KeyboardEvent> = {}) => ({
  key,
  code: "",
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  ...extra,
});

test("keys read Ctrl elsewhere and ⌘ on a Mac", () => {
  assert.deepEqual(keyNames("Mod-Alt-n", false), ["Ctrl", "Alt", "N"]);
  assert.deepEqual(keyNames("Mod-Shift-z", true), ["⌘", "⇧", "Z"]);
  assert.deepEqual(keyNames("Escape Tab", false), ["Esc", "Tab"]);
});

test("a shortcut takes its modifiers and no others", () => {
  assert.ok(matches(press("n", { ctrlKey: true, altKey: true }), "Mod-Alt-n", false));
  assert.ok(!matches(press("n", { ctrlKey: true }), "Mod-Alt-n", false));
  assert.ok(!matches(press("n", { ctrlKey: true, altKey: true, shiftKey: true }), "Mod-Alt-n", false));
  assert.ok(!matches(press("k", { metaKey: true }), "Mod-k", false));
  assert.ok(matches(press("k", { metaKey: true }), "Mod-k", true));
  assert.ok(!matches(press("k", { ctrlKey: true }), "Mod-k", true));
  assert.ok(matches(press("K", { ctrlKey: true }), "Mod-k", false), "Caps Lock");
});

test("a sign is the same with or without Shift", () => {
  assert.ok(matches(press("?", { shiftKey: true }), "?", false));
  assert.ok(matches(press("?"), "?", false));
  assert.ok(!matches(press("?", { ctrlKey: true }), "?", false));
});

test("⌥ on a Mac falls back to the key's place, AltGr on Windows does not", () => {
  assert.ok(matches(press("˜", { metaKey: true, altKey: true, code: "KeyN" }), "Mod-Alt-n", true));
  assert.ok(!matches(press("€", { ctrlKey: true, altKey: true, code: "KeyE" }), "Mod-Alt-e", false));
});

test("every shortcut has its own keys", () => {
  const all = shortcuts.flatMap((group) => group.items.flatMap((item) => item.keys));
  assert.equal(new Set(all).size, all.length);
});

test("a plugin's key press is written one way, and only with modifiers matches reads", () => {
  assert.equal(pressOf("Shift-Mod-Y"), "Mod-Shift-y");
  assert.equal(pressOf("Alt-Mod-n"), "Mod-Alt-n");
  assert.equal(pressOf("?"), "?");
  for (const keys of ["Ctrl-k", "Cmd-k", "Mod-Mod-k", "Mod-", "", "Mod-k j"]) {
    assert.equal(pressOf(keys), null, keys);
  }
});
