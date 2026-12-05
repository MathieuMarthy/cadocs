// Callouts, the table of contents and plugin blocks: nodes of our own, each drawn by a node view.
// Toggles and tables come from TipTap's packages, set up in the registry.

import { type Editor, mergeAttributes, Node } from "@tiptap/core";
import { Details } from "@tiptap/extension-details";
import type { Node as ProseMirrorNode } from "@tiptap/pm/model";
import { Plugin } from "@tiptap/pm/state";

import { headingNumbers } from "./source";
import { t } from "../lib/i18n";
import { showBlock } from "../lib/pluginblocks";

export const CALLOUT_KINDS = ["note", "warning", "danger"] as const;
export type CalloutKind = (typeof CALLOUT_KINDS)[number];

const isKind = (value: unknown): value is CalloutKind =>
  CALLOUT_KINDS.includes(value as CalloutKind);

/** Calls `apply` with the editor's mode now, and again whenever it may have changed. */
function followMode(editor: Editor, apply: (editable: boolean) => void) {
  const run = () => apply(editor.isEditable);
  run();
  // `setEditable` emits `update`.
  editor.on("update", run);
  return () => editor.off("update", run);
}

/**
 * A framed block of other blocks, with a kind (`note`, `warning`, `danger`) that writers pick
 * from a list at its top. Markdown has no callout: step 20 writes it as a GitHub alert.
 */
