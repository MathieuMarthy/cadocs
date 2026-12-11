# ADR 0036: Plugin uploads by the instance admin, with no restart

Status: accepted

## Context

ADR 0016 keeps plugin code out of the admin interface: only someone with access to the server installs it, in `data/plugins/`. ADR 0034 reads that library at startup only. Installing a plugin therefore takes a shell on the server, a copy and a restart. People who run cadocs on a small host want to install a plugin from the admin screen, their own or one from the guide's catalogue, and plugin authors want to share one without a pull request to this repository.

The risk ADR 0016 named still holds. A plugin's JavaScript runs on the instance origin with each user's session, so whoever installs one reaches every account that loads it.

## Decision

**The operator opts in.** `CADOCS_PLUGIN_UPLOAD`, unset by default. Set to `true`, it lets the instance admin install and remove plugin versions from the admin screen. Unset, those routes answer `404`, and the screen names the variable that turns them on. The operator, who has server access, decides that an admin session is enough to install code. Otherwise the bar of ADR 0016 stays.

**A fresh proof of identity.** Installing and removing take `current_password`, or a fresh session for an account with none, as `POST /me/passkeys` does, and are rate limited. A stolen session cookie alone installs nothing.

**The archive.** One zip of at most 10 MiB holds one plugin version, with `plugin.json` at its root or in a single top folder, as a GitHub archive has it. The server streams the body to a temporary file, as the Markdown import does, then unpacks it into a temporary folder of the data folder, outside `plugins/`:

- At most 500 entries and 50 MiB unpacked, counted while reading, never taken from the archive's headers.
- An entry that is a link, or whose name is absolute, holds an empty, `.` or `..` segment, or a backslash, refuses the whole archive.
- A file with an extension ADR 0034 does not serve is left out, so a `README.md` or a `LICENSE` does no harm.
- The manifest is checked with the startup rules. Also refused: a version already installed, a version a built-in plugin has, and a family that differs from the installed versions of that `id`, since an id never changes family.

The folder is then renamed to `plugins/<id>/<version>/`, so a version is either whole or absent. A refusal writes nothing and names the rule it broke, as the log does at startup.

**No restart.** The server holds the library behind a lock. An install or a removal reads the folders again, as startup does, and swaps the library whole. Requests in flight keep the one they took. Nothing on the server holds a plugin's state, so this reload is all a new version needs. A page load after it gets the new library. A tab already open keeps the code it loaded until it reloads, as ADR 0034 has it for an upgrade on disk. A newly installed content plugin is offered by no workspace until an admin offers it, so no event is sent.

**Removal.** One version at a time, from disk only: a built-in version cannot be removed. Removing the serving version is the way back to the one below it, or to none (ADR 0034). A tab still running the removed version can miss the files it loads lazily, and its blocks then show their `text` (ADR 0016).

**Backup.** A plugin installed from the screen is part of the instance, so `cadocs backup` and `cadocs restore` copy `plugins/` too.

**Docker.** The guide mounts `./plugins` read-only over the volume's folder. Uploads need a writable `plugins/`: an install into a read-only folder fails with an error that names it, and the guide says which setup to pick.

**Changes made by hand.** A folder copied in or deleted on the server is still read at the next start only. The reload follows the routes that change the folder, nothing watches it.

**Official catalogue.** Plugins the project maintains without embedding them live in `plugins/` at the repository root, one folder per `id` holding its current version. The guide's build zips each into `guide/public/plugins/<id>-<version>.zip` and lists them on a catalogue page, beside the built-in plugins, which need no install. A server test loads that folder as a library and fails if it skips any version. The catalogue is published with the guide, from release tags (ADR 0035). Plugins by other authors are not listed: they publish their own zips.

## Consequences

- With the variable set, an instance admin who knows their password can run code in every user's browser. The operator accepts that by setting it, and `OPERATIONS.md` says so beside the variable.
- An install serves the next page loads at once and costs one read of the manifests, a few hundred bytes each.
- No new dependency: `async_zip` reads the archive, as for the Markdown import.
- The audit log (V2) records installs and removals.
- ADR 0016's rule that the admin interface never accepts code now holds only while the variable is unset. ADR 0034's restart now applies only to changes made by hand.
- An official plugin ships with a guide release, so with a cadocs release tag.

## Rejected alternatives

- **Uploads on by default.** A stolen admin password would then be enough on every instance, below the bar ADR 0016 set.
- **Signed plugins only.** Authors would need a key the project trusts, which brings back the review this change removes.
- **A catalogue the server fetches.** The server would need outbound access and an index to trust. A zip the admin downloads from the guide is the same file, with neither.
- **A restart after each install, announced on the screen.** Plugins hold no server state, so reading the manifests again is enough, and a restart from the web would need a supervisor the binary does not have.
- **Watching the folder.** Still rejected, as in ADR 0034.
