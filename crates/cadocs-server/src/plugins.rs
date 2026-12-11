//! The plugin library (ADR 0016, ADR 0034): the versions installed in `data/plugins/<id>/<version>/`
//! and those built into the binary, read at startup and again after a change (ADR 0036), and their
//! files served under `/plugins/`.

use std::cmp::Reverse;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path as PathParams, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use cadocs_store::AccountStore;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use rust_embed::{EmbeddedFile, RustEmbed};
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;

use crate::{AppState, session};

/// The plugins built into the binary, laid out as `data/plugins/` is (`docs/PLUGINS.md`).
#[derive(rust_embed::Embed)]
#[folder = "plugins"]
#[allow_missing = true]
pub struct BuiltinPlugins;

/// The plugin API versions this release runs.
const API_VERSIONS: [u32; 1] = [1];
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_NAME_CHARS: usize = 60;
const MAX_KINDS: usize = 20;
const CACHE: &str = "private, max-age=31536000, immutable";
/// What a path segment of an entry address keeps unescaped.
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Version(u32, u32, u32);

impl Version {
    /// Three integers in their shortest form, so that one version has one folder name.
    fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.split('.').map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            (digits && (part == "0" || !part.starts_with('0')))
                .then(|| part.parse().ok())
                .flatten()
        });
        let version = Self(numbers.next()??, numbers.next()??, numbers.next()??);
        numbers.next().is_none().then_some(version)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Content,
    User,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Name {
    pub en: String,
    pub fr: String,
}

/// `plugin.json`. Unknown fields are ignored, so a later field does not break this release.
#[derive(Deserialize)]
struct Manifest {
    id: String,
    version: String,
    family: Family,
    api: u32,
    name: Name,
    js: Option<String>,
    css: Option<String>,
    kinds: Option<Vec<String>>,
    #[serde(default)]
    enabled_by_default: bool,
}

/// An installed version, as the lists show it.
#[derive(Clone, Serialize, Debug)]
pub struct Plugin {
    pub id: String,
    pub version: String,
    pub family: Family,
    /// The plugin API version it was written for, which the web loader checks again.
    pub api: u32,
    pub name: Name,
    pub kinds: Vec<String>,
    pub enabled_by_default: bool,
    pub builtin: bool,
    /// Entry addresses under `/plugins/`.
    pub js: Option<String>,
    pub css: Option<String>,
}

struct Installed {
    plugin: Plugin,
    version: Version,
    /// The canonical folder on disk, or `None` for a built-in version.
    folder: Option<PathBuf>,
    serving: bool,
}

/// What `load` read. The default holds no plugin.
pub struct Library {
    installed: Vec<Installed>,
    builtin: fn(&str) -> Option<EmbeddedFile>,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            installed: Vec::new(),
            builtin: |_| None,
        }
    }
}

impl Library {
    /// Reads the built-in plugins of `B`, then the folders of `dir`. A version that breaks a rule
    /// is skipped with a log line, and the others still load. A missing `dir` is an empty one.
    pub fn load<B: RustEmbed>(dir: &Path) -> Self {
        let mut installed = Vec::new();
        for path in B::iter() {
            let parts: Vec<&str> = path.split('/').collect();
            let [id, version, "plugin.json"] = parts[..] else {
                continue;
            };
            let place = format!("built-in plugin {id}/{version}");
            let read = B::get(&path)
                .ok_or_else(|| "no plugin.json".to_owned())
                .and_then(|file| {
                    check(id, version, &file.data, |entry| {
                        B::get(&format!("{id}/{version}/{entry}")).is_some()
                    })
                });
            match read {
                Ok((plugin, version)) => installed.push(Installed {
                    plugin: Plugin {
                        builtin: true,
                        ..plugin
                    },
                    version,
                    folder: None,
                    serving: false,
                }),
                Err(rule) => tracing::warn!("{place} skipped: {rule}"),
            }
        }
        for (folder, id, version) in version_folders(dir) {
            let place = format!("plugin folder {}", folder.display());
            match read_folder(&folder, &id, &version) {
                Ok(_)
                    if installed
                        .iter()
                        .any(|built| built.plugin.id == id && built.plugin.version == version) =>
                {
                    tracing::warn!("{place} skipped: a built-in plugin has this version");
                }
                Ok((plugin, version, folder)) => installed.push(Installed {
                    plugin,
                    version,
                    folder: Some(folder),
                    serving: false,
                }),
                Err(rule) => tracing::warn!("{place} skipped: {rule}"),
            }
        }
        // Highest first, so the first of each id serves and sets the family.
        installed.sort_by_key(|one| (one.plugin.id.clone(), Reverse(one.version)));
        let mut family = None;
        installed.retain_mut(|one| {
            let first = family.as_ref().is_none_or(|(id, _)| *id != one.plugin.id);
            if first {
                family = Some((one.plugin.id.clone(), one.plugin.family));
                one.serving = true;
            } else if family
                .as_ref()
                .is_some_and(|(_, f)| *f != one.plugin.family)
            {
                let Plugin { id, version, .. } = &one.plugin;
                tracing::warn!(
                    "plugin {id}/{version} skipped: its family differs from the highest version's"
                );
                return false;
            }
            true
        });
        for one in installed.iter().filter(|one| one.serving) {
            let Plugin { id, version, .. } = &one.plugin;
            let from = if one.plugin.builtin {
                "built in"
            } else {
                "on disk"
            };
            tracing::info!("plugin {id} serves version {version}, {from}");
        }
        Self {
            installed,
            builtin: B::get,
        }
    }

