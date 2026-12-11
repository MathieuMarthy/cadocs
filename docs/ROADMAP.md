# Roadmap

Each stage ends when all of its exit criteria hold. RAM figures are measured with `bench/rss.sh` on the release binary, and use RSS unless stated otherwise.

A step to do says what it covers and when it is done, one session each. Once checked, it shrinks to one line: its lessons go to `docs/notes/`, its reasons to an ADR.

## Stage 0: prototype (done)

Checked the RAM hypothesis before building the product: collaboration server, SQLite persistence, a minimal TipTap page, a benchmark. Verdict **go**, on glibc with `malloc_trim` after unload (ADR 0015). Results in [ARCHITECTURE.md](ARCHITECTURE.md#measured-results).

- [x] Step 1: workspace, `cadocs-core` permissions, `cadocs-store`.
- [x] Step 2: `cadocs-collab` rooms, sync, flush, compaction, unload.
- [x] Step 3: `cadocs-server`, `web/` with TipTap and Brut tokens, `DESIGN_SYSTEM.md`.
- [x] Step 4: compatibility test with real `yjs` and `y-websocket`, Playwright with two browsers.
- [x] Step 5: `cadocs-bench`, `bench/rss.sh`, allocator comparison, go or no-go.

## MVP

Purpose, reached: a small team can use cadocs as its only wiki, and an instance with a mail relay lets people register, recover a password and add a second factor by themselves (ADR 0026). Done in steps 1 to 32: server and sessions (1 to 10), Svelte interface (11 to 15, 27), content, files, search and revisions (16 to 20d), operations, permission matrix, benchmark and security review (21 to 26), mail (28 to 32). What each step taught is in `docs/notes/`, its tests in [COVERAGE.md](COVERAGE.md), its measures in [ARCHITECTURE.md](ARCHITECTURE.md#mvp-results).

Scope: email and password accounts with links that need no mail server (ADR 0013), mail by an optional relay, instance administration, workspaces, spaces, page tree, trash, per-space roles, live updates (ADR 0011), the collaborative editor and its blocks, Markdown import and export of one page, printing, attachments on disk or S3 (ADR 0020), full-text search, revisions, the Brut interface in light and dark, Docker image, release binaries, backup and restore.

Rules every step followed, and later stages keep: each step adds the migration for the tables it needs, its REST routes come with tests of the permissions they use, and a step that adds a dependency or a background task reports the idle RSS.

Exit criteria, all met: tests cover the scope and the permission matrix over REST and WebSocket; revoking a role closes sockets; idle RSS under 30 MB; under 100 MB with 30 active users; after login peaks, idle plus at most 10 MB (ADR 0023); backup and restore tested on a running server; security review done; without `CADOCS_SMTP_HOST`, nothing of the mail stage answers. Search latency (16 ms p95 on one desktop core) and daily use were accepted by the maintainer without a Raspberry Pi run or a full two weeks.

Accepted risk: a user who can invite learns whether an address has an account ([OPERATIONS.md](OPERATIONS.md#security)).

## V1

Purpose: a credible replacement for Docmost. Done in steps 33 to 56: upgrade tests and the size checks of CI (33), the string catalogue and French (34, 54), groups (35, 36), comments, mentions, backlinks and notifications in the app and by mail (37 to 42), math and Mermaid (43), revision diff (44), public shares (45, 46), TOTP and OIDC (47 to 49), duplication and templates (50, 51), exports and bulk import (52, 53), the exit review (55), and stale clients (56). What each step taught is in `docs/notes/`, its tests in [COVERAGE.md](COVERAGE.md), its measures in [ARCHITECTURE.md](ARCHITECTURE.md#v1-results).

Scope: comments with threads, resolution and mentions of users and pages, notifications in the app and by mail through the relay of ADR 0026, public sharing with server-rendered pages and optional indexing, groups and group grants, OIDC login and TOTP (a code by mail came first, ADR 0026), bulk Markdown import and export and space export, backlinks, page duplication and copy to another space, math and Mermaid loaded on demand in the browser, revision diff, page templates, the interface in English and French.

Decided when the stage started: math and Mermaid render in the browser only, so public pages and exports show their source as a code block. OIDC is tested against a fake provider in Rust, and checked by hand against real providers.

Rules later stages keep: every new screen takes its strings from the catalogue of step 34, in English and French. Branches worked side by side renumber their migrations at merge (`crates/cadocs-store/migrations/sqlite/`) and keep the upgrade test of step 33 green.

- [x] Step 56: stale clients, a page socket carries the fingerprint of the editor schema and another one closes with `4426` (ADR 0016).

Exit criteria met: public pages need no JavaScript, and a test shows a script in content cannot run; the binary stays under 30 MB, and a default build contains no S3 code; the idle RSS and active-user thresholds of the MVP still hold; upgrade from every earlier release is tested through migrations; a tab opened before an upgrade cannot remove content its schema does not know (step 56).

Exit criteria open:

- [ ] OIDC works with at least two providers (for example Authentik and Keycloak). The manual check of [OPERATIONS.md](OPERATIONS.md#single-sign-on-oidc) ran in part against Keycloak (step G5), not yet against Authentik.

## V1.1

Purpose, reached: close the gaps V1 left open. Done in steps 57 to 66: sessions on account changes (57), shares that follow their creator (58, ADR 0030), room panics (59), prefix search (60), live body mentions (61), the language of mails (62), links in copies and exports (63, 64), two screen faults (65), the exit review (66). Lessons in `docs/notes/`, tests in [COVERAGE.md](COVERAGE.md), measures in [ARCHITECTURE.md](ARCHITECTURE.md#v11-results).

Exit criteria met: each fix has its test in `COVERAGE.md` and left `docs/notes/`; the binary is 20.4 MB and the MVP RSS thresholds hold.

Still left open, each in its note: keyboard moves in the tree, OIDC beyond RS256 and for accounts with no password, the authenticator's per-account limit and recovery code count, and smaller screens and edges (step 66 review: none loses data or reaches past a permission).

## V1.2

Purpose, reached: answer what the first users reported after V1.1. Done in steps 67 to 82: a confirmation before an account goes (67), screen faults (68), the CI review (69, ADR 0031, ADR 0033), six heading levels (70), code blocks (71), the callout and toggle (72), invitations to existing accounts (73, 74), loading skeletons (75), table column widths (76), passkeys (77, 78, ADR 0032), settings in one place (79), keyboard shortcuts (80), what's new (81), and the exit review (82). Lessons in `docs/notes/`, tests in [COVERAGE.md](COVERAGE.md), measures in [ARCHITECTURE.md](ARCHITECTURE.md#v12-results).

Decided when the stage started: the invitation form suggests accounts of the whole instance once 3 characters are typed, an accepted risk ([OPERATIONS.md](OPERATIONS.md#security)). Tables resize their columns only. The MCP server goes to V2, on its API tokens.

Exit criteria met: each step's change has its tests in `COVERAGE.md`, the new routes in its permission matrix; no route deletes an account or adds a way to log in on a session alone (step 82 review of deletion, the people search, invitations by id and passkeys); the binary is 20.6 MB and the MVP RSS thresholds hold.

Step 82's review found one fault, fixed there: with no relay an account could take a free address unproven and join, by id, the invitations later made for it. An invitation now names only an account that proved the address. Still left open, each in its note: a passkey login tells whether a credential id exists, the people search's limiter answers before its role check, and the smaller items listed in `docs/notes/` (none loses data or reaches past a permission).

## Plugins

Purpose, reached: plugins from an operator library (ADR 0016), released on their own before the rest of V2. Done in steps 83 to 91: the manifest, routes and tables (83, ADR 0034), the library and its files on the server (84), user plugins (85) and content plugins offered per workspace (86) on the server, the web loader and its public API (87), content blocks in the editor (88), the screens (89), built-in plugins and the authoring guide [PLUGINS.md](PLUGINS.md) (90), and the exit review (91). Lessons in `docs/notes/`, tests in [COVERAGE.md](COVERAGE.md), measures in [ARCHITECTURE.md](ARCHITECTURE.md#plugins-results).

Exit criteria met: no plugin, withdrawn, removed from the disk or failing (at import, in its entry function or in its view), deletes content or breaks the editor, each with its end-to-end test; public pages (`script-src 'none'`), exports and search run no plugin code and carry only the block's `text`, `data` reaching the app's revisions alone; the plugin routes are in the permission matrix over REST; the binary is 21.05 MB and the MVP RSS thresholds hold.

Step 91's review of the file serving, the block's `data`, public pages and the routes found no fault. Still left open, in the [web notes](notes/web.md#plugins): while a page of another workspace opens, the blocks of a plugin the first workspace offers may draw until the second's list comes in.

## Plugin uploads

Purpose: the instance admin installs and removes plugins from the admin screen, with no restart, once the operator allows it, and the guide offers the official plugins as zips to download (ADR 0036). Plugin authors then share their own without a pull request here.

The stage comes before the rest of V2, with its own numbering: a session takes its first unchecked step before V2's.

- [x] Step U1: the library reloads. `AppState` holds the library behind a lock that a reload swaps whole, `Library::load` serves both startup and reload, and every reader takes one snapshot per request. Done when a test sees a version folder added after start serve after a reload, while a request holding the old library still answers from it.
- [x] Step U2: unpacking. `plugins::install` takes a zip file and the data folder, and `plugins::remove` one version, with the rules of ADR 0036: layout (root or one top folder), entry and size limits counted while reading, refused names and links, left-out extensions, startup manifest rules plus the installed, built-in and family checks, a temporary folder renamed at the end. Reuses the streamed reading of the Markdown import. Done when a unit test per refusal shows nothing written, and a valid archive gives the same folder a copy by hand would.
- [x] Step U3: routes and variable. `CADOCS_PLUGIN_UPLOAD` in `Config` and `OPERATIONS.md`, with its warning. `POST /admin/plugins` (the zip as the body, `current_password` or a fresh session, rate limited, its own body limit) and `DELETE /admin/plugins/{id}/{version}`, both `404` while the variable is unset and both followed by a reload. `GET /admin/plugins` adds `upload` and every installed version, so the screen can remove one. `API.md`, the rows of `PERMISSIONS.md` and its sentence about installing, the permission matrix tests. Done when the matrix covers both routes with the variable on and off.
- [x] Step U4: backup. `cadocs backup` and `restore` copy `plugins/`, and the Operate page of the guide says so. Done when a restore test brings back an installed plugin that serves.
- [x] Step U5: the screen. In the instance admin's `plugins`: a drop zone with a button to pick the file, the password prompt, each refusal shown with its rule, the versions of each plugin with `remove`, and, while the variable is unset, the sentence that names it. Brut components, catalogue entries in `en.ts` and `fr.ts`, release notes. Done when an end-to-end test uploads a higher version of `progress`, sees it serve in a new tab without a restart, removes it and sees the built-in one back.
- [x] Step U6: official plugins and the catalogue. `plugins/` at the repository root, a server test that loads it as a library and fails on any skipped version, a guide script that zips each plugin into `guide/public/plugins/` and the data of a catalogue page (name, family, version, what it does, the zip), with the built-in plugins listed as included. Done when the guide builds the page and a zip it serves installs through the screen.
- [x] Step U7: guide pages. Install plugins from the screen, with screenshots, turning uploads on (the variable, the Docker setup with a writable `plugins/`, the risk), packaging a plugin as a zip for its authors, and `PLUGINS.md#installing` updated for both ways. Done when a reviewer that did not write it installs a catalogue plugin by following the guide alone.
- [x] Step U8: exit review. Each exit criterion below checked, a security review of the archive handling and the routes, binary size and RSS thresholds.
- [x] Step U9: say what a plugin does. The manifest's `description` becomes `{ en, fr }` like `name`, checked at load (a string of step U6 still loads, as both languages), carried in the installed plugin object, and shown under the name in the admin, account and workspace lists; the four official manifests say what they do and how to use them. The admin's `plugins` section links to the guide's catalogue, uploads on or off. Done when a server test covers both forms and their limits, and an end-to-end test sees a description and the link on the admin screen.
- [x] Step U10: a plugin text in the top bar. `cadocs.status({ render })` in plugin API `1`: `render(page)` returns a short string shown as plain text beside the sync status of the open page, called when it opens, on a title change and at most every 300 ms on a document change, in load order; one that throws shows nothing and logs once. `word-count` 1.1.0 uses it instead of its button and shortcut, and the guide says so. Done when an end-to-end test sees the count follow typing without a reload, and another sees a throwing `render` leave the editor working.

Exit criteria:

- [x] With the variable unset, no route installs or removes code, and the screen names the variable.
- [x] An archive that leaves its folder, holds a link, passes a limit, repeats an installed or built-in version, or changes a plugin's family is refused and writes nothing, each with its test.
- [x] An install serves new page loads without a restart, and removing the serving version brings back the one below it, with an end-to-end test.
- [x] Backup and restore carry the plugins installed from the screen.
- [x] The guide lists the official plugins with a zip each, and someone with only the guide installs one.
- [x] The binary size and the RSS thresholds of the MVP still hold.

Exit criteria met: with `CADOCS_PLUGIN_UPLOAD` unset both routes answer `404` before any session check (permission matrix) and the screen names the variable; each refused archive, a NUL in a name added by the exit review, writes nothing, each with its test; an install serves new page loads and a removal brings back the version below, end to end; a restore brings back the installed plugins; a reviewer installed `word-count` from the guide alone; the binary is 21.2 MB and the MVP RSS thresholds hold ([ARCHITECTURE.md](ARCHITECTURE.md#plugin-uploads-results)). The exit review also made the screen name the plugin zip limit of 10 MiB instead of the import one. Left open in [server notes](notes/server.md): a crash mid-install leaves `data/.plugin-<hex>` behind, and a writable folder mounted over `plugins/` apart from the data folder makes installs fail, as the guide warns.

## V2

Purpose: larger deployments and finer control.

Scope:

- Page-level restrictions (ADR 0009)
- PostgreSQL store (ADR 0002)
- Audit log
- Public API tokens and webhooks
- An MCP server on those tokens, so that an assistant such as Claude reads, searches and writes pages with a person's permissions, where the team sees and edits them (asked after V1.1). cadocs runs no model itself, so AI features stay out of scope
- Page labels
- Embeds through iframes, with an allow-list that fits the CSP
- Attachment text extraction for search, if memory allows

The PostgreSQL store comes last, so that every table of the stage is written once before it has two implementations.

- [ ] Step 92: page labels. `page_labels`, labels on a page, a filter in the tree and in search.
- [ ] Step 93: audit log, storage. `audit_log` table, entries written by the sensitive handlers, plugin installs and removals among them (ADR 0036), purge by a job.
- [ ] Step 94: audit log, screen. The instance admin view with its filters.
- [ ] Step 95: page restrictions, rules. Model, store and the rules of `cadocs-core` (ADR 0009: a restriction only narrows access).
- [ ] Step 96: page restrictions, reading paths. Tree, search, WebSocket, and sockets closed through `access_changed`.
- [ ] Step 97: page restrictions, the rest. Exports, public shares, backlinks, notifications, and the screen.
- [ ] Step 98: API tokens. `api_tokens`, creation, scope, revocation, REST authentication.
- [ ] Step 99: webhooks. `webhooks` table, signed payloads, delivery by a job with retries, the screen.
- [ ] Step 100: MCP server on API tokens: read, search and write pages with the person's permissions.
- [ ] Step 101: embeds through iframes with an allow-list that fits the CSP, as the first official content plugin of the catalogue, not built in (ADR 0036).
- [ ] Step 102: attachment text extraction. Measure the memory first, and go further only if the thresholds hold.
- [ ] Step 103: PostgreSQL, the store abstraction, with no change of behaviour on SQLite.
- [ ] Step 104: PostgreSQL, the implementation, passing the same test suite.
- [ ] Step 105: migration from SQLite to PostgreSQL, a tool, its documentation and its test.
- [ ] Step 106: exit review. RSS thresholds on SQLite, permission matrix, security.

Left open by earlier stages, to place among the steps above:

- OIDC checked by hand against two real providers (the open exit criterion of V1).
- OIDC beyond RS256 and for accounts with no password.
- Keyboard moves in the tree.
- A passkey login tells whether a credential id exists.
- The people search's limiter answers before its role check.

Steps 95 to 97 and 103 to 105 may be cut further once their specification is written.

Exit criteria:

- [ ] Page restrictions apply to the tree, search, WebSocket, exports and shares, with tests for each.
- [ ] The PostgreSQL store passes the same test suite as SQLite.
- [ ] Migration from SQLite to PostgreSQL is documented and tested.
- [ ] RSS thresholds still hold on the SQLite build.

## Guide

Purpose: a user guide in `guide/`, a VitePress site published on GitHub Pages, for those who run, administer and use cadocs (ADR 0035). `docs/` stays the design for those who build it.

The stage runs alongside V2, with its own numbering. A session works on it when asked for the guide, and then takes its first unchecked step. A guide step changes no product code. Its review checks each claim of the new pages against the code and `docs/`, and each command and example by running it.

Sections of the site: **Install** (run it), **Configure** (variables, mail, sign-in, files), **Operate** (backups, upgrades, security, troubleshooting), **Administer** (instance and workspace admins), **Use** (pages and the editor), **Extend** (plugins).

- [x] Step G1: scaffold. `guide/` with VitePress, the Brut theme (tokens, IBM Plex), the home page, a sidebar of the six sections with one placeholder page each, one `@include` from `OPERATIONS.md` by heading to settle the include syntax, `guide/CLAUDE.md` (audience, tone, page layout, the one-source rule), `docs/notes/guide.md`, the commands in the root `CLAUDE.md`. Done when `npm --prefix guide run build` passes with dead links failing it.
- [ ] Step G2: CI and publishing. `ci.yml` builds the guide when `guide/` or `docs/` change, `npm-audit` covers `guide/`, a `guide.yml` workflow publishes to GitHub Pages on a `v*` tag and by hand from a tag, actions pinned by commit. Done when the placeholder site is online and the README links to it. Status: workflows written, Pages set to deploy from Actions with a `v*` tag rule on `github-pages` (2026-12-06); no tag holds `guide.yml` yet, so the box waits for the first release tag after `guide` is merged.
- [x] Step G3: screenshots. A script in `guide/` that starts `target/release/cadocs` on a temporary data folder, seeds a workspace through the API and captures named screens with Playwright, in light and dark, into `guide/public/screens/`. It takes the end-to-end lock. Done with one screen captured and shown on the home page.
- [x] Step G4: Install. Quick start with Docker Compose, the binary from a release, building from source, first-run setup, reverse proxy examples (Caddy, nginx) with WebSocket and TLS, sizing. Done when a fresh reviewer, in a container, reaches the first page by following it alone.
- [x] Step G5: Configure. Every variable, included from `OPERATIONS.md`, then task pages: public URL and binding, mail, OIDC, S3, installing plugins in the library.
- [x] Step G6: Operate. Backup and restore, upgrades, the security checklist, security headers, failure behaviour, troubleshooting by symptom (WebSocket closed behind a proxy, mail not sent, login refused).
- [x] Step G7: Administer. Instance admin (people, settings, plugins), workspace admin (spaces, roles, groups, invitations, public shares, content plugins), and the access rules of `PERMISSIONS.md` in plain words.
- [x] Step G8: Use, the editor. Blocks, the slash menu, Markdown shortcuts, tables, callouts, math, diagrams, code, mentions, links between pages.
- [x] Step G9: Use, the rest. The page tree, collaboration and carets, comments, notifications, search, history and revisions, templates, imports and exports, the account (password, passkeys, language, theme).
- [x] Step G10: Extend. Plugin authoring included from `PLUGINS.md`, a worked example of each family, built-in plugins.
- [x] Step G11: exit review. Each exit criterion below checked, the README and `OPERATIONS.md` point to the guide for tasks.

Exit criteria:

- [x] Someone with only the guide installs cadocs behind a proxy, configures mail, creates a workspace and invites a person (followed by a reviewer that did not write it).
- [x] Every configuration variable and every settings screen has its place in the guide, the variables included from `docs/`, not copied.
- [ ] The build fails on a dead link, and the site is published from each release tag. Status: the build fails on a dead link (step G1); publishing waits for step G2.

## Out of scope for now

- Horizontal scaling (ADR 0006)
- Native mobile applications
- Offline-first editing beyond what Yjs provides during a short disconnection
- AI features
- Databases and Kanban views (Docmost's Bases)
- Synced blocks and presentation mode
- LDAP, SAML and SCIM. OIDC covers single sign-on
- Draw.io and Excalidraw: the first depends on a third-party service, the second is heavy in the browser
- Page icons and emoji: the Brut design system rules them out
