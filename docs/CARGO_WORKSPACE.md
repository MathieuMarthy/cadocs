# Cargo workspace

## Structure

```
cadocs/
├── Cargo.toml                workspace, shared dependency versions, release profile
├── crates/
│   ├── cadocs-core/          domain types and permission rules, no I/O
│   ├── cadocs-store/         store traits and the SQLite implementation, migrations
│   ├── cadocs-collab/        DocRegistry, rooms, y-sync, persistence loop
│   ├── cadocs-content/       Yjs ↔ AST ↔ Markdown, HTML, text (MVP)
│   ├── cadocs-search/        stemming and indexing (MVP)
│   ├── cadocs-files/         FileStore trait, local disk, S3 feature (MVP)
│   ├── cadocs-jobs/          worker and job handlers (MVP)
│   ├── cadocs-mail/          Mailer trait, the SMTP client and the outbox (ADR 0026)
│   ├── cadocs-server/        the binary: config, HTTP, WebSocket, embedded assets
│   └── cadocs-bench/         y-sync load client, dev tool only
├── web/                      Vite, Svelte and TipTap front end
├── guide/                    user guide, a VitePress site (ADR 0035)
├── bench/                    RSS benchmark
└── docs/
```

`cadocs-core` depends on nothing heavy, so permission tests compile and run quickly. `cadocs-store` uses it for the last owner and last instance admin checks, which must run inside a transaction. `cadocs-collab` knows the store only through a trait, so it can be tested with an in-memory store. Only `cadocs-server` knows about axum.

`cadocs-server` embeds `web/dist`, which is not committed. Build the front end first (`npm --prefix web ci && npm --prefix web run build`), otherwise the binary serves no page and the build prints a warning. Debug builds read the folder at run time.

`cadocs-bench` is outside `default-members`, so a plain `cargo build --release` does not build it. Built together, its dependency features would unify into the server's and change the shipped binary. Use `--workspace` for tests and clippy, and `-p` to build it.

A new crate comes only when its stage needs it, and the split may shrink if a crate turns out too small to justify itself.

## Selected crates

Costs are qualitative until measured. "Binary" is the effect on the release binary, "RAM" the effect at run time.

### In the server

