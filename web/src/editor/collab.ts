import "../page.css";

import { Editor } from "@tiptap/core";
import Collaboration from "@tiptap/extension-collaboration";
import CollaborationCaret from "@tiptap/extension-collaboration-caret";
import { WebsocketProvider } from "y-websocket";
import * as Y from "yjs";

import type { CommentEditor } from "../lib/comments.svelte";
import { anchorOf, CommentHighlights, revealHighlight, showHighlights } from "./comments";
import { MentionPicker } from "./mention";
import { forgetTitles, PagePicker } from "./pagelink";
import { freeSlot, renderAvatars, renderCaret, renderSelection, type User } from "./presence";
import { commandsOf, entries, extensionsOf } from "./registry";
import { fingerprint } from "./fingerprint";
import { schemaText } from "./schema";
import { SlashMenu } from "./slash";
import { bindTitle } from "./title";
import { Uploads } from "./uploads";
import { t } from "../lib/i18n";
import { pluginCommands } from "../lib/plugins.svelte";

const CLOSE_MALFORMED = 1002;
const CLOSE_TOO_LARGE = 1009;
const CLOSE_STORAGE_FAILING = 1013;
/** The closes where reconnecting cannot help. See `Close codes` in `docs/API.md`. */
const CLOSES_FINAL = [4401, 4403, 4404];
const CLOSE_ROLE_CHANGED = 4409;
/** The server ships another schema: syncing would delete what this one lacks (ADR 0016). */
const CLOSE_STALE_CLIENT = 4426;
/** Failed connections in a row before asking REST what is wrong. */
const FAILURES_BEFORE_CHECK = 3;

interface Elements {
  editor: HTMLElement;
  title: HTMLTextAreaElement;
  status: HTMLElement;
  presence: HTMLElement;
}

interface Options {
  /** Who is writing, as the others see them. */
  user: Omit<User, "slot">;
  /** Whether the role allows writing, until `setEditable` says otherwise. */
  editable: boolean;
  /** The page's workspace once known, whose pages `[[` and members `@` offer. */
  workspace: () => string | null;
}

interface Callbacks {
  onName: (title: string) => void;
  onFinalClose: (code: number) => void;
  onRepeatedFailure: () => void;
  /** The server closed with `4409`: the role must be read again. */
  onRoleChanged: () => void;
  /** The page holds content this schema cannot show, and this tab stopped syncing. */
  onContentError: () => void;
  /** The server runs another release, and this tab stopped syncing until a reload. */
  onOutdated: () => void;
  /** A sync ended: anchors resolve against the real document from now on. */
  onSynced: () => void;
  /** The threads whose anchor spans text changed. */
  onCommentsFound: (found: ReadonlySet<string>) => void;
  /** A highlight was clicked. */
  onCommentActivated: (id: string) => void;
  /** Whether the selection holds text to comment on changed. */
  onSelection: (hasText: boolean) => void;
  /** The document changed, here or in another tab. */
  onChanged: () => void;
}

const commands = commandsOf(entries);

