//! The plugin library: manifests read at start, the admin list and the files under `/plugins/`.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use common::{Api, Login, start_in};
use serde_json::{Value, json};
use tempfile::TempDir;

const OTHER: &str = "11111111-0000-7000-8000-000000000000";

fn install(data: &Path, id: &str, version: &str, manifest: Value, files: &[(&str, &str)]) {
    let folder = data.join("plugins").join(id).join(version);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("plugin.json"), manifest.to_string()).unwrap();
    for (path, text) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

fn theme(id: &str, version: &str) -> Value {
    json!({
        "id": id,
        "version": version,
        "family": "user",
        "api": 1,
        "name": { "en": "Dark", "fr": "Sombre" },
        "css": "theme.css",
        "enabled_by_default": true,
    })
}

/// A library with a user theme in two versions, a broken manifest, a copy of the built-in
/// `hello/1.0.0`, and an older version of another family.
async fn library() -> (Api, Login) {
    let dir = TempDir::new().unwrap();
    let data = dir.path();
    install(
        data,
        "dark",
        "1.9.0",
        theme("dark", "1.9.0"),
        &[("theme.css", "old")],
    );
    install(
        data,
        "dark",
        "1.10.0",
        theme("dark", "1.10.0"),
        &[
            ("theme.css", ":root{}"),
            ("img/logo.svg", "<svg/>"),
            ("page.html", "<p>"),
            ("dir.js/inner.css", ""),
        ],
    );
    install(data, "broken", "1.0.0", json!({ "id": "broken" }), &[]);
    install(
        data,
        "hello",
        "1.0.0",
        theme("hello", "1.0.0"),
        &[("theme.css", "")],
    );
    install(
        data,
        "hello",
        "0.9.0",
        theme("hello", "0.9.0"),
        &[("theme.css", "")],
    );
    fs::write(data.join("secret.css"), "secret").unwrap();
    std::os::unix::fs::symlink(
        data.join("secret.css"),
        data.join("plugins/dark/1.10.0/link.css"),
    )
    .unwrap();
    let fifo = data.join("plugins/dark/1.10.0/pipe.js");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let api = start_in(dir).await;
    let reply = api.setup().await;
    assert_eq!(reply.status, 201, "{reply:?}");
    let login = Login::from(&reply);
    (api, login)
}

#[tokio::test]
async fn the_admin_list_shows_the_serving_version_of_each_valid_plugin() {
    let (api, admin) = library().await;
    let reply = api.get(&admin, "/admin/plugins").await;
    assert_eq!(reply.status, 200, "{reply:?}");
    assert_eq!(
        reply.body,
        json!({ "plugins": [
            {
                "id": "dark", "version": "1.10.0", "family": "user", "api": 1,
                "name": { "en": "Dark", "fr": "Sombre" }, "kinds": [],
                "enabled_by_default": true, "builtin": false,
                "js": null, "css": "/plugins/dark/1.10.0/theme.css",
            },
            {
                "id": "hello", "version": "1.0.0", "family": "content", "api": 1,
                "name": { "en": "Hello", "fr": "Bonjour" }, "kinds": ["greeting"],
                "enabled_by_default": false, "builtin": true,
                "js": "/plugins/hello/1.0.0/index.js", "css": null,
            },
            {
                "id": "night", "version": "1.0.0", "family": "user", "api": 1,
                "name": { "en": "Night", "fr": "Nuit" }, "kinds": [],
                "enabled_by_default": false, "builtin": true,
                "js": null, "css": "/plugins/night/1.0.0/theme.css",
            },
        ]})
    );
    assert_eq!(reply.header("cache-control"), Some("no-store"));

    let user = api.add_and_login(OTHER, "bob@example.org").await;
    let reply = api.get(&user, "/admin/plugins").await;
    assert_eq!((reply.status, reply.code()), (403, "forbidden"));
    let reply = api.raw("GET", "/admin/plugins", &[], b"").await;
    assert_eq!((reply.status, reply.code()), (401, "unauthenticated"));
}