    /// The serving version of each plugin, sorted by `id`.
    pub fn plugins(&self) -> impl Iterator<Item = &Plugin> {
        self.installed
            .iter()
            .filter(|one| one.serving)
            .map(|one| &one.plugin)
    }

    fn version(&self, id: &str, version: &str) -> Option<&Installed> {
        self.installed
            .iter()
            .find(|one| one.plugin.id == id && one.plugin.version == version)
    }
}

/// The library behind a lock that a reload swaps whole (ADR 0036). A request takes one snapshot
/// with `library` and answers from it, whatever reloads meanwhile. The default holds no plugin.
pub struct Plugins {
    current: RwLock<Arc<Library>>,
    dir: PathBuf,
    load: fn(&Path) -> Library,
    /// Keeps reloads in order, so a slow one cannot swap in a reading older than the last.
    reloading: Mutex<()>,
}

impl Default for Plugins {
    fn default() -> Self {
        Self {
            current: RwLock::default(),
            dir: PathBuf::new(),
            load: |_| Library::default(),
            reloading: Mutex::new(()),
        }
    }
}

impl Plugins {
    /// Reads the library as `Library::load` does, and keeps how to read it again.
    pub fn load<B: RustEmbed>(dir: PathBuf) -> Self {
        let load = Library::load::<B>;
        Self {
            current: RwLock::new(Arc::new(load(&dir))),
            dir,
            load,
            reloading: Mutex::new(()),
        }
    }

    /// The library as it is now, to read once per request.
    pub fn library(&self) -> Arc<Library> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Reads the folders again and swaps the library. It reads the disk: call it off the async
    /// workers.
    pub fn reload(&self) {
        let _order = self
            .reloading
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let fresh = Arc::new((self.load)(&self.dir));
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = fresh;
    }
}

/// Each `<dir>/<id>/<version>/` folder, with its two names. Other entries are ignored.
fn version_folders(dir: &Path) -> Vec<(PathBuf, String, String)> {
    let Ok(ids) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut folders = Vec::new();
    for id in ids.flatten().filter(|entry| entry.path().is_dir()) {
        let Ok(versions) = fs::read_dir(id.path()) else {
            tracing::warn!("plugin folder {} skipped: unreadable", id.path().display());
            continue;
        };
        for version in versions.flatten().filter(|entry| entry.path().is_dir()) {
            let names = (
                id.file_name().into_string(),
                version.file_name().into_string(),
            );
            match names {
                (Ok(id), Ok(name)) => folders.push((version.path(), id, name)),
                _ => tracing::warn!(
                    "plugin folder {} skipped: its name is not UTF-8",
                    version.path().display()
                ),
            }
        }
    }
    folders
}

