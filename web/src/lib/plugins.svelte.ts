// The plugin loader and its public API (ADR 0034, step 87). A plugin is the operator's code, but
// a broken one must break neither the app nor the editor: each step it takes is caught, logged
// to the console, and the others go on.

import { api } from "./api";
import type { SlashCommand } from "../editor/registry";
import {
  addBlocks,
  type BlockSpec,
  contentOf,
  forgetBlocks,
  insertableBlocks,
  need,
  setContent,
} from "./pluginblocks";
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
  /** What it does and how to use it, `null` when its manifest has none. */
  description: Label | null;
  js: string | null;
  css: string | null;
  /** The block kinds of a content plugin, without its id. */
  kinds?: string[];
  enabled?: boolean;
  /** For a workspace's content plugins: whether it offers it. */
  offered?: boolean;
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

/** A text of the open page's top bar, such as a word count. */
export interface PluginStatus {
  plugin: Installed;
  render: (page: PluginPage) => unknown;
}

/** What the plugins loaded in this tab added, in load order. */
export const registered = $state<{ actions: PageAction[]; shortcuts: PluginShortcut[]; statuses: PluginStatus[] }>({
  actions: [],
  shortcuts: [],
  statuses: [],
});

/** The plugins whose `render` threw already, so a failure logs once and not at each keystroke. */
const statusFailed = new Set<string>();

/** The ids loaded for this session, so a session read again loads nothing twice. */
const loaded = new Set<string>();
const links: HTMLLinkElement[] = [];
let contentAsked = 0;
/** Counts sessions, so a load still running when one ends adds nothing to the next. */
let generation = 0;

export const labelOf = (label: Label) => (currentLanguage() === "fr" ? label.fr : label.en);

const isLabel = (value: unknown): value is Label =>
  typeof (value as Label | null)?.en === "string" && typeof (value as Label).fr === "string";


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
  statuses: PluginStatus[];
  blocks: BlockSpec[];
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
    block(spec: Omit<BlockSpec, "plugin">) {
      need(added.open, plugin, "block is for the entry function only");
      need(plugin.family === "content", plugin, "block is for content plugins");
      need(plugin.kinds?.includes(spec?.kind) === true, plugin, "block needs a kind of its manifest");
      need(isLabel(spec.label), plugin, "block needs a label { en, fr }");
      const keywords = spec.keywords ?? [];
      need(Array.isArray(keywords) && keywords.every((word) => typeof word === "string"), plugin, "block keywords are words");
      need(typeof spec.create === "function" && typeof spec.view === "function", plugin, "block needs create and view");
      added.blocks.push({ ...spec, plugin, kind: `${plugin.id}/${spec.kind}`, keywords });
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
    status(spec: { render: PluginStatus["render"] }) {
      user("status");
      need(typeof spec?.render === "function", plugin, "status needs render");
      added.statuses.push({ plugin, render: spec.render });
    },
  };
}

/**
 * Runs one plugin's entry function, and keeps what it added only if it returned. It is not
 * awaited, so a plugin that never settles holds up no other: the API closes once it returns.
 */
async function start(plugin: Installed, module: Promise<{ default?: unknown }>, since: number) {
  const added: Added = { open: true, actions: [], shortcuts: [], statuses: [], blocks: [] };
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
  registered.statuses.push(...added.statuses);
  addBlocks(added.blocks);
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
 * Loads the plugins not loaded yet in this session: imports start together, entry functions run
 * one by one in `id` order, the order of the lists, so the same library always gives the same
 * shortcut winner. `styles` settles once the stylesheets did, `started` once the entries ran.
 */
function load(plugins: Installed[], since: number) {
  const chosen = plugins.filter((plugin) => {
    if (loaded.has(plugin.id)) return false;
    if (plugin.api !== API_VERSION) {
      console.error(`plugin ${plugin.id} needs plugin API ${plugin.api}, this build has ${API_VERSION}`);
      return false;
    }
    loaded.add(plugin.id);
    return true;
  });
  const modules = chosen.map((plugin) =>
    plugin.js ? import(/* @vite-ignore */ plugin.js) : null,
  );
  // An import that fails is caught in `start`; this keeps it from being reported unhandled.
  for (const module of modules) module?.catch(() => {});
  const started = (async () => {
    for (const [at, plugin] of chosen.entries()) {
      const module = modules[at];
      if (module) await start(plugin, module, since);
    }
  })();
  const styles = Promise.all(chosen.flatMap((plugin) => (plugin.css ? [addStyles(plugin.css)] : [])));
  return { styles, started };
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
  await load(
    plugins.filter((plugin) => plugin.enabled),
    since,
  ).styles;
}

/**
 * Loads the content plugins `workspace` offers, whatever the member chose, which filters only
 * the slash menu (ADR 0034). Called when its tree shows and on `plugins.changed`. Nothing throws.
 */
export async function loadContentPlugins(workspace: string) {
  const since = generation;
  const asked = ++contentAsked;
  // Another workspace's blocks do not show here while the list loads.
  if (contentOf().workspace !== workspace) setContent({ workspace, plugins: [] });
  let plugins: Installed[];
  try {
    ({ plugins } = await api<{ plugins: Installed[] }>("GET", `/workspaces/${workspace}/plugins`));
  } catch (error) {
    console.error("content plugins could not be listed", error);
    return;
  }
  if (since !== generation || asked !== contentAsked) return;
  // An admin gets every installed one, offered or not.
  const offered = plugins.filter((plugin) => plugin.offered);
  // A withdrawn plugin's blocks fall back now, a new one's show once it registered them.
  setContent({ workspace, plugins: offered });
  load(offered, since);
}

/** The slash commands of the blocks the member may insert, read each time the menu opens. */
export const pluginCommands = (): SlashCommand[] =>
  insertableBlocks().map((spec) => ({
    label: labelOf(spec.label).toLowerCase(),
    keywords: spec.keywords,
    apply: (chain) => {
      try {
        const made = spec.create();
        need(typeof made?.text === "string", spec.plugin, "create returns { data, text }");
        // A value JSON cannot hold throws here, before the document changes.
        const data = made.data === undefined ? null : JSON.parse(JSON.stringify(made.data));
        return chain.insertContent({ type: "plugin", attrs: { kind: spec.kind, data, text: made.text } });
      } catch (error) {
        console.error(`plugin ${spec.plugin.id} failed to create ${spec.kind}`, error);
        notify(t("plugins.failed", { name: labelOf(spec.plugin.name) }));
        return chain;
      }
    },
  }));

/** The session ended: the next one loads its own plugins. Code already run stays in the tab. */
export function forgetPlugins() {
  generation += 1;
  loaded.clear();
  for (const link of links.splice(0)) link.remove();
  registered.actions = [];
  registered.shortcuts = [];
  registered.statuses = [];
  statusFailed.clear();
  forgetBlocks();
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

/** What a status shows for `page`: its text, or nothing when `render` throws or returns no string. */
export function statusText(item: PluginStatus, page: PluginPage) {
  try {
    const text = item.render(page);
    need(text == null || typeof text === "string", item.plugin, "a status returns a string");
    return (text as string | null | undefined) ?? "";
  } catch (error) {
    if (!statusFailed.has(item.plugin.id)) console.error(`plugin ${item.plugin.id} failed to render its status`, error);
    statusFailed.add(item.plugin.id);
    return "";
  }
}