| Crate | Why | RAM | Binary |
| --- | --- | --- | --- |
| `tokio` | Async runtime, required by axum and sqlx. Features limited to what is used | Low, set by worker count | Medium |
| `axum` (`http1`, `json`, `tokio`, `ws`, no default features) | Same stack as uptime-monitoring. Thin layer over hyper | Low. Socket buffers are set to 4 KiB each way instead of 128 KiB | Medium |
| `yrs` (`sync` feature, so observers are `Send`) | Yjs port, the core of ADR 0003. Includes sync and awareness | Scales with loaded documents | Medium |
| `sqlx` (`sqlite`, `runtime-tokio`, `migrate`, `macros` for `migrate!`, no default features) | Async SQLite with embedded migrations, path to PostgreSQL | Each connection has a thread and a page cache, bounded by pool size | Medium, bundled SQLite included |
| `rust-embed` (no `mime-guess`: the build produces six file types) | Static front end in the binary, as in uptime-monitoring | None until served (file-backed) | Size of the assets |
| `tracing`, `tracing-subscriber` (`env-filter`) | Structured logs | Low | Low |
| `thiserror` | Typed errors in the library crates | None | None |
| `anyhow` | Error context in the binary and tools | None | Low |
| `serde` (`derive` in the server), `serde_json` | Checking that awareness states are JSON, and the REST bodies. Already pulled in by yrs | None extra | None extra |
| `argon2` (`alloc`, `getrandom`, `password-hash`) | Password hashing at OWASP settings | 19 MB per hash, one at a time, unmapped when it ends (ADR 0023) | With the next two rows, 0.4 MB in all, routes included |
| `sha2`, `subtle`, `getrandom` | Session tokens, their hash and constant-time CSRF comparison. `sha2` and `getrandom` were already in the tree through `rust-embed` and `tempfile` | None | See `argon2` |
| `uuid` (`std`, `v7`) | Sortable ids | None | See `argon2` |
| `pulldown-cmark` (no default features), MIT | Markdown import in `cadocs-content` (ADR 0008). Its `html` and `getopts` features are off: HTML comes from the AST, and there is no binary | Low: a pull parser, nothing kept after an import | Low. In the server since step 18 |
| `bytes`, `futures-util` (`alloc` in `cadocs-files`), `percent-encoding` | The streams of `FileStore`, and the file name of an upload. All three were already in the tree through axum, so they add no code | None | None |
| `tokio` `fs` and `io-util` features | Files on disk in `cadocs-files`, through the blocking pool | A buffer per upload or download in progress, up to a chunk of the body | Low |
| `rust-stemmers`, MIT and BSD-3-Clause | Snowball stemmers for the 18 languages a workspace accepts, in `cadocs-search` (ADR 0007). Its `serde` dependency was already in the tree | A stemmer is a function pointer; the work buffer lives for one word | See step 18 in [benchmark notes](notes/benchmark.md) |
| `tokio` `sync` feature in `cadocs-store` | `Notify`, so a write that adds a job wakes the worker. Already compiled for the other crates | None | None |
| `zstd` (no default features: no legacy formats, no dictionary builder), MIT and BSD-3-Clause | Revision states, compressed at level 3 in `cadocs-jobs`. Bundles the C library | A compression or decompression context per call, sized to the input, freed after it | See step 19 in [benchmark notes](notes/benchmark.md) |
| `async_zip` (`tokio` and `deflate`), MIT | Zips of pages and their attachments, exported as they are sent and imported from a scratch file. Exports store entries; imports also inflate deflated ones (ADR 0029), which brings `async-compression`, `compression-codecs`, `compression-core`, `flate2` and `miniz_oxide`. Brings `crc32fast`, `futures-lite`, `pin-project` and `tokio-util` | A 64 KiB pipe per export in progress; an import parses at most a 1 MiB directory, checked before parsing, and holds one inflate state while it reads an entry | See step 20 in [benchmark notes](notes/benchmark.md) |
| `base64` 0.22 (`alloc` only), MIT or Apache-2.0 | Comment anchors, two Yjs relative positions, travel as base64 strings in JSON (ADR 0012) | None | None: sqlx already links this version |
| `tokio-util` (`compat`, `io`), `tempfile` in `cadocs-files`, `futures-util` `io` | Bridging async_zip's `futures` traits to tokio, reading a stream into a body, and the anonymous scratch file of an import, in `data/tmp`. `tempfile` was already in the tree | None | Low |
| `serde_json` in `cadocs-store` | Revision authors stored and read as JSON arrays. Already in the tree | None | None |
| `rusty-s3` 0.12 (`full`, `rustcrypto`), BSD-2-Clause, with `jiff` 1 and `url` at its own versions. It parses with `instant-xml`, which replaced the `quick-xml` of 0.8 and its two advisories | S3 signatures and listing parsing, with no I/O of its own (ADR 0020). Only with the `s3` feature | None at rest | With the next row, 2.7 MB in a release binary, and nothing in a default build |
| `reqwest` 0.13 (`rustls-no-provider`, `rustls-native-certs`, `stream`, no default features), MIT or Apache-2.0 | Sends the S3 requests, with rustls and `ring`, installed as the process default before the client is built (0.13 otherwise wants `aws-lc-rs`), the system roots and streamed bodies. Only with the `s3` feature | 1.4 MB of idle RSS once linked, 2.7 MB with S3 in use: the system roots and a pool of at most 2 idle connections (see step 20b in [benchmark notes](notes/benchmark.md)) | See `rusty-s3` |
| `lettre` 0.11 (`builder`, `smtp-transport`, `tokio1-rustls`, `ring`, `rustls-native-certs`, no default features: no pool, no `hostname`, no `native-tls`), MIT | The SMTP client of `cadocs-mail` (ADR 0026), in every build. Brings rustls with `ring` and the system roots, as `reqwest` does in the S3 build, and `url` with `idna`, `nom`, `email_address`, `email-encoding`, `quoted_printable` (0BSD), `mime`, `httpdate`, `async-trait` | 0.5 MB of idle RSS with mail off, 1.3 MB with a relay set: the system roots are read for each TLS connection, and nothing stays connected (step 28 in [benchmark notes](notes/benchmark.md)) | 1.7 MB |
| `hmac` 0.12, `sha1` 0.10, `data-encoding` (`alloc`), all MIT or Apache-2.0 | The codes of an authenticator app (RFC 6238, step 47) and the base32 of its secret and recovery codes. `sha1` 0.10, `digest` 0.10 and `data-encoding` were already in the binary through axum and tungstenite, so only `hmac` 0.12 is new, a few KB. The `s3` build then has `hmac` 0.12 beside the 0.13 of `rusty-s3`. When axum moves to `sha1` 0.11, move both to 0.11 and 0.13 | None: one HMAC per code checked | A few KB |
| `hyper` (`client`, `http1`), `hyper-util` (`tokio`), `http-body-util`, `tokio-rustls` (`ring`), `rustls-native-certs`, `ring` (`alloc`), `url`, all MIT, Apache-2.0 or ISC | The OIDC client of `oidc.rs` (ADR 0028): one connection per request, the system roots read for each, RS256 checked with `ring`. All were already in the binary through axum, `lettre` and sqlx: only hyper's `client` code is new | None at idle: nothing is cached between logins, anonymous RSS unchanged | 0.4 MB with the routes and checks |
| `socket2` 0.6 (`all`), MIT or Apache-2.0 | `TCP_USER_TIMEOUT` on accepted sockets (step 55), so a client that never reads is cut. Already in the tree through `lettre`: `all` only adds the Linux socket options | One `setsockopt` per connection | Not measured, a few functions |
| `tungstenite` (no default features) | Only to recognise the frame-limit error behind axum's socket and answer `1009`. Same version as axum's, so it adds no code | None | None |