fn read_folder(
    folder: &Path,
    id: &str,
    version: &str,
) -> Result<(Plugin, Version, PathBuf), String> {
    let root = folder
        .canonicalize()
        .map_err(|error| format!("unreadable, {error}"))?;
    let file = root.join("plugin.json");
    // A pipe or a device would block or never end the read.
    if !fs::metadata(&file).is_ok_and(|meta| meta.is_file()) {
        return Err("no plugin.json file".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(&file)
        .and_then(|opened| opened.take(MAX_MANIFEST_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("plugin.json unreadable, {error}"))?;
    let (plugin, version) = check(id, version, &bytes, |entry| {
        disk_file(&root, entry).is_some_and(|path| path.is_file())
    })?;
    Ok((plugin, version, root))
}

/// Parses a manifest and applies the rules of ADR 0034. `id` and `version` are the folder names,
/// and `exists` tells whether an entry file is in the folder.
fn check(
    id: &str,
    version: &str,
    bytes: &[u8],
    exists: impl Fn(&str) -> bool,
) -> Result<(Plugin, Version), String> {
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err("plugin.json is over 64 KiB".into());
    }
    let manifest: Manifest = serde_json::from_slice(bytes)
        .map_err(|error| format!("plugin.json is invalid, {error}"))?;
    if !valid_id(&manifest.id) {
        return Err(format!(
            "the id {:?} breaks the rule [a-z0-9][a-z0-9-]{{0,39}}",
            manifest.id
        ));
    }
    if manifest.id != id {
        return Err(format!("the id {:?} is not the folder name", manifest.id));
    }
    let parsed = Version::parse(&manifest.version).ok_or_else(|| {
        format!(
            "the version {:?} is not MAJOR.MINOR.PATCH",
            manifest.version
        )
    })?;
    if manifest.version != version {
        return Err(format!(
            "the version {:?} is not the folder name",
            manifest.version
        ));
    }
    if !API_VERSIONS.contains(&manifest.api) {
        return Err(format!("the plugin API {} is not supported", manifest.api));
    }
    for (lang, name) in [("en", &manifest.name.en), ("fr", &manifest.name.fr)] {
        let length = name.trim().chars().count();
        if !(1..=MAX_NAME_CHARS).contains(&length) {
            return Err(format!("the {lang} name is not 1 to 60 characters"));
        }
    }
    for (field, entry, extension) in [("js", &manifest.js, ".js"), ("css", &manifest.css, ".css")] {
        if let Some(entry) = entry
            && (!entry.ends_with(extension) || !safe_path(entry) || !exists(entry))
        {
            return Err(format!(
                "the {field} file {entry:?} is not a {extension} file in the folder"
            ));
        }
    }
    if manifest.js.is_none() && manifest.css.is_none() {
        return Err("neither js nor css is given".into());
    }
    let kinds = match (manifest.family, manifest.kinds) {
        (Family::Content, _) if manifest.js.is_none() => {
            return Err("a content plugin needs js".into());
        }
        (Family::Content, Some(kinds))
            if (1..=MAX_KINDS).contains(&kinds.len())
                && kinds.iter().all(|kind| valid_id(kind)) =>
        {
            kinds
        }
        (Family::Content, _) => {
            return Err("a content plugin needs 1 to 20 kinds, each with the rule of id".into());
        }
        (Family::User, None) => Vec::new(),
        (Family::User, Some(_)) => return Err("a user plugin has no kinds".into()),
    };
    let address = |entry: &String| {
        let path: Vec<_> = entry
            .split('/')
            .map(|segment| utf8_percent_encode(segment, SEGMENT).to_string())
            .collect();
        format!("/plugins/{id}/{version}/{}", path.join("/"))
    };
    let plugin = Plugin {
        id: manifest.id,
        version: manifest.version,
        family: manifest.family,
        api: manifest.api,
        name: manifest.name,
        kinds,
        enabled_by_default: manifest.enabled_by_default,
        builtin: false,
        js: manifest.js.as_ref().map(address),
        css: manifest.css.as_ref().map(address),
    };
    Ok((plugin, parsed))
}

fn valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    (1..=40).contains(&bytes.len())
        && bytes[0] != b'-'
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// A relative path with no empty, `.` or `..` segment and no backslash.
fn safe_path(path: &str) -> bool {
    !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

/// `path` in the canonical folder `root`, once links are resolved, or `None` if it leaves it.
fn disk_file(root: &Path, path: &str) -> Option<PathBuf> {
    let file = root.join(path).canonicalize().ok()?;
    file.starts_with(root).then_some(file)
}

/// The types served, by extension. Any other file is a `404`.
fn content_type(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1 {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        _ => return None,
    })
}

/// `GET /plugins/{id}/{version}/{*path}`: a file of an installed version, to a user only. Every
/// refusal is a `404`, so a missing session tells nothing more than a missing file.
pub async fn serve<S: AccountStore, A>(
    State(state): State<AppState<S, A>>,
    params: Result<PathParams<(String, String, String)>, PathRejection>,
    headers: HeaderMap,
) -> Response {
    let not_found = || StatusCode::NOT_FOUND.into_response();
    // A path that is not UTF-8 is refused like any other.
    let Ok(PathParams((id, version, path))) = params else {
        return not_found();
    };
    if !matches!(session::current(&state, &headers).await, Ok(Some(_))) {
        return not_found();
    }
    let library = state.plugins.library();
    let (Some(installed), true, Some(kind)) = (
        library.version(&id, &version),
        safe_path(&path),
        content_type(&path),
    ) else {
        return not_found();
    };
    let body = match &installed.folder {
        None => match (library.builtin)(&format!("{id}/{version}/{path}")) {
            Some(file) => Body::from(file.data),
            None => return not_found(),
        },
        Some(root) => {
            // As `disk_file` does, without blocking a worker.
            let file = match tokio::fs::canonicalize(root.join(&path)).await {
                Ok(file) if file.starts_with(root) => file,
                _ => return not_found(),
            };
            // Before opening: opening a pipe blocks until a writer comes.
            if !tokio::fs::metadata(&file)
                .await
                .is_ok_and(|meta| meta.is_file())
            {
                return not_found();
            }
            match tokio::fs::File::open(&file).await {
                Ok(file) => Body::from_stream(ReaderStream::new(file)),
                Err(_) => return not_found(),
            }
        }
    };
    let mut response = Response::new(body);
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(CACHE));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(changes: serde_json::Value) -> Vec<u8> {
        let mut manifest = serde_json::json!({
            "id": "kanban",
            "version": "1.2.0",
            "family": "content",
            "api": 1,
            "name": { "en": "Kanban board", "fr": "Tableau kanban" },
            "js": "index.js",
            "kinds": ["board"],
        });
        for (key, value) in changes.as_object().unwrap() {
            if value.is_null() {
                manifest.as_object_mut().unwrap().remove(key);
            } else {
                manifest[key] = value.clone();
            }
        }
        manifest.to_string().into_bytes()
    }

    fn checked(changes: serde_json::Value) -> Result<(Plugin, Version), String> {
        check("kanban", "1.2.0", &manifest(changes), |entry| {
            ["index.js", "style.css", "dir/a b.js"].contains(&entry)
        })
    }

    #[test]
    fn the_built_in_plugins_all_load() {
        let library = Library::load::<BuiltinPlugins>(Path::new("no-such-folder"));
        let plugins: Vec<_> = library
            .plugins()
            .map(|plugin| (plugin.id.as_str(), plugin.family, plugin.builtin))
            .collect();
        assert_eq!(
            plugins,
            [
                ("progress", Family::Content, true),
                ("sepia", Family::User, true),
                ("text-export", Family::User, true),
            ]
        );
    }

    #[test]
    fn a_reload_serves_a_folder_added_after_start_and_keeps_old_snapshots() {
        let dir = tempfile::TempDir::new().unwrap();
        let plugins = Plugins::load::<BuiltinPlugins>(dir.path().to_owned());
        let before = plugins.library();
        let folder = dir.path().join("kanban/1.2.0");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.json"), manifest(serde_json::json!({}))).unwrap();
        fs::write(folder.join("index.js"), "").unwrap();
        assert!(plugins.library().version("kanban", "1.2.0").is_none());
        plugins.reload();
        let after = plugins.library();
        assert!(
            after
                .version("kanban", "1.2.0")
                .is_some_and(|one| one.serving)
        );
        assert!(after.version("progress", "1.0.0").is_some());
        // A request that took the library before the reload answers from it to the end.
        assert!(before.version("kanban", "1.2.0").is_none());
        assert!(before.version("progress", "1.0.0").is_some());
    }

    #[test]
    fn a_valid_manifest_gives_its_entry_addresses() {
        let (plugin, version) =
            checked(serde_json::json!({ "css": "style.css", "extra": 1 })).unwrap();
        assert_eq!(version, Version(1, 2, 0));
        assert_eq!(plugin.js.as_deref(), Some("/plugins/kanban/1.2.0/index.js"));
        assert_eq!(
            plugin.css.as_deref(),
            Some("/plugins/kanban/1.2.0/style.css")
        );
        assert_eq!(plugin.kinds, ["board"]);
        assert!(!plugin.enabled_by_default);
        let (plugin, _) = checked(serde_json::json!({ "js": "dir/a b.js" })).unwrap();
        assert_eq!(
            plugin.js.as_deref(),
            Some("/plugins/kanban/1.2.0/dir/a%20b.js")
        );
    }

    #[test]
    fn each_rule_of_the_manifest_is_checked() {
        let broken = [
            serde_json::json!({ "id": "Kanban" }),
            serde_json::json!({ "id": "other" }),
            serde_json::json!({ "version": "1.2" }),
            serde_json::json!({ "version": "1.02.0" }),
            serde_json::json!({ "version": "1.2.0-beta" }),
            serde_json::json!({ "version": "1.3.0" }),
            serde_json::json!({ "api": 2 }),
            serde_json::json!({ "family": "theme" }),
            serde_json::json!({ "name": { "en": "  ", "fr": "Tableau" } }),
            serde_json::json!({ "name": { "en": "x".repeat(61), "fr": "Tableau" } }),
            serde_json::json!({ "name": { "en": "Board" } }),
            serde_json::json!({ "js": "missing.js" }),
            serde_json::json!({ "js": "style.css" }),
            serde_json::json!({ "js": "../index.js" }),
            serde_json::json!({ "js": "./index.js" }),
            serde_json::json!({ "js": "/index.js" }),
            serde_json::json!({ "js": null, "css": "style.css" }),
            serde_json::json!({ "kinds": null }),
            serde_json::json!({ "kinds": [] }),
            serde_json::json!({ "kinds": ["Board"] }),
            serde_json::json!({ "kinds": vec!["a"; 21] }),
            serde_json::json!({ "family": "user" }),
            serde_json::json!({ "family": "user", "kinds": null, "js": null }),
        ];
        for changes in broken {
            assert!(checked(changes.clone()).is_err(), "{changes} was accepted");
        }
        let user =
            serde_json::json!({ "family": "user", "kinds": null, "js": null, "css": "style.css" });
        assert!(checked(user).is_ok());
        assert!(check("kanban", "1.2.0", b"{", |_| true).is_err());
        let big = vec![b' '; 64 * 1024 + 1];
        assert!(check("kanban", "1.2.0", &big, |_| true).is_err());
    }

    #[test]
    fn ids_and_versions_follow_their_rules() {
        assert!(valid_id("a") && valid_id("my-plugin-2") && valid_id(&"a".repeat(40)));
        assert!(!valid_id("") && !valid_id("-a") && !valid_id(&"a".repeat(41)) && !valid_id("a_b"));
        assert_eq!(Version::parse("0.10.3"), Some(Version(0, 10, 3)));
        for text in [
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.+2.3",
            "1..3",
            "a.b.c",
            "1.2.99999999999",
        ] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
        assert!(Version(1, 10, 0) > Version(1, 9, 9));
    }

    #[test]
    fn a_manifest_that_is_not_a_file_is_skipped() {
        let dir = tempfile::TempDir::new().unwrap();
        let folder = dir.path().join("kanban/1.2.0");
        fs::create_dir_all(&folder).unwrap();
        let manifest = folder.join("plugin.json");
        let fifo = std::process::Command::new("mkfifo").arg(&manifest).status();
        assert!(fifo.unwrap().success());
        let read = |folder: PathBuf| {
            let (done, result) = std::sync::mpsc::channel();
            std::thread::spawn(move || done.send(read_folder(&folder, "kanban", "1.2.0").is_err()));
            result.recv_timeout(std::time::Duration::from_secs(5))
        };
        assert_eq!(read(folder.clone()), Ok(true), "a pipe");
        fs::remove_file(&manifest).unwrap();
        std::os::unix::fs::symlink("/dev/zero", &manifest).unwrap();
        assert_eq!(read(folder), Ok(true), "a device");
    }

    #[test]
    fn unsafe_paths_and_types_are_refused() {
        for path in ["", "a//b.js", "./a.js", "a/../b.js", "..", "a\\b.js", "a/"] {
            assert!(!safe_path(path), "{path}");
        }
        assert!(safe_path("a/b.c.js"));
        assert_eq!(content_type("a.html"), None);
        assert_eq!(content_type("js"), None);
        assert_eq!(
            content_type("x.mjs"),
            Some("text/javascript; charset=utf-8")
        );
    }
}