#[tokio::test]
async fn files_are_served_to_a_user_with_their_type_and_for_good() {
    let (api, admin) = library().await;
    let cookie = [("cookie", admin.cookie.as_str())];
    let reply = api
        .outside("GET", "/plugins/dark/1.10.0/theme.css", &cookie)
        .await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.bytes, b":root{}");
    assert_eq!(
        reply.header("content-type"),
        Some("text/css; charset=utf-8")
    );
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(
        reply.header("cache-control"),
        Some("private, max-age=31536000, immutable")
    );
    assert!(
        reply
            .header("content-security-policy")
            .is_some_and(|csp| csp.starts_with("default-src 'self';"))
    );

    let reply = api
        .outside("GET", "/plugins/dark/1.10.0/img/logo.svg", &cookie)
        .await;
    assert_eq!(reply.header("content-type"), Some("image/svg+xml"));
    // An older version still serves the tabs that loaded it.
    let reply = api
        .outside("GET", "/plugins/dark/1.9.0/theme.css", &cookie)
        .await;
    assert_eq!((reply.status, reply.bytes.as_slice()), (200, &b"old"[..]));
    let reply = api
        .outside("GET", "/plugins/hello/1.0.0/index.js", &cookie)
        .await;
    assert_eq!(reply.status, 200);
    assert_eq!(
        reply.header("content-type"),
        Some("text/javascript; charset=utf-8")
    );
    assert_eq!(reply.bytes, b"export default function () {}\n");
}

#[tokio::test]
async fn every_refused_file_is_a_404() {
    let (api, admin) = library().await;
    let cookie = [("cookie", admin.cookie.as_str())];
    let reply = api
        .outside("GET", "/plugins/dark/1.10.0/theme.css", &[])
        .await;
    assert_eq!(reply.status, 404, "no session");
    for path in [
        "/plugins/broken/1.0.0/plugin.json",
        "/plugins/hello/0.9.0/theme.css",
        "/plugins/dark/2.0.0/theme.css",
        "/plugins/dark/1.10.0/missing.css",
        "/plugins/dark/1.10.0/page.html",
        "/plugins/dark/1.10.0/dir.js",
        "/plugins/dark/1.10.0/link.css",
        "/plugins/dark/1.10.0/../1.9.0/theme.css",
        "/plugins/dark/1.10.0/%2e%2e/1.9.0/theme.css",
        "/plugins/dark/1.10.0/img/..%2Flogo.svg",
        "/plugins/dark/1.10.0/img%5C..%5Clogo.svg",
        "/plugins/dark/1.10.0/./theme.css",
        "/plugins/dark/1.10.0//theme.css",
        "/plugins/dark/1.10.0/../../../secret.css",
        "/plugins/dark/1.10.0/%2E%2E/%2E%2E/%2E%2E/secret.css",
        "/plugins/dark/1.10.0/%2Fetc/hosts.css",
        "/plugins/dark/..%2F..%2Fsecret.css",
        "/plugins/dark",
        "/plugins/dark/1.10.0/%FF.css",
        // A pipe would block the read until a writer comes.
        "/plugins/dark/1.10.0/pipe.js",
    ] {
        let reply = tokio::time::timeout(Duration::from_secs(5), api.outside("GET", path, &cookie))
            .await
            .unwrap_or_else(|_| panic!("{path} hangs"));
        assert_eq!(reply.status, 404, "{path}");
        assert_ne!(reply.bytes, b"secret", "{path}");
    }
}

