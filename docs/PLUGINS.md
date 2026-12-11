# Plugins

A plugin adds a theme, a page menu entry, a shortcut or a kind of block to the web app. It is an ES module and a stylesheet the operator installs; cadocs runs no plugin code on the server, on public pages, in exports or in search. The rules are in [ADR 0016](adr/0016-editor-plugins.md) and [ADR 0034](adr/0034-plugin-manifest-and-api.md), the routes in [API.md](API.md#plugins). This guide is for operators who install plugins and for people who write them.

## Families

| Family | Who turns it on | What it may call |
| --- | --- | --- |
| `user` | Each person, in their account (`/account/plugins`). `enabled_by_default` sets the choice of those who made none | `export`, `button`, `shortcut`, or nothing for a CSS-only theme |
| `content` | A workspace admin offers it in the workspace settings; each member then keeps it in their slash menu or not, `enabled_by_default` again setting the default | `block` |

A content plugin's blocks show for every reader of a workspace that offers it, whatever their own choice, which only filters the slash menu.

## Installing

Each version lives in `data/plugins/<id>/<version>/`, with its `plugin.json` and its files. It gets there one of two ways:

- **On the server:** copy the folder there, then restart the server. A folder added or deleted by hand is read at startup only. The log names each plugin and version that serves, and each folder it skipped with the rule it broke.
- **From the admin screen,** once the operator sets `CADOCS_PLUGIN_UPLOAD=true` ([OPERATIONS.md](https://github.com/MathieuMarthy/cadocs/blob/main/docs/OPERATIONS.md#content), ADR 0036): the instance admin drops or picks the zip of one version under `plugins`, then confirms with their password. It serves on the next page loads, with no restart. The zip holds `plugin.json` at its root or in one top folder that holds everything, at most 10 MiB, 500 entries and 50 MiB unpacked, with no link. Files with an extension the server does not serve, such as a `README.md`, are left out. The startup rules apply, and a version already installed or a built-in one is refused. A refusal writes nothing and names the rule it broke.

The instance admin screen lists what serves, with every version installed.

- **Upgrade:** install the new version beside the old one. The highest version serves. A version folder never changes once installed, since browsers cache its files for a year: a fix is a new version. Keep the old one until open tabs have reloaded.
- **Remove:** `remove` beside the version on the admin screen, or delete the folder and restart. The version below it serves again, if there is one. Blocks of a removed content plugin show their `text`, and come back as they were if it returns. People's choices are kept by `id`.
- **Override a built-in plugin:** install a higher version of its `id`. A folder with the version of a built-in plugin is skipped, and its zip refused. A built-in version cannot be removed.

With Docker, the folder is `/data/plugins/`, inside the data volume. Uploads need it writable by the server: a read-only mount over it makes each install fail with `cannot write into /data/plugins/<id>`.

## Built-in plugins

The binary carries three, in `crates/cadocs-server/plugins/`. Each is also an example to start from.

| Id | Family | What it does |
| --- | --- | --- |
| `sepia` | user, off by default | A CSS-only theme: warm tones over the Brut tokens, light and dark |
| `text-export` | user, off by default | `export as plain text` in the page menu: the title, then one line per text block. Page links and mentions hold only an id in the document, so they leave nothing, as in search |
| `progress` | content, on by default once offered | A progress bar block, 0 to 100 %, whose `text` reads `progress: 40%`, in the language of whoever set it last |

The `progress` plugin is also the fixture of the end-to-end walk through the screens (`web/e2e/plugins.spec.ts`), so a change to it is tested.

## Official plugins

Plugins the project maintains without building them in live in `plugins/<id>/<version>/` at the repository root, the current version of each only (ADR 0036). The guide's build (`guide/scripts/catalogue.ts`) zips each into `guide/public/plugins/<id>-<version>.zip` and lists them on its [plugin catalogue](https://mathieumarthy.github.io/cadocs/configure/catalogue), beside the built-in ones. `every_official_plugin_version_loads` in `crates/cadocs-server/tests/plugins.rs` fails if the library skips any of them. A new version replaces the old folder, and the published catalogue, built from the latest release tag, offers that release's versions only.

## Writing a plugin

### The manifest

```json
{
  "id": "progress",
  "version": "1.0.0",
  "family": "content",
  "api": 1,
  "name": { "en": "progress bar", "fr": "barre d'avancement" },
  "description": {
    "en": "A progress bar block, 0 to 100 %. Once the workspace offers it, type /progress in a page and drag the bar",
    "fr": "Un bloc barre d'avancement, de 0 à 100 %. Une fois que l'espace de travail le propose, tapez /barre dans une page et faites glisser la barre"
  },
  "js": "index.js",
  "css": "style.css",
  "kinds": ["bar"],
  "enabled_by_default": true
}
```

`id` is `[a-z0-9][a-z0-9-]{0,39}` and equals the folder name, `version` is three integers and equals its folder name, `api` is `1`. `js` and `css` are paths inside the folder, at least one of them, and a content plugin needs `js`. `kinds`, for content plugins only, names its blocks: a block's `kind` attribute is `<id>/<kind>`. `description`, optional, says in a sentence or two what the plugin does and how to use it (where its action is, its shortcut), in English and French: each is 1 to 300 characters once trimmed, as a name is 1 to 60, or the version is skipped. The screens that list plugins show it under the name, in the user's language, and the guide's catalogue shows the English one. A manifest of step U6, whose `description` is one string, still loads: the string serves both languages. Names and labels are lowercase in the interface's style, in English and French. ADR 0034 has every rule.

Files are served under `/plugins/<id>/<version>/` to logged-in users, with these extensions only: `.js`, `.mjs`, `.css`, `.json`, `.svg`, `.png`, `.jpg`, `.webp`, `.woff2`. A module imports its siblings by relative path. Nothing loads from another origin: the content security policy is `'self'`.

### A theme

A stylesheet with no `js`. It loads after the app's styles and overrides the tokens of `web/src/tokens.css` on `:root` ([DESIGN_SYSTEM.md](https://github.com/MathieuMarthy/cadocs/blob/main/docs/DESIGN_SYSTEM.md)). Write each colour with `light-dark()`, so the theme follows the light or dark choice:

```css
:root {
  --bg: light-dark(#f4ecd8, #1b1612);
  --ink: light-dark(#2b2117, #eadfca);
}
```

Check the contrast of `--muted` and `--accent-text` against `--bg` and `--panel`: text must stay at 4.5:1.

### The module

The `js` file is an ES module whose default export is a function. The app calls it once, with the API:

```js
export default function (cadocs) {
  cadocs.version; // 1
  cadocs.lang;    // "en" or "fr"
  cadocs.export({
    label: { en: "export as plain text", fr: "exporter en texte brut" },
    extension: "txt",
    run: (page) => page.title + "\n",
  });
}
```

- `export({ label, extension, run })` and `button({ label, run })` add an entry to the page menu. `run(page)` gets `{ id, title, doc }`, where `doc` is the ProseMirror JSON of the page in the tab. An export returns a string or a `Blob`, saved as `<title>.<extension>`.
- `status({ render })` adds a short text to the top bar of the open page, beside the sync status. `render(page)` gets the same `page` as `run` and returns a string, or nothing to show nothing, shown as plain text, never HTML. The app calls it when the page opens, when its title changes and, at most every 300 ms, when its document changes, here or in another tab. Texts keep the load order. A `render` that throws, or returns something other than a string, shows nothing and is logged once. `status` came in 0.3.3 within API `1`: on an older release the call throws and the plugin adds nothing, so a plugin that must also run there checks `if (cadocs.status)` first.
- `shortcut({ keys, label, run })` binds a key press such as `Mod-Shift-k` while a page is open, and lists it with the editor's shortcuts. A press the app or an earlier plugin holds is refused with a console warning. Plugins load in `id` order, user plugins first.
- `block(...)`, below, is for content plugins.

Call the API inside the entry function only: what it adds counts once the function returns, and a call made later throws. A plugin that throws, at import or in its entry function, adds nothing and leaves the rest running. A `run` that throws shows an error notice.

### A content block

```js
cadocs.block({
  kind: "bar",
  label: { en: "progress bar", fr: "barre d'avancement" },
  keywords: ["progress", "avancement"],
  create: () => ({ data: { value: 0 }, text: "progress: 0%" }),
  view({ dom, data, text, editable, set }) {
    // Fill `dom`, call `set(data, text)` on a change, only when `editable`.
    return { update(data, text) {}, destroy() {} };
  },
});
```

A block is the `plugin` node, holding three attributes: its `kind`, its `data`, any JSON the plugin chooses, and its `text`. The plugin reaches its own block only, never the editor.

- **`text` is what everyone else sees.** Public pages, exports, search, the page's history once the plugin is withdrawn, and readers whose tab could not load it show `text`. Keep it a faithful sentence of what the block says, and update it with every `set`.
- **`data` may be anything.** Another version of the plugin, a copy or a hand edit may have written it. Read it defensively, and bring an old shape up to date in `view` with `set` when `editable`.
- **`view` draws inside `dom`, which belongs to the app.** Add your own element to it rather than classes on it: if the plugin goes, the app shows the `text` in `dom` again. Clicks and keys inside it are the plugin's, not the editor's.
- **`editable` is `false`** on a read-only page, in a revision and in its diff. When it changes, the view is destroyed and made again.
- **`set` writes one change.** Call it once an edit is done, such as on `change` rather than on each `input` of a slider, so the history and other people's tabs get one step.
- **Style your own classes**, with the Brut tokens (`var(--accent)`, `var(--space-3)`, `var(--font-mono)`), so a theme reaches the block too.

A `view` or `update` that throws shows the `text`, and the editor goes on.

### Testing

Install the folder in a test server's `data/plugins/` and restart it, as `web/e2e/plugins.spec.ts` does. Its `errors` fixture fails a test on any uncaught error in the page.