### Dev tools only

These never reach the server binary.

| Crate | Why |
| --- | --- |
| `tokio-tungstenite`, `futures-util` | WebSocket client in `cadocs-bench` and in integration tests. Same version as axum's, so it is not compiled twice |
| `argon2`, `sha2`, `cadocs-content`, `cadocs-search`, `cadocs-core` in `cadocs-bench` | The MVP seed: the accounts' password hash and session token hashes, and the search index the reindex job would write. The server's own versions and features, so nothing unifies differently. Its few HTTP requests are written by hand over a `TcpStream` instead of bringing an HTTP client |
| `tower` (`util`) | Calling the router directly in tests |
| `tempfile` | Temporary databases and data folders in tests |
| `bytes` | Building file streams in the attachment tests |
| `axum` (`query`) in `cadocs-files` | The in-memory S3 of the S3 store tests |
| `cadocs-mail` with its `fake` feature | `FakeRelay`, a plain text SMTP server that keeps what it is sent, for the tests of `cadocs-mail` and of the binary |

`web/` has two npm dev dependencies for the same purpose: `@playwright/test` (Apache-2.0) for the browser tests, and `@types/node` to type-check them. Neither reaches `web/dist`. `svelte` (MIT) is a runtime dependency of the shell, and `@sveltejs/vite-plugin-svelte` (MIT) a build dependency. `uqr` (MIT, no dependencies) draws the QR code of an authenticator app's setup, in a 10 KB chunk the account screen loads only when a setup starts. The shell is about 73 KB of JavaScript, 26 KB compressed, and TipTap stays in a chunk that only a page loads.

