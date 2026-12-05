// The plugin loader and its public API (ADR 0034, step 87). A plugin is the operator's code, but
// a broken one must break neither the app nor the editor: each step it takes is caught, logged
// to the console, and the others go on.

import { api } from "./api";
import { currentLanguage, t } from "./i18n";
import { notify } from "./notice.svelte";
import { pressOf, shortcuts as appShortcuts } from "./shortcuts";

/** The plugin API this build gives. */
export const API_VERSION = 1;

/** An installed plugin, as `GET /me/plugins` lists it. */
export interface Installed {
  id: string;
  version: string;
  family: "content" | "user";
  api: number;
  name: Label;
  js: string | null;
  css: string | null;
  enabled?: boolean;
}

export interface Label {
  en: string;
  fr: string;
}

/** What `run` gets: the page open in the tab. */
export interface PluginPage {
  id: string;
  title: string;
  /** The ProseMirror JSON of the document loaded in the tab. */
  doc: unknown;
}

/** An entry of the page menu: an export when it has an `extension`, else a button. */
export interface PageAction {
  plugin: Installed;
  label: Label;
  extension?: string;
  run: (page: PluginPage) => unknown;
}

export interface PluginShortcut {
  plugin: Installed;
  keys: string;
  label: Label;
  run: (page: PluginPage) => unknown;
}

/** What the plugins loaded in this tab added, in load order. */
export const registered = $state<{ actions: PageAction[]; shortcuts: PluginShortcut[] }>({
  actions: [],
  shortcuts: [],
});

/** The ids loaded for this session, so a session read again loads nothing twice. */
const loaded = new Set<string>();
const links: HTMLLinkElement[] = [];
/** Counts sessions, so a load still running when one ends adds nothing to the next. */
let generation = 0;

export const labelOf = (label: Label) => (currentLanguage() === "fr" ? label.fr : label.en);

const isLabel = (value: unknown): value is Label =>
  typeof (value as Label | null)?.en === "string" && typeof (value as Label).fr === "string";

function need(ok: boolean, plugin: Installed, what: string) {
  if (!ok) throw new Error(`plugin ${plugin.id}: ${what}`);
}

/** The key presses every shortcut holds, the app's and the plugins', as `pressOf` writes them. */
function heldKeys() {
  const app = appShortcuts
    .flatMap((group) => group.items.flatMap((item) => item.keys))
    .flatMap((keys) => (keys.endsWith("1…6") ? [1, 2, 3, 4, 5, 6].map((n) => keys.replace("1…6", `${n}`)) : [keys]));
  return new Set([...app.map((keys) => pressOf(keys) ?? keys), ...registered.shortcuts.map((item) => item.keys)]);
}

interface Added {
  /** Until the entry function returns. */
  open: boolean;
  actions: PageAction[];
  shortcuts: PluginShortcut[];
}

/** The API object one plugin's entry function gets. What it adds counts once the entry returns. */
function apiFor(plugin: Installed, added: Added) {
  const user = (call: string) => {
    need(added.open, plugin, `${call} is for the entry function only`);
    need(plugin.family === "user", plugin, `${call} is for user plugins`);
  };
  return {
    version: API_VERSION,
    lang: currentLanguage() === "fr" ? "fr" : "en",
    block() {
      // Content plugins are loaded by the editor (step 88).
      need(false, plugin, "block is for content plugins");
    },
    export(spec: { label: Label; extension: string; run: PageAction["run"] }) {
      user("export");
      need(isLabel(spec?.label), plugin, "export needs a label { en, fr }");
      need(/^[a-z0-9]{1,10}$/i.test(String(spec.extension)), plugin, "export needs an extension");
      need(typeof spec.run === "function", plugin, "export needs run");
      added.actions.push({ plugin, label: spec.label, extension: spec.extension, run: spec.run });
    },
    button(spec: { label: Label; run: PageAction["run"] }) {
      user("button");
      need(isLabel(spec?.label), plugin, "button needs a label { en, fr }");
      need(typeof spec.run === "function", plugin, "button needs run");
      added.actions.push({ plugin, label: spec.label, run: spec.run });
    },
    shortcut(spec: { keys: string; label: Label; run: PluginShortcut["run"] }) {
      user("shortcut");
      const keys = typeof spec?.keys === "string" ? pressOf(spec.keys) : null;
      need(keys !== null, plugin, "shortcut needs one key press of Mod, Alt, Shift and a key");
      need(isLabel(spec.label), plugin, "shortcut needs a label { en, fr }");
      need(typeof spec.run === "function", plugin, "shortcut needs run");
      added.shortcuts.push({ plugin, keys: keys!, label: spec.label, run: spec.run });
    },
  };
}

