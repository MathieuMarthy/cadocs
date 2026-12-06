# ADR 0035: User guide with VitePress, in the repository

Status: accepted

## Context

`docs/` is written for the people and agents who build cadocs: design, wire protocol, schema, decisions, lessons. Those who run or use cadocs need something else: how to install it, configure it, administer a workspace, write a page. Today they get the README and `OPERATIONS.md`, a reference written for developers. The facts the guide needs live in this repository and change with the code, a configuration variable or a screen at a time.

## Decision

**A static site built with VitePress, in `guide/`.** It has its own `package.json`, so the guide's dependencies never reach `web/` or the binary. Nothing in it is embedded or served by cadocs.

**English only,** like the rest of the repository.

**One source per fact.** Reference material that already lives in `docs/` (the configuration variables of `OPERATIONS.md`, the plugin authoring of `PLUGINS.md`) is pulled into the guide with VitePress's `<!--@include: -->`, by heading or region, never copied. The guide adds what `docs/` lacks: tasks in order, examples, screenshots, plain words for the people who use cadocs.

**Brut theme.** The VitePress default theme, restyled with `web/src/tokens.css` and IBM Plex from `@fontsource`, served by the site itself (ADR 0004).

**Published on GitHub Pages from release tags,** so the site describes the latest release and not unreleased work on `main`. A manual run republishes it from a tag, for a fix to the text between releases. CI builds it on every change to `guide/` or `docs/`, and the build fails on a dead link.

**Steps numbered apart,** `G1`, `G2`, and so on in [ROADMAP.md](../ROADMAP.md#guide), so the guide runs alongside V2 without renumbering it.

## Consequences

- A change to a configuration variable in `OPERATIONS.md` reaches the guide with no second edit. A change to a screen still needs its page and screenshot updated, which the step that changes the screen does.
- The guide adds a Node build to CI, separate from the binary's. It does not touch the RAM or the binary size.
- VitePress (MIT) is a development dependency of `guide/` only, compatible with AGPL-3.0 (ADR 0010).

## Alternatives rejected

- **A separate repository.** The guide would fall behind the code, and a session writing it could not check a claim against the code without being pointed at a second checkout.
- **mdBook.** Rust, light, but its theme is harder to bring to Brut, and it has no include by heading.
- **Starlight.** Comparable, but it brings Astro on top, for features the guide does not need.
- **A cadocs instance hosting its own guide.** Good as a demonstration, but the content would not be versioned with the code and the guide would need a server.