export const Callout = Node.create({
  name: "callout",
  group: "block",
  content: "block+",
  defining: true,

  addAttributes() {
    return {
      kind: {
        default: "note", // i18n-ignore
        parseHTML: (element) => (isKind(element.dataset.kind) ? element.dataset.kind : "note"),
        renderHTML: (attributes) => ({ "data-kind": attributes.kind }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="callout"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-type": "callout" }), 0];
  },

  addNodeView() {
    return ({ node, editor, getPos }) => {
      let current = node;
      const dom = document.createElement("div");
      dom.dataset.type = "callout";
      dom.dataset.kind = current.attrs.kind;

      const head = document.createElement("div");
      head.className = "callout-head";
      head.contentEditable = "false";
      const select = document.createElement("select");
      select.setAttribute("aria-label", t("editor.calloutKind"));
      for (const kind of CALLOUT_KINDS) select.add(new Option(t(`callout.${kind}`), kind));
      select.value = current.attrs.kind;
      head.append(select);

      const content = document.createElement("div");
      content.className = "callout-body";
      dom.append(head, content);

      select.addEventListener("change", () => {
        const pos = getPos();
        if (!editor.isEditable || typeof pos !== "number" || !isKind(select.value)) {
          select.value = current.attrs.kind;
          return;
        }
        const kind = select.value;
        editor
          .chain()
          .command(({ tr }) => {
            tr.setNodeMarkup(pos, undefined, { ...current.attrs, kind });
            return true;
          })
          .run();
      });
      const stop = followMode(editor, (editable) => (select.disabled = !editable));

      return {
        dom,
        contentDOM: content,
        // The list is a control of the view, not content.
        stopEvent: (event) => head.contains(event.target as globalThis.Node),
        ignoreMutation: (mutation) =>
          mutation.type !== "selection" && !content.contains(mutation.target),
        update: (updated) => {
          if (updated.type !== current.type) return false;
          current = updated;
          dom.dataset.kind = updated.attrs.kind;
          select.value = updated.attrs.kind;
          return true;
        },
        destroy: stop,
      };
    };
  },
});

/** A toggle: a summary line over blocks each tab opens or closes for itself, not for the others. */
export const Toggle = Details.extend({
  addProseMirrorPlugins() {
    // ProseMirror took presses on the button as presses on the text: they moved the caret, and a
    // triple click selected the whole toggle, which the next key then replaced.
    const button = new Plugin({
      props: {
        handleDOMEvents: {
          mousedown: (_view, event) => {
            if (!(event.target instanceof Element) || !event.target.closest(".toggle-button")) return false;
            event.preventDefault();
            return true;
          },
        },
      },
    });
    return [...(this.parent?.() ?? []), button];
  },
}).configure({
  persist: false,
  renderToggleButton: ({ element, isOpen }) => {
    element.textContent = isOpen ? "▾" : "▸";
    element.className = "toggle-button";
    const label = t(isOpen ? "editor.toggleClose" : "editor.toggleOpen");
    element.setAttribute("aria-label", label);
    element.setAttribute("aria-expanded", String(isOpen));
    element.title = label;
  },
});

/**
 * The headings of the page, numbered as they show, listed by the browser from the document:
 * the node holds nothing else, so it never goes stale.
 */
export const TableOfContents = Node.create({
  name: "tableOfContents",
  group: "block",
  atom: true,
  selectable: true,

  parseHTML() {
    return [{ tag: 'div[data-type="tableOfContents"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-type": "tableOfContents" })];
  },

  addNodeView() {
    return ({ editor }) => {
      const dom = document.createElement("div");
      dom.dataset.type = "tableOfContents";
      dom.contentEditable = "false";
      const nav = document.createElement("nav");
      nav.setAttribute("aria-label", t("slash.contents"));
      const label = document.createElement("div");
      label.className = "toc-label";
      label.textContent = t("editor.contents");
      const list = document.createElement("ol");
      nav.append(label, list);
      dom.append(nav);

      /** What the list shows, so an edit elsewhere does not redraw it. */
      let shown = "";
      const render = () => {
        const headings = headingNumbers(editor.state.doc).map(({ pos, node, label }) => ({
          pos,
          label,
          text: node.textContent,
        }));
        const key = JSON.stringify(headings.map(({ label, text }) => [label, text]));
        if (key === shown) return;
        shown = key;
        if (headings.length === 0) {
          const empty = document.createElement("li");
          empty.className = "toc-empty";
          empty.textContent = t("editor.noHeadings");
          list.replaceChildren(empty);
          return;
        }
        list.replaceChildren(
          ...headings.map(({ label, text }, index) => {
            const item = document.createElement("li");
            item.style.setProperty("--depth", String(label.split(".").length - 1));
            const link = document.createElement("a");
            link.href = "#";
            const number = document.createElement("span");
            number.className = "toc-number";
            number.textContent = label;
            link.append(number, " ", text || t("page.untitled"));
            link.addEventListener("click", (event) => {
              // Not an address: the router must not follow it.
              event.preventDefault();
              const target = headingNumbers(editor.state.doc)[index];
              if (!target) return;
              const element = editor.view.nodeDOM(target.pos);
              if (element instanceof HTMLElement) element.scrollIntoView({ block: "start" });
            });
            item.append(link);
            return item;
          }),
        );
      };
      render();
      editor.on("transaction", render);

      return {
        dom,
        ignoreMutation: () => true,
        stopEvent: (event) => nav.contains(event.target as globalThis.Node) && event.type !== "dragstart",
        destroy: () => editor.off("transaction", render),
      };
    };
  },
});

/**
 * The envelope of every plugin block (ADR 0016): `kind` names the plugin and block, `data` is the
 * plugin's own JSON, and `text` is what shows when the plugin cannot run: not registered, not
 * offered by the workspace, or failing. The block stays intact either way.
 */
export const PluginBlock = Node.create({
  name: "plugin",
  group: "block",
  atom: true,
  selectable: true,

  addAttributes() {
    return {
      kind: {
        default: "",
        parseHTML: (element) => element.dataset.kind ?? "",
        renderHTML: (attributes) => ({ "data-kind": attributes.kind }),
      },
      data: {
        default: null,
        parseHTML: (element) => {
          try {
            return JSON.parse(element.dataset.pluginData ?? "null");
          } catch {
            return null;
          }
        },
        renderHTML: (attributes) =>
          attributes.data === null ? {} : { "data-plugin-data": JSON.stringify(attributes.data) },
      },
      text: {
        default: "",
        parseHTML: (element) => element.dataset.text ?? "",
        renderHTML: (attributes) => ({ "data-text": attributes.text }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="plugin"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-type": "plugin" })];
  },

  addNodeView() {
    return ({ node, editor, getPos }) => {
      const dom = document.createElement("div");
      dom.dataset.type = "plugin";
      dom.dataset.kind = String(node.attrs.kind);
      dom.contentEditable = "false";
      const attrs = (node: ProseMirrorNode) => ({
        kind: String(node.attrs.kind),
        data: node.attrs.data,
        text: String(node.attrs.text ?? ""),
      });
      let current = node;
      // The plugin reaches its own block only: `set` rewrites this node's attributes, nothing else.
      const block = showBlock(dom, attrs(node), editor.isEditable, (data, text) => {
        const at = getPos();
        if (typeof at !== "number" || editor.state.doc.nodeAt(at) !== current) return;
        editor.view.dispatch(editor.state.tr.setNodeMarkup(at, undefined, { ...current.attrs, data, text }));
      });
      const stop = followMode(editor, (editable) => block.setEditable(editable));
      return {
        dom,
        update(next) {
          if (next.type !== current.type) return false;
          current = next;
          dom.dataset.kind = String(next.attrs.kind);
          block.update(attrs(next));
          return true;
        },
        // What the plugin draws is its own: clicks and keys in it are not the editor's.
        stopEvent: (event) => event.target !== dom && !event.type.startsWith("drag"),
        ignoreMutation: () => true,
        destroy() {
          stop();
          block.destroy();
        },
      };
    };
  },
});