/**
 * Runs one plugin's entry function, and keeps what it added only if it returned. It is not
 * awaited, so a plugin that never settles holds up no other: the API closes once it returns.
 */
async function start(plugin: Installed, module: Promise<{ default?: unknown }>, since: number) {
  const added: Added = { open: true, actions: [], shortcuts: [] };
  const failed = (error: unknown) => console.error(`plugin ${plugin.id} failed to load`, error);
  try {
    // shortcut: a module whose top-level `await` never settles holds up the plugins after it;
    // add a timeout here if one is ever seen.
    const entry = (await module).default;
    if (since !== generation) return;
    need(typeof entry === "function", plugin, "the module has no default function");
    const result = (entry as (api: unknown) => unknown)(apiFor(plugin, added));
    // An async entry that rejects later keeps what it added before returning: the commit waits
    // for no promise, so the shortcut winner does not depend on timing.
    Promise.resolve(result).catch(failed);
  } catch (error) {
    failed(error);
    return;
  } finally {
    added.open = false;
  }
  registered.actions.push(...added.actions);
  for (const shortcut of added.shortcuts) {
    // The first holder keeps it: the app, then plugins in load order.
    if (heldKeys().has(shortcut.keys)) {
      console.warn(`plugin ${plugin.id}: ${shortcut.keys} is already taken`);
    } else registered.shortcuts.push(shortcut);
  }
}

/** Adds a plugin's stylesheet after the app's, and resolves once it loaded or failed. */
function addStyles(href: string) {
  const link = document.createElement("link");
  link.rel = "stylesheet";
  link.href = href;
  links.push(link);
  return new Promise<void>((done) => {
    link.onload = link.onerror = () => done();
    document.head.append(link);
  });
}

/**
 * Loads the user plugins the person enabled, at boot and on a login. Styles are waited for, so a
 * theme shows on the first screen; scripts are not. Nothing here throws.
 */
export async function loadUserPlugins() {
  const since = generation;
  let plugins: Installed[];
  try {
    ({ plugins } = await api<{ plugins: Installed[] }>("GET", "/me/plugins"));
  } catch (error) {
    console.error("plugins could not be listed", error);
    return;
  }
  if (since !== generation) return;
  const chosen = plugins.filter((plugin) => {
    if (!plugin.enabled || loaded.has(plugin.id)) return false;
    if (plugin.api !== API_VERSION) {
      console.error(`plugin ${plugin.id} needs plugin API ${plugin.api}, this build has ${API_VERSION}`);
      return false;
    }
    loaded.add(plugin.id);
    return true;
  });
  // Every import starts at once; entry functions run in `id` order, the order of the list, so
  // the same library always gives the same shortcut winner.
  const modules = chosen.map((plugin) =>
    plugin.js ? import(/* @vite-ignore */ plugin.js) : null,
  );
  // An import that fails is caught in `start`; this keeps it from being reported unhandled.
  for (const module of modules) module?.catch(() => {});
  void (async () => {
    for (const [at, plugin] of chosen.entries()) {
      const module = modules[at];
      if (module) await start(plugin, module, since);
    }
  })();
  await Promise.all(chosen.flatMap((plugin) => (plugin.css ? [addStyles(plugin.css)] : [])));
}

/** The session ended: the next one loads its own plugins. Code already run stays in the tab. */
export function forgetPlugins() {
  generation += 1;
  loaded.clear();
  for (const link of links.splice(0)) link.remove();
  registered.actions = [];
  registered.shortcuts = [];
}

/** Runs a page menu entry or a shortcut; an export saves what it returns. */
export async function runPlugin(item: PageAction | PluginShortcut, page: PluginPage) {
  try {
    const result = await item.run(page);
    const extension = "extension" in item ? item.extension : undefined;
    if (!extension) return;
    need(typeof result === "string" || result instanceof Blob, item.plugin, "an export returns a Blob or a string");
    const url = URL.createObjectURL(result instanceof Blob ? result : new Blob([result as string]));
    const link = document.createElement("a");
    link.href = url;
    link.download = `${page.title}.${extension}`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  } catch (error) {
    console.error(`plugin ${item.plugin.id} failed`, error);
    notify(t("plugins.failed", { name: labelOf(item.plugin.name) }));
  }
}