`guide/` has its own `package.json`, with only dev dependencies: `vitepress` (MIT) and the two `@fontsource` IBM Plex packages `web/` uses. Nothing in it reaches `web/dist` or the binary.

The editor adds, all MIT except `highlight.js` (BSD-3-Clause): the TipTap block packages of its registry (most already pulled in by `@tiptap/starter-kit`), `@tiptap/suggestion` for the slash menu (with `@floating-ui/dom`), `@tiptap/extension-code-block-lowlight` with `lowlight` and `highlight.js` (18 languages registered in `web/src/editor/code.ts`), `@tiptap/extension-table` and `@tiptap/extension-details`. `katex` (MIT) and `mermaid` (MIT; its dependencies MIT, ISC, BSD, Apache-2.0, Unlicense, MPL-2.0 or Apache-2.0, and `elkjs` under EPL-2.0 or GPL-3.0-or-later) draw formulas and diagrams (step 43). Neither is in the page chunk: `web/src/editor/math.ts` imports KaTeX with its style sheet on the first formula shown (about 260 KB of JavaScript and 34 woff2 fonts, the `ttf` and `woff` copies dropped by `vite.config.ts`), and Mermaid on the first diagram (about 5 MB over many chunks, which load one diagram type at a time; `elk` alone is 1.5 MB). They make most of `web/dist` and so of the binary, and none of it reaches the server's memory unless served. Mermaid takes the same `katex`, pinned to a version its range accepts so the bundle holds one copy. Callouts, links to pages, the table of contents and the `plugin` node are our own (`blocks.ts`, `pagelink.ts`). `@tiptap/extension-table-of-contents` was left out: it writes an id onto every heading, which each tab would write into the shared document. The page chunk is about 738 KB, 234 KB compressed (Mail stage), and none of it reaches the server's memory.

### Planned

None for now: TOTP (step 47) and OIDC (ADR 0028) were written over crates already in the binary.

Fractional indexing, rate limiting, the data folder lock (`std::fs::File::try_lock`) and parsing `CADOCS_PUBLIC_URL` (`http::Uri`) are small enough to write without a dependency.

## Rejected crates

| Crate | Reason |
| --- | --- |
| `yrs-axum`, `y-sync`, `yrs-warp` | Superseded by `yrs::sync`, and they hide the hooks we need (ADR 0003) |
| `tantivy` | Second index and memory footprint, FTS5 is enough (ADR 0007) |
| `diesel`, `sea-orm` | ORM machinery for a small set of hand-written queries |
| `redis`, `apalis` | Replaced by the in-process design (ADR 0006) |
| `aws-sdk-s3` | Very large dependency tree (ADR 0005) |
| `openidconnect`, `jsonwebtoken`, `reqwest` outside the `s3` build | OIDC needs three requests and one RS256 check, which the hyper, rustls and ring already linked do (ADR 0028) |
| `async-graphql` | REST covers the need |
| `actix-web` | Fine, but axum shares the tokio and tower ecosystem already in use |
| `mimalloc`, `jemallocator` | glibc and `malloc_trim` hold the targets (ADR 0015). mimalloc was measured and lost, jemalloc was not needed |

## Release profile

```toml
[profile.release]
lto = true
codegen-units = 1
strip = true
opt-level = 3
```

These are the settings of uptime-monitoring. `panic = "abort"` would drop the unwinding tables, but unwinding is load-bearing: yrs can panic on crafted frames, and `cadocs-collab` catches that with `catch_unwind` to close one socket instead of losing a room. Abort would turn such a frame into a server crash, so it stays off until yrs is hardened or frames are validated first. yrs can also segfault on crafted frames, which no setting covers ([ARCHITECTURE.md](ARCHITECTURE.md#limits-accepted-by-design)).

`[profile.dev.package.yrs]` turns off debug assertions and overflow checks for yrs alone, so tests exercise what the release binary does with crafted frames.