export function openPage(page: string, elements: Elements, options: Options, callbacks: Callbacks) {
  const { title, status, presence } = elements;
  // Titles of linked pages are read again for each page, so renames show.
  forgetTitles();
  const ydoc = new Y.Doc();
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  // Tabs go through the server like any other client, instead of a BroadcastChannel shortcut.
  const provider = new WebsocketProvider(`${scheme}://${location.host}/ws/pages`, page, ydoc, {
    disableBc: true,
    // It connects once the editor's schema is known, for its fingerprint.
    connect: false,
    // By default it gives up on all of 4400 to 4499, which includes 4408 and 4409.
    shouldReconnect: (event) => ![...CLOSES_FINAL, CLOSE_STALE_CLIENT].includes(event.code),
  });
  const { awareness } = provider;

  const user: User = { ...options.user, slot: 1 };
  let editable = options.editable;
  /** Set once content did not fit: this tab then neither syncs nor writes again. */
  let stopped = false;
  let problem: string | null = null;
  let failures = 0;

  const editor = new Editor({
    element: elements.editor,
    editable,
    // Content this schema lacks pauses the editor instead of being deleted for everyone (ADR 0016).
    enableContentCheck: true,
    onContentError: ({ disableCollaboration }) => {
      if (stopped) return;
      stop();
      disableCollaboration();
      callbacks.onContentError();
    },
    extensions: [
      ...extensionsOf(entries),
      SlashMenu.configure({ commands: () => [...commands, ...pluginCommands()] }),
      PagePicker.configure({ workspace: options.workspace }),
      MentionPicker.configure({ workspace: options.workspace }),
      Uploads.configure({ page }),
      CommentHighlights.configure({
        onFound: callbacks.onCommentsFound,
        onActivate: callbacks.onCommentActivated,
        onSelection: callbacks.onSelection,
      }),
      Collaboration.configure({ document: ydoc }),
      CollaborationCaret.configure({
        provider,
        user: { ...user },
        render: renderCaret,
        selectionRender: renderSelection,
      }),
    ],
    editorProps: { attributes: { "aria-label": t("editor.content") } },
    onUpdate: () => callbacks.onChanged(),
  });
  provider.params = { schema: fingerprint(schemaText(editor.schema)) };
  provider.connect();

  function stop() {
    stopped = true;
    problem = t("editor.stopped");
    provider.destroy();
    applyMode();
    renderStatus();
  }

  const unbindTitle = bindTitle(title, ydoc.getText("title"), (text) => {
    document.title = text ? t("document.title", { title: text }) : "cadocs";
    callbacks.onName(text);
  });
  function applyMode() {
    const writable = editable && !stopped;
    title.readOnly = !writable;
    if (editor.isEditable !== writable) editor.setEditable(writable);
  }
  applyMode();

  title.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      editor.commands.focus("start");
    }
  });

  function renderStatus() {
    if (problem) {
      status.dataset.state = "error";
      status.textContent = problem;
    } else if (provider.synced) {
      status.dataset.state = "synced";
      const count = awareness.getStates().size;
      status.textContent = t(editable ? "editor.synced" : "editor.syncedReadOnly", { count });
    } else {
      status.dataset.state = "pending";
      status.textContent = t(provider.wsconnected ? "editor.syncing" : "editor.connecting");
    }
  }

  provider.on("connection-close", (event) => {
    if (event && CLOSES_FINAL.includes(event.code)) {
      callbacks.onFinalClose(event.code);
      return;
    }
    if (stopped) return;
    if (event?.code === CLOSE_STALE_CLIENT) {
      stop();
      callbacks.onOutdated();
      return;
    }
    if (event?.code === CLOSE_ROLE_CHANGED) {
      // Read-only at once, so nothing typed before the role is read stays in this tab alone.
      // The provider reconnects in the new mode, and the role read turns writing back on.
      editable = false;
      applyMode();
      problem = t("editor.roleChanged");
      renderStatus();
      callbacks.onRoleChanged();
      return;
    }
    switch (event?.code) {
      case CLOSE_MALFORMED:
      case CLOSE_TOO_LARGE:
        problem = t("editor.rejected");
        break;
      case CLOSE_STORAGE_FAILING:
        problem = t("editor.storageFailing");
        break;
      default:
        problem = t("editor.offline");
    }
    renderStatus();
    failures += 1;
    if (failures % FAILURES_BEFORE_CHECK === 0) callbacks.onRepeatedFailure();
  });

  provider.on("sync", (synced) => {
    if (synced) {
      problem = null;
      failures = 0;
      editor.commands.updateUser({ ...user, slot: freeSlot(awareness) });
      callbacks.onSynced();
    }
    renderStatus();
  });

  awareness.on("change", () => {
    renderAvatars(presence, awareness);
    renderStatus();
  });
  renderStatus();

  // A block left written as its source would stay so for everyone: read it before leaving.
  const readSource = () => {
    if (editor.isEditable) editor.commands.readSource();
  };
  addEventListener("pagehide", readSource);

  const comments: CommentEditor = {
    anchor: () => anchorOf(editor.state),
    showComments: (highlights, active) =>
      editor.isDestroyed ? new Set() : showHighlights(editor.view, highlights, active),
    revealComment: (id) => revealHighlight(editor.view, id),
  };

  return {
    comments,
    /** The document loaded in the tab, as ProseMirror JSON, for plugins. */
    json: () => editor.getJSON(),
    setEditable(value: boolean) {
      editable = value;
      applyMode();
      renderStatus();
    },
    destroy() {
      readSource();
      removeEventListener("pagehide", readSource);
      unbindTitle();
      provider.destroy();
      editor.destroy();
      ydoc.destroy();
    },
  };
}
