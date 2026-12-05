// The blocks of content plugins (ADR 0034, step 88): which ones can show in the workspace whose
// tree shows, and how one is drawn. No rune here, so the editor's schema loads without Svelte.

import { t } from "./i18n";
import type { Installed, Label } from "./plugins.svelte";

export function need(ok: boolean, plugin: Installed, what: string) {
  if (!ok) throw new Error(`plugin ${plugin.id}: ${what}`);
}

/** What a block view gets (ADR 0034). */
export interface BlockProps {
  dom: HTMLElement;
  data: unknown;
  text: string;
  editable: boolean;
  set: (data: unknown, text: string) => void;
}

/** A block a content plugin registered. `kind` is `<id>/<kind>`, as the node stores it. */
export interface BlockSpec {
  plugin: Installed;
  kind: string;
  label: Label;
  keywords: string[];
  create: () => { data: unknown; text: string };
  view: (props: BlockProps) => { update?: (data: unknown, text: string) => void; destroy?: () => void } | void;
}

/** The blocks content plugins registered, by `kind`. */
const blocks = new Map<string, BlockSpec>();
/** The content plugins the workspace whose tree shows offers, as `GET /workspaces/{ws}/plugins` lists them. */
let content: { workspace: string | null; plugins: Installed[] } = { workspace: null, plugins: [] };
/** Called when the blocks that can show may have changed. */
const watchers = new Set<() => void>();

/** Keeps the blocks a plugin registered, and redraws those of their kinds. */
export function addBlocks(list: BlockSpec[]) {
  for (const spec of list) blocks.set(spec.kind, spec);
  if (list.length) changed();
}

/** The workspace whose tree shows, and the content plugins it offers. */
export const contentOf = () => content;

export function setContent(next: typeof content) {
  content = next;
  changed();
}

/** Forgets every block and offer, at the end of a session. */
export function forgetBlocks() {
  blocks.clear();
  setContent({ workspace: null, plugins: [] });
}

const changed = () => {
  for (const watcher of watchers) watcher();
};

/** The block of `kind`, if its plugin registered it and the workspace offers it; else its text shows. */
export function blockOf(kind: string) {
  const spec = blocks.get(kind);
  return spec && content.plugins.some((plugin) => plugin.id === spec.plugin.id) ? spec : null;
}

/** The blocks the member may insert: those of the offered plugins they enabled. */
export const insertableBlocks = () =>
  [...blocks.values()].filter((spec) => content.plugins.some((plugin) => plugin.id === spec.plugin.id && plugin.enabled));

/** Calls `watcher` whenever the blocks that can show may have changed; returns the unsubscribe. */
export function watchBlocks(watcher: () => void) {
  watchers.add(watcher);
  return () => watchers.delete(watcher);
}

/** A plugin block's attributes, as the `plugin` node holds them. */
export interface BlockAttrs {
  kind: string;
  data: unknown;
  text: string;
}

/**
 * Shows a plugin block in `dom`: its plugin's view while the workspace offers it, else its `text`
 * (ADR 0016). A view that throws falls back too. `write` is how `set` reaches the document; it is
 * only called while `editable`. Nothing here throws, so no plugin breaks the editor.
 */
export function showBlock(
  dom: HTMLElement,
  attrs: BlockAttrs,
  editable: boolean,
  write: (data: unknown, text: string) => void,
) {
  /** What `blockOf` gave at the last render, so a change elsewhere does not redraw this block. */
  let wanted: BlockSpec | null = null;
  let view: ReturnType<BlockSpec["view"]> = undefined;
  /** Bumped by each render, so a destroyed view's `set` writes nothing. */
  let shown = 0;
  /** While the plugin makes its view, which may already call `set`: ProseMirror is then drawing. */
  let making = false;

  const fallback = () => {
    dom.classList.add("plugin-fallback");
    dom.textContent = attrs.text || attrs.kind || t("editor.plugin");
  };
  const failed = (spec: BlockSpec, error: unknown) => {
    console.error(`plugin ${spec.plugin.id} failed to show ${spec.kind}`, error);
    view = undefined;
    shown += 1;
    fallback();
  };
  const teardown = () => {
    const old = view;
    view = undefined;
    shown += 1;
    try {
      old?.destroy?.();
    } catch (error) {
      console.error("a plugin block view failed to close", error);
    }
  };
  // The plugin gets copies, so changing them changes nothing in the document.
  const copy = (data: unknown) => (data === undefined ? null : JSON.parse(JSON.stringify(data)));

  function render() {
    teardown();
    const spec = (wanted = blockOf(attrs.kind));
    dom.replaceChildren();
    if (!spec) return fallback();
    dom.classList.remove("plugin-fallback");
    const mine = shown;
    making = true;
    try {
      view = spec.view({
        dom,
        data: copy(attrs.data),
        text: attrs.text,
        editable,
        set(data, text) {
          need(mine === shown, spec.plugin, "set after the view closed");
          need(editable, spec.plugin, "set on a block that is not editable");
          need(typeof text === "string", spec.plugin, "set needs a text");
          // A value JSON cannot hold, as a cycle, throws here, before the document changes.
          const copied = copy(data);
          if (!making) return write(copied, text);
          // A dispatch inside ProseMirror's own update loses the change, and other blocks with it.
          queueMicrotask(() => {
            if (mine === shown) write(copied, text);
          });
        },
      });
    } catch (error) {
      failed(spec, error);
    } finally {
      making = false;
    }
  }

  render();
  const unwatch = watchBlocks(() => {
    if (blockOf(attrs.kind) !== wanted) render();
  });
  return {
    update(next: BlockAttrs) {
      const kind = attrs.kind;
      attrs = next;
      if (next.kind !== kind || !wanted || !view) return render();
      if (!view.update) return render();
      try {
        view.update(copy(next.data), next.text);
      } catch (error) {
        failed(wanted, error);
      }
    },
    /** A change of mode makes the view again (ADR 0034). */
    setEditable(value: boolean) {
      if (value === editable) return;
      editable = value;
      render();
    },
    destroy() {
      unwatch();
      teardown();
    },
  };
}

/**
 * Shows the plugin blocks of the server's HTML in `root`, read-only: a revision or its diff. The
 * server renders them with their `data` (`cadocs-content`). Returns what closes them.
 */
export function showBlocksIn(root: HTMLElement) {
  const shown = Array.from(root.querySelectorAll<HTMLElement>("div.plugin[data-kind]"), (dom) => {
    let data: unknown = null;
    try {
      data = JSON.parse(dom.dataset.pluginData ?? "null");
    } catch {
      // The view gets no data; its text still shows if it cannot do without.
    }
    const text = Array.from(dom.childNodes, (node) => (node.nodeName === "BR" ? "\n" : node.textContent)).join("");
    return showBlock(dom, { kind: dom.dataset.kind ?? "", data, text }, false, () => {});
  });
  return () => {
    for (const block of shown) block.destroy();
  };
}
