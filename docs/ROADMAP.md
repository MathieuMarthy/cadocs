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

- [ ] OIDC works with at least two providers (for example Authentik and Keycloak). The manual check of [OPERATIONS.md](OPERATIONS.md#single-sign-on-oidc) has not been run.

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

Purpose: plugins from an operator library (ADR 0016), released on their own before the rest of V2. Content plugins are offered per workspace, user plugins such as themes and client-side exports are enabled per user, built-in plugins are embedded in the binary. The MVP already holds the safety net, the editor registry (`web/src/editor/registry.ts`), the `plugin` envelope node (`web/src/editor/blocks.ts`, `Block::Plugin` in `cadocs-content`) and the permission rows ([PERMISSIONS.md](PERMISSIONS.md)).

- [x] Step 83: specification, docs only. A new ADR on the manifest (id, version, family `content` or `user`, JS and CSS entry files, the `kind`s of a content plugin, enabled by default, name in English and French, the plugin API version it needs), on which version serves when several are installed, and on the public JS API (register a block with its node view, slash item and initial `data` and `text`; a CSS theme; an export, a button, a shortcut). Done when the ADR is accepted and the routes and tables are written in `API.md` and `DATA_MODEL.md`. Done: ADR 0034, the Plugins routes of `API.md` and three tables, `member_plugins` holding each member's choice.
- [x] Step 84: the library on the server. Read `data/plugins/<id>/<version>/` and the built-in plugins at startup, validate manifests, serve plugin files under `/plugins/` (no path traversal, content types, cache headers, CSP still `'self'`), and an instance admin route that lists installed plugins. Done when invalid manifests and traversal are tested and the idle RSS is reported. Done: `plugins.rs`, `GET /admin/plugins` and `/plugins/`; idle RSS unchanged within the noise, binary +101 KB ([benchmark notes](notes/benchmark.md#costs-per-step)). Pipes, devices and paths that are not UTF-8 are refused too.
- [x] Step 85: user plugins on the server. `user_plugins` table and migration, routes to list them and to enable or disable one for oneself, enabled by default honoured. Done when the permission matrix covers the routes and the upgrade test is green. Done: migration `0029`, `GET /me/plugins` and `PUT /me/plugins/{id}` in `api/plugins.rs`.
- [x] Step 86: content plugins on the server. `workspace_plugins` table: a workspace admin offers an installed content plugin, each member enables it for inserting. A workspace event tells open clients of a change. Done when the permission matrix covers the routes and the event is tested. Done: migration `0030`, `WorkspaceAction::ManagePlugins`, the workspace routes of `api/plugins.rs` and `Event::plugins_changed`.
- [x] Step 87: the web loader and public API. User plugins load at boot (CSS as a `<link>`, JS through `import()`), the API version is checked, and a plugin that throws breaks neither the app nor the editor. Done when browser tests cover a failing plugin. Done: `lib/plugins.svelte.ts`, entries in the page menu, shortcuts on an open page, `api` added to the plugin lists.
- [x] Step 88: content blocks in the editor. The `plugin` node view hands over to the plugin of its `kind`, loaded for every reader as long as the workspace offers it; the slash menu lists only the plugins the member enabled. Read-only pages, revisions and their diff, copies and duplicates, and the fallback once a plugin is no longer offered all work. Done when an end-to-end test shows a block stays intact after its plugin is withdrawn. Done: `lib/pluginblocks.ts`, loaded by the workspace's `Nav`; revisions carry the block's `data` (`to_html`).
- [x] Step 89: screens. Installed plugins in the instance admin, offered plugins in the workspace settings, enabled plugins in the user settings, strings in English and French. Done when an end-to-end test walks the whole flow. Done: a `plugins` section in `Admin.svelte`, `WorkspaceSettings.svelte` and the account (`/account/plugins`). The server now listens for `SIGTERM` before it binds: a stop sent right after `listening` killed it.
- [x] Step 90: built-in plugins and the authoring guide. A CSS-only theme, a client-side export and a small example content block, which also serves as the test fixture. `docs/PLUGINS.md` and the what's new entries. Done when the binary stays under 30 MB and the idle RSS is reported. Done: `sepia`, `text-export` and `progress` in `crates/cadocs-server/plugins/`, `progress` being the fixture of the e2e screens walk; binary 21.05 MB (+38 KB), idle RSS within the noise ([benchmark notes](notes/benchmark.md#costs-per-step)).
- [ ] Step 91: exit review. Security of the file serving, of `data` and of public pages (no plugin code runs there), the RSS thresholds, `COVERAGE.md`.

Exit criteria:

- [ ] No plugin, withdrawn, missing or failing, can delete content or break the editor, with a test for each case.
- [ ] Public pages, exports and search run no plugin code and show the block's `text`.
- [ ] The plugin routes are in the permission matrix over REST.
- [ ] The binary stays under 30 MB and the MVP RSS thresholds hold.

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
- [ ] Step 93: audit log, storage. `audit_log` table, entries written by the sensitive handlers, purge by a job.
- [ ] Step 94: audit log, screen. The instance admin view with its filters.
- [ ] Step 95: page restrictions, rules. Model, store and the rules of `cadocs-core` (ADR 0009: a restriction only narrows access).
- [ ] Step 96: page restrictions, reading paths. Tree, search, WebSocket, and sockets closed through `access_changed`.
- [ ] Step 97: page restrictions, the rest. Exports, public shares, backlinks, notifications, and the screen.
- [ ] Step 98: API tokens. `api_tokens`, creation, scope, revocation, REST authentication.
- [ ] Step 99: webhooks. `webhooks` table, signed payloads, delivery by a job with retries, the screen.
- [ ] Step 100: MCP server on API tokens: read, search and write pages with the person's permissions.
- [ ] Step 101: embeds through iframes with an allow-list that fits the CSP, likely as a built-in content plugin.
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
