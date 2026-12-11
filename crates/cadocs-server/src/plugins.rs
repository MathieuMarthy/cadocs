//! The plugin library (ADR 0016, ADR 0034): the versions installed in `data/plugins/<id>/<version>/`
//! and those built into the binary, read at startup and again after a change (ADR 0036), and their
//! files served under `/plugins/`. The instance admin installs and removes versions from a zip
//! (ADR 0036) when the operator allows it.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::fs;
use std::io::{self, ErrorKind, Read, SeekFrom};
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

use tokio::io::{AsyncReadExt, AsyncSeekExt, BufReader};
use tokio_util::compat::FuturesAsyncReadCompatExt;

use crate::api::markdown::{check_directory, unreadable_zip};
use crate::api::{ApiError, ErrorCode};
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
const MAX_DESCRIPTION_CHARS: usize = 300;
const MAX_KINDS: usize = 20;
/// Entries and unpacked bytes of an uploaded zip (ADR 0036). The bytes are counted as read.
const MAX_UPLOAD_ENTRIES: u16 = 500;
const MAX_UPLOAD_UNPACKED: u64 = 50 * 1024 * 1024;
/// The mode bits of a symbolic link in a zip entry's unix attributes.
const LINK_MODE: u16 = 0o120_000;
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

/// A description is `{ en, fr }`, or one English string as step U6 wrote it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Description {
    Both(Name),
    English(String),
}

/// `plugin.json`. Unknown fields are ignored, so a later field does not break this release.
#[derive(Deserialize)]
struct Manifest {
    id: String,
    version: String,
    family: Family,
    api: u32,
    name: Name,
    description: Option<Description>,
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
    pub description: Option<Name>,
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

