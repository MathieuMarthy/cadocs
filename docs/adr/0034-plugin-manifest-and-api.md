# ADR 0034: Plugin manifest, serving version and public JS API

Status: accepted. Uploads from the admin screen reload the library with no restart (ADR 0036). Step U10 adds `cadocs.status` to API `1` ([PLUGINS.md](../PLUGINS.md#the-module)): a new call breaks no plugin written for `1`, so the number stays, and a plugin using it on an older release fails to load as any refused call does.

## Context

ADR 0016 settles what plugins are: code the operator installs in `data/plugins/<id>/<version>/` or that the binary embeds, in two families, with content plugins writing through the `plugin` envelope node only. It leaves open what a plugin folder holds, which of several installed versions runs, and what a plugin's JavaScript may call. The Plugins stage needs all three before any code ([ROADMAP.md](../ROADMAP.md#plugins)).

## Decision

**Manifest.** Each version folder holds a `plugin.json`, at most 64 KiB:

```json
{
  "id": "kanban",
  "version": "1.2.0",
  "family": "content",
  "api": 1,
  "name": { "en": "Kanban board", "fr": "Tableau kanban" },
  "js": "index.js",
  "css": "style.css",
  "kinds": ["board"],
  "enabled_by_default": false
}
```

| Field | Rule |
| --- | --- |
| `id` | `[a-z0-9][a-z0-9-]{0,39}`, equal to the folder name |
| `version` | `MAJOR.MINOR.PATCH`, three integers, equal to the folder name. No pre-release or build part: ordering stays a comparison of three numbers |
| `family` | `content` or `user` (ADR 0016) |
| `api` | The plugin API version it was written for, an integer. This release has `1` only |
| `name` | `en` and `fr`, each 1 to 60 characters once trimmed |
| `js`, `css` | Optional paths of the entry files, relative to the folder, ending in `.js` and `.css`, that exist inside it. At least one. A content plugin needs `js` |
| `kinds` | Content plugins only, and required there: 1 to 20 names with the rule of `id`. A block's `kind` attribute is `<id>/<kind>`, such as `kanban/board` |
| `enabled_by_default` | Optional, `false` when absent |

Unknown fields are ignored, so a later field does not break an older server. The server reads every manifest at startup, and only then: installing, upgrading or removing a plugin takes a restart. A version folder whose manifest is missing or breaks a rule is skipped with a log line naming the folder and the rule, and the others still load. An `api` the release does not support is such a rule, so the web app never sees a plugin it cannot run.

**Serving version.** One version of each `id` serves: the highest valid one, comparing the three numbers, among the folders on disk and the built-in plugins. The lists and the entry addresses point to it. A version folder never changes once installed, since its files are cached for good: a fix is a new version, and an operator patches a built-in plugin by installing a higher one. A disk folder with the version of a built-in plugin is skipped with a log line, and so is a version whose `family` differs from the highest version's, so an id never changes family. Other versions stay on disk and are still served, for the tabs that loaded them. Going back to an older version is removing the newer folder, and a content plugin must then read the `data` its newer version wrote, or show its `text` (ADR 0016). Choices are keyed by `id`, never by version, so they survive upgrades.

**Files.** Each valid version's folder is served under `/plugins/<id>/<version>/`, outside `/api`, so the CSP stays `'self'` and a module can import its siblings by relative path. Rules:

- A session is required, as for attachments. Without one the answer is `404`. Public pages never load plugin files.
- A version not installed or skipped, and any path with an empty, `.` or `..` segment, a backslash, or that leaves the folder once links are resolved, is a `404`.
- Only these extensions are served, each with its type and `X-Content-Type-Options: nosniff`: `.js`, `.mjs`, `.css`, `.json`, `.svg`, `.png`, `.jpg`, `.webp`, `.woff2`. Any other is a `404`.
- The version is in the path, so answers carry `Cache-Control: private, max-age=31536000, immutable`.

**Public JS API.** A plugin's `js` is an ES module, loaded with `import()`. Its default export is a function the loader calls once with the API object, after checking the manifest's `api` against its own:

```js
export default function (cadocs) {
  cadocs.version; // 1
  cadocs.lang;    // "en" or "fr", the interface language
}
```

A content plugin may call `block` only. A user plugin may call `export`, `button` and `shortcut`, and `status` since step U10, never `block`. Any other call throws.

- `cadocs.block({ kind, label, keywords, create, view })` registers one of the manifest's `kinds`. `label` is `{ en, fr }` and `keywords` a list of words, both for the slash menu. `create()` returns the initial `{ data, text }` of a new block. `view({ dom, data, text, editable, set })` fills the element `dom` with the block and may return `{ update(data, text), destroy() }`. `set(data, text)` writes both attributes in one transaction, and only when `editable`. `editable` is `false` in a read-only page, a revision and its diff. The plugin never gets the editor, so it reaches only its own block. When `editable` changes, the view is destroyed and made again.
- `cadocs.export({ label, extension, run })` adds an entry to the page menu. `run(page)` gets `{ id, title, doc }`, where `doc` is the ProseMirror JSON of the document loaded in the tab, and returns a `Blob` or a string, which the browser saves as `<title>.<extension>`.
- `cadocs.button({ label, run })` adds an entry to the page menu that calls `run(page)` with the same `page`.
- `cadocs.shortcut({ keys, label, run })` binds `keys`, in ProseMirror's notation such as `Mod-Shift-k`, while a page is open. A shortcut the app or another plugin already holds is refused with a console warning, and its holder keeps it. Plugins load in `id` order, user plugins first, so the same library always gives the same winner. `label` lists it with the editor's shortcuts.

Every `label` is `{ en, fr }`. A CSS-only theme has no `js`: its file loads as a `<link>` after the app's styles, and overrides the Brut tokens on `:root`.

**Failures.** An `import()` that fails, an entry function that throws, a manifest `api` the loader does not have, and a `view` or `update` that throws are each caught, logged to the console, and leave the rest running. A block whose plugin did not register it shows the fallback with `text`, as an unknown `kind` does. A `run` that throws shows an error toast.

**Loading.** User plugins load at boot for a user who enabled them, or by default. Content plugins load when a workspace opens, all of those it offers, whatever the member's choice, which filters only the slash menu (ADR 0016). A change of the offered set sends a `plugins.changed` workspace event, and the client loads the new ones. A withdrawn plugin's code stays in the tab until a reload, since a module cannot be unloaded.

## Consequences

- The schema fingerprint of ADR 0016 does not change with plugins, since they add no node types, so installing one closes no page socket.
- The server holds a few hundred bytes per manifest. Plugin files are read from disk, or from the binary, when served.
- Any logged-in user can fetch a plugin's code by guessing its path, offered or not. Plugin code is not a secret worth a second check.
- An upgrade of cadocs that drops API version `1` turns the plugins written for it off. The release notes then say so, and blocks show their `text`.
- A plugin cannot add marks, panels or routes. A later API version can add them.

## Rejected alternatives

- **Semantic versions with pre-releases.** Their ordering rules are more code than a plugin library needs.
- **Several versions running at once,** one per workspace. Each would need its own choices and its own `data` reading. One version per instance is what the operator installed.
- **Hot reload of the library.** A watcher for a change made a few times a year. A restart is a second.
- **Giving content plugins the editor.** A plugin could then change any node of the page, which the envelope node exists to prevent.
- **Plugin choices in the session body.** Every route that answers it would read the library and the choices. One `GET` at boot costs less.
