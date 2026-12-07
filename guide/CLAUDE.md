# guide

The user guide of cadocs, a VitePress site (ADR 0035). `docs/` is the design, for those who build cadocs; this is for those who run, administer and use it. Steps are `G1`, `G2`... in [ROADMAP.md](../docs/ROADMAP.md#guide). Lessons in [docs/notes/guide.md](../docs/notes/guide.md).

```bash
npm --prefix guide ci && npm --prefix guide run build   # fails on a dead link
npm --prefix guide run dev                              # prints its address, 5173 unless web's dev server holds it
npm --prefix guide run screens                          # after the release build: retakes public/screens/, never beside an e2e run
```

## Audience

Three readers, one per group of sections. **Install, Configure, Operate:** someone who runs a server, knows a shell, Docker and a reverse proxy, and has never read the code. **Administer:** an instance or workspace admin, who works in the interface only. **Use:** anyone who writes pages. **Extend:** a developer writing a plugin.

A page says what the reader does and what they see, never how cadocs does it inside. A design reason belongs in `docs/`, and the page links to it on GitHub only when the reader needs it to choose.

## Tone

Plain English, second person, present tense. Short sentences. The interface's own words, in its own case, in backticks for what is typed and in plain text for what is clicked (`new page`, the `share` button). No marketing, no "simply" or "just".

## Page layout

- One task per page, titled with the task (`Back up and restore`), under its section's folder: `install/`, `configure/`, `operate/`, `administer/`, `use/`, `extend/`. Each section has an `index.md` that says what it covers and links its pages, and an entry in the sidebar of `.vitepress/config.ts`.
- A section's pages go from what most readers need to the details: the common task first, the rare ones after, a full reference such as every variable last. Within a page, the steps come before the included reference.
- A page opens with one paragraph: who it is for and what they get at the end. Then what they need, then numbered steps, each with the command or screen and what they should see. It ends with what to do when it fails, if anything usually does.
- Every command and example is run before it is written down, against the current binary.
- Screenshots come from `scripts/screens.ts`, never by hand. A new one is an entry of its `screens`, named after what it shows, and the page shows both themes: `![what it shows](/screens/<name>-light.png){.light-only}` then the same with `-dark` and `{.dark-only}`. The step that changes a screen retakes them.

## One source per fact

A fact that already lives in `docs/` (a configuration variable, a default, the plugin manifest) is included, never copied:

```md
<!--@include: ../../docs/OPERATIONS.md#server-->
```

`#server` is the slug of a heading of the included file: the include takes what is under that heading, without the heading itself, down to the next heading of the same level or higher. The page sets its own heading. A heading that no longer exists fails the build. When `docs/` lacks a fact the guide needs, add it to `docs/` and include it.