    /// Every version of `id`, highest first, as the admin list shows them.
    pub fn versions(&self, id: &str) -> impl Iterator<Item = &Plugin> {
        self.installed
            .iter()
            .filter(move |one| one.plugin.id == id)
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
    /// One install or removal at a time, each checked against the library the last one left.
    changing: tokio::sync::Mutex<()>,
}

impl Default for Plugins {
    fn default() -> Self {
        Self {
            current: RwLock::default(),
            dir: PathBuf::new(),
            load: |_| Library::default(),
            reloading: Mutex::new(()),
            changing: tokio::sync::Mutex::new(()),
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
            changing: tokio::sync::Mutex::new(()),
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

    /// `install`, then a reload. It runs in its own task, so a client that goes away cannot leave
    /// a version on disk that the library does not serve.
    pub async fn install(self: &Arc<Self>, file: tokio::fs::File) -> Result<Plugin, ApiError> {
        let this = self.clone();
        let task = tokio::spawn(async move {
            let _turn = this.changing.lock().await;
            let plugin = install(file, this.data()?, &this.library()).await?;
            let reload = this.clone();
            tokio::task::spawn_blocking(move || reload.reload())
                .await
                .map_err(ApiError::internal)?;
            Ok(plugin)
        });
        task.await.map_err(ApiError::internal)?
    }

    /// `remove`, then a reload, in its own task as `install`.
    pub async fn remove(self: &Arc<Self>, id: String, version: String) -> Result<(), ApiError> {
        let this = self.clone();
        let task = tokio::spawn(async move {
            let _turn = this.changing.lock().await;
            let plugins = this.clone();
            tokio::task::spawn_blocking(move || {
                remove(plugins.data()?, &plugins.library(), &id, &version)?;
                plugins.reload();
                Ok(())
            })
            .await
            .map_err(ApiError::internal)?
        });
        task.await.map_err(ApiError::internal)?
    }

    /// The data folder, which holds `plugins/`.
    fn data(&self) -> Result<&Path, ApiError> {
        self.dir
            .parent()
            .ok_or_else(|| ApiError::internal("the plugin library has no data folder"))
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
    let description = manifest.description.map(|description| match description {
        Description::Both(both) => both,
        Description::English(en) => Name { fr: en.clone(), en },
    });
    if let Some(description) = &description {
        for (lang, text) in [("en", &description.en), ("fr", &description.fr)] {
            let length = text.trim().chars().count();
            if !(1..=MAX_DESCRIPTION_CHARS).contains(&length) {
                return Err(format!("the {lang} description is not 1 to 300 characters"));
            }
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
        description,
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

/// A relative path with no empty, `.` or `..` segment, no backslash and no NUL, which no file
/// name can hold.
fn safe_path(path: &str) -> bool {
    !path.contains(['\\', '\0'])
        && path
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}

/// `path` in the canonical folder `root`, once links are resolved, or `None` if it leaves it.
fn disk_file(root: &Path, path: &str) -> Option<PathBuf> {
    let file = root.join(path).canonicalize().ok()?;
    file.starts_with(root).then_some(file)
}

/// A refused upload, with the rule it broke.
fn refused(problem: &'static str, rule: impl Into<Cow<'static, str>>) -> ApiError {
    ApiError::new(ErrorCode::ValidationFailed)
        .with_field("file", problem)
        .with_message(rule)
}

fn unwritable(folder: &Path, error: io::Error) -> ApiError {
    let message = format!("cannot write into {}: {error}", folder.display());
    ApiError::internal(&message).with_message(message)
}

/// A folder of the data folder, outside `plugins/`, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    /// A fresh name, the folder not made yet.
    fn name(data: &Path) -> Result<Self, ApiError> {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(ApiError::internal)?;
        let hex: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(Self(data.join(format!(".plugin-{hex}"))))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // Gone already once renamed into place.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Unpacks a plugin zip into `data/plugins/<id>/<version>/` with the rules of ADR 0036, and
/// answers the version installed. A refusal leaves `data` as it was. The caller reloads.
#[allow(deprecated)] // async_zip 0.0.19 deprecates its seekable reader, as in `api::markdown`.
pub async fn install(
    mut file: tokio::fs::File,
    data: &Path,
    library: &Library,
) -> Result<Plugin, ApiError> {
    use async_zip::Compression;
    use async_zip::base::read::seek::ZipFileReader;

    check_directory(&mut file, MAX_UPLOAD_ENTRIES).await?;
    file.seek(SeekFrom::Start(0))
        .await
        .map_err(ApiError::internal)?;
    let mut reader = ZipFileReader::with_tokio(BufReader::new(file))
        .await
        .map_err(unreadable_zip)?;
    // Every name is checked before an entry is read.
    let mut files = Vec::new();
    for (index, entry) in reader.file().entries().iter().enumerate() {
        let name = std::str::from_utf8(entry.filename().as_bytes())
            .map_err(|_| refused("name", "an entry name is not UTF-8"))?;
        if entry
            .unix_permissions()
            .is_some_and(|mode| mode & 0o170_000 == LINK_MODE)
        {
            return Err(refused("link", format!("the entry {name:?} is a link")));
        }
        let folder = name.strip_suffix('/');
        if !safe_path(folder.unwrap_or(name)) {
            return Err(refused(
                "name",
                format!(
                    "the entry {name:?} is absolute or holds an empty, . or .. segment, a backslash or a NUL"
                ),
            ));
        }
        if !matches!(
            entry.compression(),
            Compression::Stored | Compression::Deflate
        ) {
            return Err(unreadable_zip(
                async_zip::error::ZipError::CompressionNotSupported(0),
            ));
        }
        if folder.is_none() {
            files.push((index, name.to_owned()));
        }
    }
    let top = if files.iter().any(|(_, name)| name == "plugin.json") {
        String::new()
    } else {
        let top = files
            .first()
            .and_then(|(_, name)| name.split_once('/'))
            .map(|(top, _)| format!("{top}/"))
            .unwrap_or_default();
        let inside = |name: &String| !top.is_empty() && name.starts_with(&top);
        if !files.iter().all(|(_, name)| inside(name))
            || !files
                .iter()
                .any(|(_, name)| *name == format!("{top}plugin.json"))
        {
            return Err(refused(
                "layout",
                "plugin.json is neither at the root nor in one top folder that holds everything",
            ));
        }
        top
    };

    let scratch = Scratch::name(data)?;
    tokio::fs::create_dir(&scratch.0)
        .await
        .map_err(|error| unwritable(data, error))?;
    let mut left = MAX_UPLOAD_UNPACKED;
    for (index, name) in &files {
        let relative = &name[top.len()..];
        // A README or a LICENSE is left out, as the server would never serve it.
        if content_type(relative).is_none() {
            continue;
        }
        let path = scratch.0.join(relative);
        let shared = |error: io::Error| match error.kind() {
            ErrorKind::AlreadyExists | ErrorKind::NotADirectory => {
                refused("name", format!("the entry {name:?} clashes with another"))
            }
            _ => unwritable(data, error),
        };
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(shared)?;
        }
        let mut out = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .await
            .map_err(shared)?;
        let entry = reader
            .reader_without_entry(*index)
            .await
            .map_err(unreadable_zip)?;
        let copied = tokio::io::copy(&mut entry.compat().take(left + 1), &mut out)
            .await
            .map_err(|error| match error.kind() {
                ErrorKind::InvalidData | ErrorKind::UnexpectedEof => {
                    unreadable_zip(async_zip::error::ZipError::UnableToLocateEOCDR)
                }
                _ => unwritable(data, error),
            })?;
        left = left
            .checked_sub(copied)
            .ok_or_else(|| refused("too_large", "the plugin unpacks to more than 50 MiB"))?;
    }

    // The folder names come from the manifest, which `read_folder` then checks.
    #[derive(Deserialize, Default)]
    struct Names {
        id: String,
        version: String,
    }
    let names = tokio::fs::read(scratch.0.join("plugin.json"))
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Names>(&bytes).ok())
        .unwrap_or_default();
    let (plugin, ..) = read_folder(&scratch.0, &names.id, &names.version)
        .map_err(|rule| refused("manifest", rule))?;
    if let Some(one) = library.version(&plugin.id, &plugin.version) {
        return Err(if one.plugin.builtin {
            refused("builtin", "a built-in plugin has this version")
        } else {
            refused("installed", "this version is already installed")
        });
    }
    if library
        .plugins()
        .any(|one| one.id == plugin.id && one.family != plugin.family)
    {
        return Err(refused(
            "family",
            "its family differs from the installed versions of this id",
        ));
    }
    let folder = data.join("plugins").join(&plugin.id);
    let target = folder.join(&plugin.version);
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|error| unwritable(&folder, error))?;
    if let Err(error) = tokio::fs::rename(&scratch.0, &target).await {
        // A version folder the library skipped, or one installed meanwhile.
        if tokio::fs::symlink_metadata(&target).await.is_ok() {
            return Err(refused("installed", "this version is already installed"));
        }
        let _ = tokio::fs::remove_dir(&folder).await;
        return Err(unwritable(&folder, error));
    }
    Ok(plugin)
}

/// Removes one version installed on disk (ADR 0036): a built-in one cannot be. It reads the
/// disk, so call it off the async workers. The caller reloads.
pub fn remove(data: &Path, library: &Library, id: &str, version: &str) -> Result<(), ApiError> {
    let installed = library
        .version(id, version)
        .ok_or_else(|| ApiError::new(ErrorCode::NotFound))?;
    if installed.folder.is_none() {
        return Err(ApiError::new(ErrorCode::ValidationFailed)
            .with_field("version", "builtin")
            .with_message("a built-in version cannot be removed"));
    }
    // The names come from the library, so they are a valid id and version.
    let folder = data.join("plugins").join(id);
    let gone = Scratch::name(data)?;
    // Renamed first, so the version is whole or absent, then deleted.
    match fs::rename(folder.join(version), &gone.0) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(ApiError::new(ErrorCode::NotFound));
        }
        Err(error) => return Err(unwritable(&folder, error)),
    }
    // Fails while another version is left, as it should.
    let _ = fs::remove_dir(&folder);
    Ok(())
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
    fn the_description_is_optional_and_in_both_languages() {
        let description = |changes| checked(changes).unwrap().0.description;
        assert!(description(serde_json::json!({})).is_none());
        let both = serde_json::json!({ "en": "Draws a board", "fr": "Dessine un tableau" });
        let read = description(serde_json::json!({ "description": both })).unwrap();
        assert_eq!((read.en.as_str(), read.fr.as_str()), ("Draws a board", "Dessine un tableau"));
        // Step U6 wrote one English string: it still loads, shown in both languages.
        let read = description(serde_json::json!({ "description": "Draws a board" })).unwrap();
        assert_eq!((read.en.as_str(), read.fr.as_str()), ("Draws a board", "Draws a board"));
        let long = serde_json::json!({ "en": "x".repeat(300), "fr": "x" });
        assert!(description(serde_json::json!({ "description": long })).is_some());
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
            serde_json::json!({ "description": { "en": " ", "fr": "Tableau" } }),
            serde_json::json!({ "description": { "en": "Board", "fr": "x".repeat(301) } }),
            serde_json::json!({ "description": { "en": "Board" } }),
            serde_json::json!({ "description": "" }),
            serde_json::json!({ "description": 3 }),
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

    /// A zip of `entries`, each a name, its bytes and its unix mode.
    async fn zip_of(entries: &[(&str, &[u8], u16)]) -> Vec<u8> {
        let mut writer = async_zip::base::write::ZipFileWriter::new(Vec::new());
        for (name, bytes, mode) in entries {
            let entry =
                async_zip::ZipEntryBuilder::new((*name).into(), async_zip::Compression::Deflate)
                    .unix_permissions(*mode);
            writer.write_entry_whole(entry, bytes).await.unwrap();
        }
        writer.close().await.unwrap()
    }

    fn kanban(version: &str, family: &str) -> Vec<u8> {
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&manifest(serde_json::json!({ "version": version }))).unwrap();
        if family == "user" {
            manifest["family"] = "user".into();
            manifest.as_object_mut().unwrap().remove("kinds");
        }
        manifest.to_string().into_bytes()
    }

    /// A data folder whose `plugins/` holds `kanban` 1.0.0, a content plugin.
    fn data_folder() -> tempfile::TempDir {
        let data = tempfile::TempDir::new().unwrap();
        let folder = data.path().join("plugins/kanban/1.0.0");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.json"), kanban("1.0.0", "content")).unwrap();
        fs::write(folder.join("index.js"), "").unwrap();
        data
    }

    /// Every path under `dir`, with the bytes of each file.
    fn tree(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut found = Vec::new();
        let mut stack = vec![dir.to_owned()];
        while let Some(next) = stack.pop() {
            for entry in fs::read_dir(&next).unwrap().flatten() {
                let path = entry.path();
                let relative = path.strip_prefix(dir).unwrap().to_owned();
                if path.is_dir() {
                    stack.push(path);
                    found.push((relative, None));
                } else {
                    found.push((relative, Some(fs::read(&path).unwrap())));
                }
            }
        }
        found.sort();
        found
    }

    async fn upload(data: &Path, zip: &[u8]) -> Result<Plugin, ApiError> {
        let path = data.join("upload.zip");
        fs::write(&path, zip).unwrap();
        let file = tokio::fs::File::open(&path).await.unwrap();
        fs::remove_file(&path).unwrap();
        let library = Library::load::<BuiltinPlugins>(&data.join("plugins"));
        install(file, data, &library).await
    }

    #[tokio::test]
    async fn each_refused_archive_writes_nothing() {
        let js: &[u8] = b"";
        let file = 0o100_644;
        let good = kanban("1.2.0", "content");
        let progress = br#"{"id":"progress","version":"1.0.0","family":"content","api":1,
            "name":{"en":"P","fr":"P"},"js":"index.js","kinds":["p"]}"#;
        let mut many: Vec<(String, &[u8], u16)> =
            (0..500).map(|n| (format!("f{n}.js"), js, file)).collect();
        many.push(("plugin.json".into(), &good, file));
        let many: Vec<_> = many.iter().map(|(n, b, m)| (n.as_str(), *b, *m)).collect();
        let cases: Vec<(&str, Vec<u8>, &str)> = vec![
            ("not a zip", b"not a zip".to_vec(), "invalid"),
            (
                "no manifest",
                zip_of(&[("index.js", js, file)]).await,
                "layout",
            ),
            (
                "two top folders",
                zip_of(&[("a/plugin.json", &good, file), ("b/index.js", js, file)]).await,
                "layout",
            ),
            (
                "a link",
                zip_of(&[
                    ("plugin.json", &good, file),
                    ("index.js", b"/etc/passwd", 0o120_777),
                ])
                .await,
                "link",
            ),
            (
                "an absolute name",
                zip_of(&[("plugin.json", &good, file), ("/index.js", js, file)]).await,
                "name",
            ),
            (
                "a .. segment",
                zip_of(&[("plugin.json", &good, file), ("a/../../index.js", js, file)]).await,
                "name",
            ),
            (
                "a . segment",
                zip_of(&[("plugin.json", &good, file), ("./index.js", js, file)]).await,
                "name",
            ),
            (
                "an empty segment",
                zip_of(&[("plugin.json", &good, file), ("a//index.js", js, file)]).await,
                "name",
            ),
            (
                "a backslash",
                zip_of(&[("plugin.json", &good, file), ("a\\index.js", js, file)]).await,
                "name",
            ),
            (
                "a NUL byte",
                zip_of(&[("plugin.json", &good, file), ("a\0.js", js, file)]).await,
                "name",
            ),
            ("too many entries", zip_of(&many).await, "too_many_entries"),
            (
                "a broken manifest",
                zip_of(&[
                    ("plugin.json", &kanban("1.2", "content"), file),
                    ("index.js", js, file),
                ])
                .await,
                "manifest",
            ),
            (
                "a missing entry file",
                zip_of(&[("plugin.json", &good, file)]).await,
                "manifest",
            ),
            (
                "an installed version",
                zip_of(&[
                    ("plugin.json", &kanban("1.0.0", "content"), file),
                    ("index.js", js, file),
                ])
                .await,
                "installed",
            ),
            (
                "a built-in version",
                zip_of(&[("plugin.json", progress, file), ("index.js", js, file)]).await,
                "builtin",
            ),
            (
                "another family",
                zip_of(&[
                    ("plugin.json", &kanban("2.0.0", "user"), file),
                    ("index.js", js, file),
                ])
                .await,
                "family",
            ),
        ];
        for (case, zip, problem) in cases {
            let data = data_folder();
            let before = tree(data.path());
            let error = upload(data.path(), &zip).await.unwrap_err();
            assert_eq!(error.field("file"), Some(problem), "{case}");
            assert_eq!(tree(data.path()), before, "{case} wrote something");
        }
    }

    /// The unpacked bytes are counted as they are read: headers that understate them change nothing.
    #[tokio::test]
    async fn the_unpacked_size_is_counted_while_reading() {
        let big = vec![0; 50 * 1024 * 1024 + 1];
        let mut zip = zip_of(&[
            ("plugin.json", &kanban("1.2.0", "content"), 0o100_644),
            ("index.js", &big, 0o100_644),
        ])
        .await;
        // The uncompressed size of each central directory record, 24 bytes into it.
        let records: Vec<usize> = zip
            .windows(4)
            .enumerate()
            .filter(|(_, window)| *window == [0x50, 0x4b, 0x01, 0x02])
            .map(|(at, _)| at)
            .collect();
        for at in records {
            zip[at + 24..at + 28].copy_from_slice(&1u32.to_le_bytes());
        }
        let data = data_folder();
        let before = tree(data.path());
        let error = upload(data.path(), &zip).await.unwrap_err();
        assert_eq!(error.field("file"), Some("too_large"));
        assert_eq!(tree(data.path()), before);
    }

    #[tokio::test]
    async fn a_valid_archive_gives_the_folder_a_copy_by_hand_would() {
        let manifest = kanban("1.2.0", "content");
        let file = 0o100_644;
        let by_hand = data_folder();
        let folder = by_hand.path().join("plugins/kanban/1.2.0");
        fs::create_dir_all(folder.join("dir")).unwrap();
        fs::write(folder.join("plugin.json"), &manifest).unwrap();
        fs::write(folder.join("index.js"), "run()").unwrap();
        fs::write(folder.join("dir/style.css"), "p{}").unwrap();
        for top in ["", "kanban-main/"] {
            let entries = [
                (top.to_string(), &b""[..], 0o040_755),
                (format!("{top}plugin.json"), &manifest[..], file),
                (format!("{top}index.js"), b"run()", file),
                (format!("{top}dir/style.css"), b"p{}", file),
                (format!("{top}README.md"), b"# Kanban", file),
                (format!("{top}LICENSE"), b"AGPL", file),
            ];
            let entries: Vec<_> = entries
                .iter()
                .filter(|(name, ..)| !name.is_empty())
                .map(|(name, bytes, mode)| (name.as_str(), *bytes, *mode))
                .collect();
            let data = data_folder();
            let plugin = upload(data.path(), &zip_of(&entries).await).await.unwrap();
            assert_eq!(
                (plugin.id.as_str(), plugin.version.as_str()),
                ("kanban", "1.2.0")
            );
            assert_eq!(tree(data.path()), tree(by_hand.path()), "top {top:?}");
            let library = Library::load::<BuiltinPlugins>(&data.path().join("plugins"));
            assert!(
                library
                    .version("kanban", "1.2.0")
                    .is_some_and(|one| one.serving)
            );
        }
    }

    #[test]
    fn remove_takes_one_version_off_the_disk() {
        let data = data_folder();
        let plugins = data.path().join("plugins");
        let library = |dir: &Path| Library::load::<BuiltinPlugins>(dir);
        let error = remove(data.path(), &library(&plugins), "progress", "1.0.0").unwrap_err();
        assert_eq!(error.field("version"), Some("builtin"));
        let error = remove(data.path(), &library(&plugins), "kanban", "9.9.9").unwrap_err();
        assert_eq!(error.code(), ErrorCode::NotFound);
        let second = plugins.join("kanban/1.1.0");
        fs::create_dir_all(&second).unwrap();
        fs::write(second.join("plugin.json"), kanban("1.1.0", "content")).unwrap();
        fs::write(second.join("index.js"), "").unwrap();
        remove(data.path(), &library(&plugins), "kanban", "1.1.0").unwrap();
        assert!(!second.exists() && plugins.join("kanban/1.0.0").is_dir());
        remove(data.path(), &library(&plugins), "kanban", "1.0.0").unwrap();
        // Nothing is left of it, not even its id folder or a scratch folder.
        assert_eq!(tree(data.path()), [(PathBuf::from("plugins"), None)]);
    }
}