fn choices(reply: &common::Reply) -> Vec<(&str, bool)> {
    assert_eq!(reply.status, 200, "{reply:?}");
    reply.body["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["id"].as_str().unwrap(),
                one["enabled"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn each_user_enables_their_user_plugins_from_the_defaults() {
    let (api, admin) = library().await;
    let user = api.add_and_login(OTHER, "bob@example.org").await;
    let reply = api.get(&user, "/me/plugins").await;
    assert_eq!(
        reply.body["plugins"][0],
        json!({
            "id": "dark", "version": "1.10.0", "family": "user", "api": 1,
            "name": { "en": "Dark", "fr": "Sombre" }, "kinds": [],
            "enabled_by_default": true, "builtin": false,
            "js": null, "css": "/plugins/dark/1.10.0/theme.css", "enabled": true,
        })
    );
    // Content plugins are not listed here.
    assert_eq!(choices(&reply), [("dark", true), ("night", false)]);

    // Users and instance admins alike choose for themselves only.
    for (by, id, enabled) in [
        (&user, "dark", false),
        (&user, "night", true),
        (&admin, "night", true),
    ] {
        let path = format!("/me/plugins/{id}");
        let reply = api
            .send("PUT", &path, &by.headers(), json!({ "enabled": enabled }))
            .await;
        assert_eq!(reply.status, 204, "{reply:?}");
    }
    let reply = api.get(&user, "/me/plugins").await;
    assert_eq!(choices(&reply), [("dark", false), ("night", true)]);
    let reply = api.get(&admin, "/me/plugins").await;
    assert_eq!(choices(&reply), [("dark", true), ("night", true)]);
    // Choosing again replaces the choice.
    let reply = api
        .send(
            "PUT",
            "/me/plugins/dark",
            &user.headers(),
            json!({ "enabled": true }),
        )
        .await;
    assert_eq!(reply.status, 204, "{reply:?}");
    let reply = api.get(&user, "/me/plugins").await;
    assert_eq!(choices(&reply), [("dark", true), ("night", true)]);

    // A content plugin, a skipped manifest and an unknown id are not user plugins.
    for id in ["hello", "broken", "missing", "Dark"] {
        let path = format!("/me/plugins/{id}");
        let reply = api
            .send("PUT", &path, &user.headers(), json!({ "enabled": true }))
            .await;
        assert_eq!((reply.status, reply.code()), (404, "not_found"), "{id}");
    }
    let reply = api
        .send("PUT", "/me/plugins/dark", &user.headers(), json!({}))
        .await;
    assert_eq!(reply.status, 400, "{reply:?}");

    let reply = api.raw("GET", "/me/plugins", &[], b"").await;
    assert_eq!((reply.status, reply.code()), (401, "unauthenticated"));
    let reply = api
        .send("PUT", "/me/plugins/dark", &[], json!({ "enabled": true }))
        .await;
    assert_eq!((reply.status, reply.code()), (401, "unauthenticated"));
}

fn offers(reply: &common::Reply) -> Vec<(&str, bool, bool)> {
    assert_eq!(reply.status, 200, "{reply:?}");
    reply.body["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["id"].as_str().unwrap(),
                one["offered"].as_bool().unwrap(),
                one["enabled"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn a_workspace_offers_content_plugins_that_each_member_enables() {
    let dir = TempDir::new().unwrap();
    let chart = json!({
        "id": "chart",
        "version": "2.0.0",
        "family": "content",
        "api": 1,
        "name": { "en": "Chart", "fr": "Graphique" },
        "js": "index.js",
        "kinds": ["chart", "graph"],
        "enabled_by_default": true,
    });
    install(dir.path(), "chart", "2.0.0", chart, &[("index.js", "")]);
    let api = start_in(dir).await;
    let ada = Login::from(&api.setup().await);
    let ws = api.first_workspace().await;
    let bob = api
        .add_member(&ws, OTHER, "bob@example.org", "member")
        .await;
    let list = format!("/workspaces/{ws}/plugins");
    let offer = |id: &str| format!("/workspaces/{ws}/plugins/{id}");

    // An admin sees every installed content plugin, a member the offered ones only.
    let reply = api.get(&ada, &list).await;
    assert_eq!(
        reply.body["plugins"][0],
        json!({
            "id": "chart", "version": "2.0.0", "family": "content", "api": 1,
            "name": { "en": "Chart", "fr": "Graphique" }, "kinds": ["chart", "graph"],
            "enabled_by_default": true, "builtin": false,
            "js": "/plugins/chart/2.0.0/index.js", "css": null,
            "offered": false, "enabled": true,
        })
    );
    assert_eq!(
        offers(&reply),
        [("chart", false, true), ("hello", false, false)]
    );
    assert_eq!(offers(&api.get(&bob, &list).await), []);

    // Offering twice is fine; a user plugin, a missing one or a wrong case is not offered.
    for id in ["chart", "hello", "hello"] {
        let reply = api.raw("PUT", &offer(id), &ada.headers(), b"").await;
        assert_eq!(reply.status, 204, "{id}: {reply:?}");
    }
    for id in ["night", "missing", "Chart"] {
        let reply = api.raw("PUT", &offer(id), &ada.headers(), b"").await;
        assert_eq!((reply.status, reply.code()), (404, "not_found"), "{id}");
    }
    let expected = [("chart", true, true), ("hello", true, false)];
    assert_eq!(offers(&api.get(&bob, &list).await), expected);

    // Each member chooses for themselves.
    for (id, enabled) in [("chart", false), ("hello", true)] {
        let path = format!("{}/me", offer(id));
        let body = json!({ "enabled": enabled });
        let reply = api.send("PUT", &path, &bob.headers(), body).await;
        assert_eq!(reply.status, 204, "{reply:?}");
    }
    let expected = [("chart", true, false), ("hello", true, true)];
    assert_eq!(offers(&api.get(&bob, &list).await), expected);
    let expected = [("chart", true, true), ("hello", true, false)];
    assert_eq!(offers(&api.get(&ada, &list).await), expected);
    let path = format!("{}/me", offer("chart"));
    let reply = api.send("PUT", &path, &bob.headers(), json!({})).await;
    assert_eq!(reply.status, 400, "{reply:?}");

    // Withdrawing drops the choices: offered again, it starts from the default.
    let reply = api
        .raw("DELETE", &offer("chart"), &ada.headers(), b"")
        .await;
    assert_eq!(reply.status, 204, "{reply:?}");
    let reply = api
        .raw("DELETE", &offer("chart"), &ada.headers(), b"")
        .await;
    assert_eq!((reply.status, reply.code()), (404, "not_found"));
    assert_eq!(offers(&api.get(&bob, &list).await), [("hello", true, true)]);
    let body = json!({ "enabled": true });
    for id in ["chart", "night", "missing"] {
        let path = format!("{}/me", offer(id));
        let reply = api.send("PUT", &path, &bob.headers(), body.clone()).await;
        assert_eq!((reply.status, reply.code()), (404, "not_found"), "{id}");
    }
    let reply = api.raw("PUT", &offer("chart"), &ada.headers(), b"").await;
    assert_eq!(reply.status, 204, "{reply:?}");
    let expected = [("chart", true, true), ("hello", true, true)];
    assert_eq!(offers(&api.get(&bob, &list).await), expected);

    // An offer of a plugin no longer installed is hidden, refused, and still withdrawn by id.
    api.sql(&format!(
        "INSERT INTO workspace_plugins (workspace_id, plugin_id, created_at)
         VALUES ('{ws}', 'gone', 1)"
    ))
    .await;
    assert_eq!(offers(&api.get(&ada, &list).await).len(), 2);
    let path = format!("{}/me", offer("gone"));
    let reply = api.send("PUT", &path, &bob.headers(), body).await;
    assert_eq!((reply.status, reply.code()), (404, "not_found"));
    let reply = api.raw("DELETE", &offer("gone"), &ada.headers(), b"").await;
    assert_eq!(reply.status, 204, "{reply:?}");

    // A member who leaves takes their choices along.
    let path = format!("/workspaces/{ws}/members/{OTHER}");
    let reply = api.raw("DELETE", &path, &ada.headers(), b"").await;
    assert_eq!(reply.status, 204, "{reply:?}");
    let left = api
        .number(&format!(
            "SELECT count(*) FROM member_plugins WHERE user_id = '{OTHER}'"
        ))
        .await;
    assert_eq!(left, 0);

    let reply = api.raw("GET", &list, &[], b"").await;
    assert_eq!((reply.status, reply.code()), (401, "unauthenticated"));
}
