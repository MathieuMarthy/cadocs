//! The space actions of PERMISSIONS.md, cell by cell, over REST and the page socket: one
//! server per role, and each action of the matrix tried by a member holding that role.
//! The workspace rows that have their own routes, reads and groups, are at the end.

mod common;

use std::time::Duration;

use common::{Api, Login, ORIGIN, Reply, logged_in, start_tuned};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::COOKIE;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use yrs::sync::{Message as YMessage, SyncMessage};
use yrs::updates::encoder::Encode;
use yrs::{Doc, Text, Transact};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

const BOB: &str = "11111111-0000-7000-8000-000000000001";
const PATIENCE: Duration = Duration::from_secs(10);

/// The roles a member can hold on a space, `None` for no access, lowest first.
const ROLES: [Option<&str>; 5] = [
    None,
    Some("viewer"),
    Some("commenter"),
    Some("editor"),
    Some("admin"),
];

/// The lowest role a row of the matrix needs.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Needs {
    Viewer = 1,
    Commenter = 2,
    Editor = 3,
    Admin = 4,
}

fn rank(role: Option<&str>) -> usize {
    ROLES.iter().position(|r| *r == role).unwrap()
}

/// What a member with `role` must get: the success status, `403` when they can read the
/// target, `404` when they cannot, so nothing reveals it (API.md, hidden resources).
fn expected(role: Option<&str>, needs: Needs, success: u16) -> u16 {
    expected_hidden(role, Needs::Viewer, needs, success)
}

/// As `expected`, for a target only `sees` and above can read: the trash is hidden from
/// who cannot list it, and a trashed space from all but its admins.
fn expected_hidden(role: Option<&str>, sees: Needs, needs: Needs, success: u16) -> u16 {
    match rank(role) {
        r if r >= needs as usize => success,
        r if r >= sees as usize => 403,
        _ => 404,
    }
}

fn id(reply: &Reply) -> String {
    reply.body["id"].as_str().unwrap().to_owned()
}

/// A space only `ada` reads, where `bob` holds `role`, with what each action needs.
struct Wiki {
    api: Api,
    ada: Login,
    bob: Login,
    space: String,
    page: String,
    attachment: String,
}

impl Wiki {
    async fn new(role: Option<&str>) -> Self {
        let settings = [
            ("CADOCS_REVISION_PAUSE_SECS", "0"),
            ("CADOCS_REVISION_MAX_SECS", "0"),
            ("CADOCS_FLUSH_INTERVAL_MS", "100"),
        ];
        let api = start_tuned(ORIGIN, "", &settings).await;
        let reply = api.setup().await;
        assert_eq!(reply.status, 201, "{reply:?}");
        let ada = Login::from(&reply);
        let workspace = api.first_workspace().await;
        let bob = api
            .add_member(&workspace, BOB, "bob@example.org", "member")
            .await;
        let path = format!("/workspaces/{workspace}/spaces");
        let body = json!({ "name": "Handbook", "default_role": null });
        let reply = api.send("POST", &path, &ada.headers(), body).await;
        assert_eq!(reply.status, 201, "{reply:?}");
        let space = id(&reply);
        let mut wiki = Self {
            api,
            ada,
            bob,
            space,
            page: String::new(),
            attachment: String::new(),
        };
        if let Some(role) = role {
            let reply = wiki.grants(&wiki.ada, role).await;
            assert_eq!(reply.status, 204, "{reply:?}");
        }
        wiki.page = wiki.new_page().await;
        let reply = wiki.upload(&wiki.ada).await;
        assert_eq!(reply.status, 201, "{reply:?}");
        wiki.attachment = id(&reply);
        wiki.first_revision().await;
        wiki
    }

    async fn grants(&self, by: &Login, role: &str) -> Reply {
        let body = json!({ "grants": [{ "user_id": BOB, "role": role }] });
        let path = format!("/spaces/{}/grants", self.space);
        self.api.send("PUT", &path, &by.headers(), body).await
    }

    async fn new_page(&self) -> String {
        let path = format!("/spaces/{}/pages", self.space);
        let reply = self
            .api
            .send("POST", &path, &self.ada.headers(), json!({}))
            .await;
        assert_eq!(reply.status, 201, "{reply:?}");
        id(&reply)
    }

    async fn trashed_page(&self) -> String {
        let page = self.new_page().await;
        let reply = self
            .call(&self.ada, "DELETE", &format!("/pages/{page}"))
            .await;
        assert_eq!(reply.status, 204, "{reply:?}");
        page
    }

    async fn upload(&self, by: &Login) -> Reply {
        let path = format!("/pages/{}/attachments?name=notes.txt", self.page);
        let mut headers = by.headers().to_vec();
        headers.push(("content-type", "text/plain"));
        self.api.raw("POST", &path, &headers, b"some notes").await
    }

    /// Renames the page and waits for the revision job to record it.
    async fn first_revision(&self) {
        let path = format!("/pages/{}", self.page);
        let body = json!({ "title": "First" });
        let reply = self
            .api
            .send("PATCH", &path, &self.ada.headers(), body)
            .await;
        assert_eq!(reply.status, 200, "{reply:?}");
        let deadline = Instant::now() + PATIENCE;
        let path = format!("/pages/{}/revisions", self.page);
        while self.api.get(&self.ada, &path).await.body["items"]
            .as_array()
            .is_none_or(Vec::is_empty)
        {
            assert!(Instant::now() < deadline, "no revision was taken");
            sleep(Duration::from_millis(50)).await;
        }
    }

    /// A comment of `by` on the page, made over REST.
    async fn comment(&self, by: &Login) -> String {
        let path = format!("/pages/{}/comments", self.page);
        let reply = self
            .send(by, "POST", &path, json!({ "body": "Why?" }))
            .await;
        assert_eq!(reply.status, 201, "{reply:?}");
        id(&reply)
    }

    /// A comment by `bob` on the page, whatever role he holds now.
    async fn own_comment(&self) -> String {
        let id = uuid::Uuid::now_v7().to_string();
        self.api
            .sql(&format!(
                "INSERT INTO comments (id, page_id, author_id, body, created_at, updated_at)
                 VALUES ('{id}', '{}', '{BOB}', 'Mine', 1, 1)",
                self.page
            ))
            .await;
        id
    }

    async fn call(&self, by: &Login, method: &str, path: &str) -> Reply {
        self.api.raw(method, path, &by.headers(), b"").await
    }

    async fn send(&self, by: &Login, method: &str, path: &str, body: Value) -> Reply {
        self.api.send(method, path, &by.headers(), body).await
    }

    fn socket_request(&self, page: &str, by: &Login) -> impl IntoClientRequest + Unpin + use<> {
        let schema = cadocs_content::schema::editor_fingerprint();
        let url = format!("ws://{}/ws/pages/{page}?schema={schema}", self.api.addr);
        let mut request = url.into_client_request().unwrap();
        request
            .headers_mut()
            .insert(COOKIE, by.cookie.parse().unwrap());
        request
    }
}

fn title_frame(text: &str) -> Message {
    let doc = Doc::new();
    let title = doc.get_or_insert_text("title");
    let mut txn = doc.transact_mut();
    title.push(&mut txn, text);
    let update = txn.encode_update_v1();
    Message::binary(YMessage::Sync(SyncMessage::Update(update)).encode_v1())
}

/// Whether the server refuses a write with its permission frame.
async fn refuses_writes(socket: &mut Socket) -> bool {
    timeout(Duration::from_secs(2), async {
        loop {
            if let Message::Binary(frame) = socket.next().await.unwrap().unwrap()
                && frame[0] == 2
            {
                return;
            }
        }
    })
    .await
    .is_ok()
}

/// One outcome per cell, gathered so a failure lists every wrong cell at once.
#[derive(Default)]
struct Cells(Vec<String>);

impl Cells {
    fn check(&mut self, role: Option<&str>, action: &str, got: &Reply, want: u16) {
        if got.status != want {
            self.0.push(format!(
                "{role:?} {action}: got {} {}, want {want}",
                got.status,
                got.code()
            ));
        }
    }

    fn assert_empty(self) {
        assert!(self.0.is_empty(), "\n{}", self.0.join("\n"));
    }
}

#[tokio::test]
async fn each_space_action_follows_the_matrix_over_rest() {
    let mut cells = Cells::default();
    for role in ROLES {
        let wiki = Wiki::new(role).await;
        let (bob, space, page) = (&wiki.bob, wiki.space.clone(), wiki.page.clone());
        let check = |cells: &mut Cells, action: &str, got: &Reply, needs, success| {
            cells.check(role, action, got, expected(role, needs, success));
        };

        // Read the space, tree and grants.
        let got = wiki.call(bob, "GET", &format!("/spaces/{space}")).await;
        check(&mut cells, "read the space", &got, Needs::Viewer, 200);
        let got = wiki
            .call(bob, "GET", &format!("/spaces/{space}/tree"))
            .await;
        check(&mut cells, "read the tree", &got, Needs::Viewer, 200);
        let got = wiki
            .call(bob, "GET", &format!("/spaces/{space}/grants"))
            .await;
        check(&mut cells, "read the grants", &got, Needs::Viewer, 200);

        // Read a page, export it, read its revisions, download attachments.
        let got = wiki.call(bob, "GET", &format!("/pages/{page}")).await;
        check(&mut cells, "read a page", &got, Needs::Viewer, 200);
        let got = wiki
            .call(bob, "GET", &format!("/pages/{page}/export"))
            .await;
        check(&mut cells, "export", &got, Needs::Viewer, 200);
        let got = wiki
            .call(bob, "GET", &format!("/pages/{page}/revisions"))
            .await;
        check(&mut cells, "list revisions", &got, Needs::Viewer, 200);
        let got = wiki
            .call(bob, "GET", &format!("/pages/{page}/revisions/1"))
            .await;
        check(&mut cells, "view a revision", &got, Needs::Viewer, 200);
        let path = format!("/attachments/{}", wiki.attachment);
        let got = wiki.call(bob, "GET", &path).await;
        check(&mut cells, "download", &got, Needs::Viewer, 200);

        // Read comments, create one or a reply, resolve or reopen.
        let path = format!("/pages/{page}/comments");
        let got = wiki.call(bob, "GET", &path).await;
        check(&mut cells, "read comments", &got, Needs::Viewer, 200);
        let got = wiki.send(bob, "POST", &path, json!({ "body": "Hm" })).await;
        check(&mut cells, "create a comment", &got, Needs::Commenter, 201);
        let theirs = wiki.comment(&wiki.ada).await;
        let body = json!({ "body": "Me too", "parent_id": theirs });
        let got = wiki.send(bob, "POST", &path, body).await;
        check(&mut cells, "reply", &got, Needs::Commenter, 201);
        let path = format!("/comments/{theirs}/resolve");
        let got = wiki
            .send(bob, "POST", &path, json!({ "resolved": true }))
            .await;
        check(&mut cells, "resolve", &got, Needs::Commenter, 200);
        let got = wiki
            .send(bob, "POST", &path, json!({ "resolved": false }))
            .await;
        check(&mut cells, "reopen", &got, Needs::Commenter, 200);

        // Edit or delete one's own comment, then another user's.
        let own = wiki.own_comment().await;
        let path = format!("/comments/{own}");
        let body = json!({ "body": "Edited" });
        let got = wiki.send(bob, "PATCH", &path, body.clone()).await;
        check(
            &mut cells,
            "edit one's comment",
            &got,
            Needs::Commenter,
            200,
        );
        let got = wiki.call(bob, "DELETE", &path).await;
        check(
            &mut cells,
            "delete one's comment",
            &got,
            Needs::Commenter,
            204,
        );
        let path = format!("/comments/{theirs}");
        let got = wiki.send(bob, "PATCH", &path, body).await;
        check(
            &mut cells,
            "edit another's comment",
            &got,
            Needs::Admin,
            200,
        );
        let got = wiki.call(bob, "DELETE", &path).await;
        check(
            &mut cells,
            "delete another's comment",
            &got,
            Needs::Admin,
            204,
        );

        // Create, update, move, trash or restore a page.
        let path = format!("/spaces/{space}/pages");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        check(&mut cells, "create a page", &got, Needs::Editor, 201);
        let body = json!({ "title": "Renamed" });
        let got = wiki
            .send(bob, "PATCH", &format!("/pages/{page}"), body)
            .await;
        check(&mut cells, "update a page", &got, Needs::Editor, 200);
        let path = format!("/pages/{page}/move");
        let got = wiki
            .send(bob, "POST", &path, json!({ "after": null }))
            .await;
        check(&mut cells, "move a page", &got, Needs::Editor, 200);
        let path = format!("/pages/{page}/duplicate");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        check(&mut cells, "duplicate a page", &got, Needs::Editor, 201);
        let doomed = wiki.new_page().await;
        let got = wiki.call(bob, "DELETE", &format!("/pages/{doomed}")).await;
        check(&mut cells, "trash a page", &got, Needs::Editor, 204);
        let trashed = wiki.trashed_page().await;
        let path = format!("/pages/{trashed}/restore");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        let want = expected_hidden(role, Needs::Editor, Needs::Editor, 200);
        cells.check(role, "restore a page", &got, want);

        // List the trash.
        let got = wiki
            .call(bob, "GET", &format!("/spaces/{space}/trash"))
            .await;
        check(&mut cells, "list the trash", &got, Needs::Editor, 200);

        // Restore a revision, import.
        let path = format!("/pages/{page}/revisions/1/restore");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        check(&mut cells, "restore a revision", &got, Needs::Editor, 204);
        let path = format!("/spaces/{space}/import?name=notes.md");
        let mut headers = bob.headers().to_vec();
        headers.push(("content-type", "text/markdown"));
        let got = wiki.api.raw("POST", &path, &headers, b"# Notes\n").await;
        check(&mut cells, "import", &got, Needs::Editor, 201);

        let path = format!("/spaces/{space}/bulk-import");
        let zip = empty_page_zip().await;
        let got = wiki.api.raw("POST", &path, &bob.headers(), &zip).await;
        check(&mut cells, "bulk import", &got, Needs::Editor, 202);

        // Export the space.
        let path = format!("/spaces/{space}/export");
        let got = wiki.api.raw("POST", &path, &bob.headers(), b"").await;
        check(&mut cells, "export a space", &got, Needs::Viewer, 202);

        // Upload or delete an attachment.
        let got = wiki.upload(bob).await;
        check(&mut cells, "upload", &got, Needs::Editor, 201);
        let path = format!("/attachments/{}", wiki.attachment);
        let got = wiki.call(bob, "DELETE", &path).await;
        check(&mut cells, "delete an attachment", &got, Needs::Editor, 204);

        // List, create or revoke public shares.
        let path = format!("/pages/{page}/shares");
        let got = wiki.call(bob, "GET", &path).await;
        check(&mut cells, "list shares", &got, Needs::Editor, 200);
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        check(&mut cells, "create a share", &got, Needs::Editor, 201);
        let reply = wiki.send(&wiki.ada, "POST", &path, json!({})).await;
        assert_eq!(reply.status, 201, "{reply:?}");
        let got = wiki
            .call(bob, "DELETE", &format!("/shares/{}", id(&reply)))
            .await;
        check(&mut cells, "revoke a share", &got, Needs::Editor, 204);

        // Read backlinks, with the rows that read a page.
        let path = format!("/pages/{page}/backlinks");
        let got = wiki.call(bob, "GET", &path).await;
        check(&mut cells, "read backlinks", &got, Needs::Viewer, 200);

        // List the templates, save a page as one, start a page from one, delete one.
        let path = format!("/spaces/{space}/templates");
        let got = wiki.call(bob, "GET", &path).await;
        check(&mut cells, "list templates", &got, Needs::Viewer, 200);
        let path = format!("/pages/{page}/template");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        check(&mut cells, "save a template", &got, Needs::Editor, 201);
        let reply = wiki.send(&wiki.ada, "POST", &path, json!({})).await;
        assert_eq!(reply.status, 201, "{reply:?}");
        let template = id(&reply);
        let path = format!("/templates/{template}/pages");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        check(
            &mut cells,
            "start from a template",
            &got,
            Needs::Editor,
            201,
        );
        let path = format!("/templates/{template}");
        let got = wiki.call(bob, "DELETE", &path).await;
        check(&mut cells, "delete a template", &got, Needs::Editor, 204);

        // Purge a page from the trash.
        let trashed = wiki.trashed_page().await;
        let got = wiki
            .call(bob, "DELETE", &format!("/pages/{trashed}/purge"))
            .await;
        let want = expected_hidden(role, Needs::Editor, Needs::Admin, 204);
        cells.check(role, "purge a page", &got, want);

        // Update the space, edit grants.
        let body = json!({ "name": "Renamed" });
        let got = wiki
            .send(bob, "PATCH", &format!("/spaces/{space}"), body)
            .await;
        check(&mut cells, "update the space", &got, Needs::Admin, 200);
        // Bob keeps their own role, so the rows after this one still test it.
        let got = match role {
            Some(role) => wiki.grants(bob, role).await,
            None => {
                let path = format!("/spaces/{space}/grants");
                wiki.send(bob, "PUT", &path, json!({ "grants": [] })).await
            }
        };
        check(&mut cells, "edit grants", &got, Needs::Admin, 204);

        // Trash or restore the space.
        let got = wiki.call(bob, "DELETE", &format!("/spaces/{space}")).await;
        check(&mut cells, "trash the space", &got, Needs::Admin, 204);
        if got.status != 204 {
            let reply = wiki
                .call(&wiki.ada, "DELETE", &format!("/spaces/{space}"))
                .await;
            assert_eq!(reply.status, 204, "{reply:?}");
        }
        let path = format!("/spaces/{space}/restore");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        let want = expected_hidden(role, Needs::Admin, Needs::Admin, 200);
        cells.check(role, "restore the space", &got, want);
    }
    cells.assert_empty();
}

/// A trashed space denies every action but its restoration, which needs a space admin.
#[tokio::test]
async fn a_trashed_space_denies_everything_but_its_restoration() {
    let mut cells = Cells::default();
    for role in ROLES {
        let wiki = Wiki::new(role).await;
        let (bob, space, page) = (&wiki.bob, wiki.space.clone(), wiki.page.clone());
        let comment = wiki.own_comment().await;
        let path = format!("/pages/{page}/template");
        let reply = wiki.send(&wiki.ada, "POST", &path, json!({})).await;
        assert_eq!(reply.status, 201, "{reply:?}");
        let template = id(&reply);
        let reply = wiki
            .call(&wiki.ada, "DELETE", &format!("/spaces/{space}"))
            .await;
        assert_eq!(reply.status, 204, "{reply:?}");

        let reads = [
            format!("/spaces/{space}"),
            format!("/spaces/{space}/tree"),
            format!("/spaces/{space}/grants"),
            format!("/spaces/{space}/trash"),
            format!("/pages/{page}"),
            format!("/pages/{page}/export"),
            format!("/pages/{page}/revisions"),
            format!("/pages/{page}/comments"),
            format!("/attachments/{}", wiki.attachment),
            format!("/pages/{page}/backlinks"),
            format!("/spaces/{space}/templates"),
        ];
        for path in reads {
            let got = wiki.call(bob, "GET", &path).await;
            cells.check(role, &format!("GET {path}"), &got, 404);
        }
        let path = format!("/spaces/{space}/pages");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        cells.check(role, "create a page", &got, 404);
        let body = json!({ "name": "Renamed" });
        let got = wiki
            .send(bob, "PATCH", &format!("/spaces/{space}"), body)
            .await;
        cells.check(role, "update the space", &got, 404);
        let got = wiki.upload(bob).await;
        cells.check(role, "upload", &got, 404);
        let body = json!({ "title": "Renamed" });
        let got = wiki
            .send(bob, "PATCH", &format!("/pages/{page}"), body)
            .await;
        cells.check(role, "update a page", &got, 404);
        let got = wiki.call(bob, "DELETE", &format!("/pages/{page}")).await;
        cells.check(role, "trash a page", &got, 404);
        let path = format!("/pages/{page}/duplicate");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        cells.check(role, "duplicate a page", &got, 404);
        let path = format!("/pages/{page}/template");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        cells.check(role, "save a template", &got, 404);
        let path = format!("/templates/{template}/pages");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        cells.check(role, "start from a template", &got, 404);
        let got = wiki
            .call(bob, "DELETE", &format!("/templates/{template}"))
            .await;
        cells.check(role, "delete a template", &got, 404);
        let path = format!("/pages/{page}/comments");
        let got = wiki.send(bob, "POST", &path, json!({ "body": "Hm" })).await;
        cells.check(role, "comment", &got, 404);
        let path = format!("/comments/{comment}");
        let got = wiki
            .send(bob, "PATCH", &path, json!({ "body": "Hm" }))
            .await;
        cells.check(role, "edit one's comment", &got, 404);
        let path = format!("/comments/{comment}/resolve");
        let got = wiki
            .send(bob, "POST", &path, json!({ "resolved": true }))
            .await;
        cells.check(role, "resolve", &got, 404);
        let got = wiki
            .call(bob, "DELETE", &format!("/comments/{comment}"))
            .await;
        cells.check(role, "delete one's comment", &got, 404);

        // Only its admins find it in the workspace's list of trashed spaces.
        let workspace = wiki.api.first_workspace().await;
        let got = wiki
            .call(bob, "GET", &format!("/workspaces/{workspace}/spaces/trash"))
            .await;
        let listed = got.body["items"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["id"] == space.as_str()));
        if listed != (role == Some("admin")) {
            cells
                .0
                .push(format!("{role:?} trashed spaces list: listed is {listed}"));
        }
        let request = wiki.socket_request(&page, bob);
        let refused = match connect_async(request).await {
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                response.status().as_u16()
            }
            other => panic!("expected a refusal, got {other:?}"),
        };
        if refused != 404 {
            cells
                .0
                .push(format!("{role:?} page socket: got {refused}, want 404"));
        }

        let path = format!("/spaces/{space}/restore");
        let got = wiki.send(bob, "POST", &path, json!({})).await;
        let want = expected_hidden(role, Needs::Admin, Needs::Admin, 200);
        cells.check(role, "restore", &got, want);
    }
    cells.assert_empty();
}

#[tokio::test]
async fn the_page_socket_mode_follows_the_matrix() {
    for role in ROLES {
        let wiki = Wiki::new(role).await;
        let request = wiki.socket_request(&wiki.page, &wiki.bob);
        let Some(role_name) = role else {
            match connect_async(request).await {
                Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                    assert_eq!(response.status().as_u16(), 404);
                }
                other => panic!("expected a refusal, got {other:?}"),
            }
            continue;
        };
        let mut socket = connect_async(request).await.unwrap().0;
        let title = format!("By the {role_name}");
        socket.send(title_frame(&title)).await.unwrap();
        let writes = rank(role) >= Needs::Editor as usize;
        assert_eq!(refuses_writes(&mut socket).await, !writes, "{role_name}");

        // A write reaches the page row at the next flush, a refused one never does.
        let path = format!("/pages/{}", wiki.page);
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut stored = false;
        while Instant::now() < deadline {
            let reply = wiki.api.get(&wiki.ada, &path).await;
            // Both clients wrote to the title: the merge keeps both texts.
            if reply.body["title"].as_str().unwrap().contains(&title) {
                stored = true;
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(stored, writes, "{role_name}");
    }
}

/// Every member reads the workspace, its members, searches and opens the events socket; a
/// stranger finds nothing.
#[tokio::test]
async fn workspace_reads_follow_the_matrix_over_rest_and_the_events_socket() {
    let (api, ada) = logged_in().await;
    let ws = api.first_workspace().await;
    let mut logins = vec![("owner", ada)];
    for (n, role) in ["member", "admin"].into_iter().enumerate() {
        let id = format!("11111111-0000-7000-8000-00000000000{n}");
        let login = api
            .add_member(&ws, &id, &format!("{role}@example.org"), role)
            .await;
        logins.push((role, login));
    }
    let stranger = api
        .add_and_login("22222222-0000-7000-8000-000000000001", "eve@example.org")
        .await;
    logins.push(("stranger", stranger));

    for (role, login) in &logins {
        let want = if *role == "stranger" { 404 } else { 200 };
        for path in [
            format!("/workspaces/{ws}"),
            format!("/workspaces/{ws}/members"),
            format!("/workspaces/{ws}/spaces"),
            format!("/workspaces/{ws}/recent"),
            format!("/workspaces/{ws}/search?q=notes"),
        ] {
            let got = api.get(login, &path).await;
            assert_eq!(got.status, want, "{role} GET {path}: {got:?}");
        }

        // Create a space: admins and owners only.
        let path = format!("/workspaces/{ws}/spaces");
        let body = json!({ "name": format!("By the {role}") });
        let got = api.send("POST", &path, &login.headers(), body).await;
        let want_create = match *role {
            "stranger" => 404,
            "member" => 403,
            _ => 201,
        };
        assert_eq!(got.status, want_create, "{role} creates a space: {got:?}");

        let url = format!("ws://{}/ws/events?workspace={ws}", api.addr);
        let mut request = url.into_client_request().unwrap();
        let headers = request.headers_mut();
        headers.insert(COOKIE, login.cookie.parse().unwrap());
        headers.insert("origin", ORIGIN.parse().unwrap());
        match connect_async(request).await {
            Ok(_) => assert_eq!(want, 200, "{role} opened the events socket"),
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                assert_eq!(response.status().as_u16(), want, "{role} events socket");
            }
            Err(other) => panic!("{role}: {other:?}"),
        }
    }
}

/// The "Manage groups" row: every member reads the groups and their members, admins and owners
/// change them, and a stranger finds nothing.
#[tokio::test]
async fn group_actions_follow_the_matrix_over_rest() {
    let (api, ada) = logged_in().await;
    let ws = api.first_workspace().await;
    let mut logins = vec![("owner", ada.clone())];
    for (n, role) in ["member", "admin"].into_iter().enumerate() {
        let id = format!("11111111-0000-7000-8000-00000000000{n}");
        let login = api
            .add_member(&ws, &id, &format!("{role}@example.org"), role)
            .await;
        logins.push((role, login));
    }
    let stranger = api
        .add_and_login("22222222-0000-7000-8000-000000000001", "eve@example.org")
        .await;
    logins.push(("stranger", stranger));
    // Whoever the changes are made to: a member of the workspace.
    let target = "11111111-0000-7000-8000-000000000000";

    for (role, login) in &logins {
        let (read, write, create) = match *role {
            "stranger" => (404, 404, 404),
            "member" => (200, 403, 403),
            _ => (200, 0, 201),
        };
        let ok = |success: u16| if write == 0 { success } else { write };
        let group = api.new_group(&ada, &ws, &format!("For the {role}")).await;
        api.join_group(&ada, &group, target).await;

        for path in [
            format!("/workspaces/{ws}/groups"),
            format!("/groups/{group}/members"),
        ] {
            let got = api.get(login, &path).await;
            assert_eq!(got.status, read, "{role} GET {path}: {got:?}");
        }

        let path = format!("/workspaces/{ws}/groups");
        let body = json!({ "name": format!("By the {role}") });
        let got = api.send("POST", &path, &login.headers(), body).await;
        assert_eq!(got.status, create, "{role} creates a group: {got:?}");

        let path = format!("/groups/{group}");
        let body = json!({ "name": format!("Renamed by the {role}") });
        let got = api.send("PATCH", &path, &login.headers(), body).await;
        assert_eq!(got.status, ok(200), "{role} renames: {got:?}");

        let got = api.group_member(login, "DELETE", &group, target).await;
        assert_eq!(got.status, ok(204), "{role} removes a member: {got:?}");
        let got = api.group_member(login, "PUT", &group, target).await;
        assert_eq!(got.status, ok(204), "{role} adds a member: {got:?}");

        let got = api.raw("DELETE", &path, &login.headers(), b"").await;
        assert_eq!(got.status, ok(204), "{role} deletes: {got:?}");
    }
}

/// Instance actions of PERMISSIONS.md that depend on `CADOCS_WORKSPACE_CREATION` (ADR 0024): who
/// creates a workspace, and what `GET /session` tells the front end about it.
#[tokio::test]
async fn workspace_creation_follows_the_setting_over_rest() {
    for (setting, user_creates) in [(None, true), (Some("all"), true), (Some("admins"), false)] {
        let settings: Vec<(&str, &str)> = setting
            .map(|value| ("CADOCS_WORKSPACE_CREATION", value))
            .into_iter()
            .collect();
        let api = start_tuned(ORIGIN, "", &settings).await;
        let reply = api.setup().await;
        assert_eq!(reply.status, 201, "{reply:?}");
        let admin = Login::from(&reply);
        let ws = api.first_workspace().await;
        let member = api.add_member(&ws, BOB, "bob@example.org", "member").await;
        let loner = api
            .add_and_login("22222222-0000-7000-8000-000000000001", "eve@example.org")
            .await;

        for (who, login, allowed) in [
            ("instance admin", &admin, true),
            ("member", &member, user_creates),
            ("user with no workspace", &loner, user_creates),
        ] {
            let session = api.session(login).await;
            assert_eq!(
                session.body["can_create_workspace"], allowed,
                "{setting:?} {who}: {session:?}"
            );

            let body = json!({ "name": format!("Of the {who}") });
            let got = api
                .send("POST", "/workspaces", &login.headers(), body)
                .await;
            if allowed {
                assert_eq!(got.status, 201, "{setting:?} {who}: {got:?}");
                assert_eq!(got.body["role"], "owner", "{setting:?} {who}");
            } else {
                assert_eq!(
                    (got.status, got.code()),
                    (403, "forbidden"),
                    "{setting:?} {who}"
                );
            }
        }
    }
}

/// A zip of one empty page.
async fn empty_page_zip() -> Vec<u8> {
    let mut writer = async_zip::base::write::ZipFileWriter::new(Vec::new());
    let entry = async_zip::ZipEntryBuilder::new("a.md".into(), async_zip::Compression::Stored);
    writer.write_entry_whole(entry, b"").await.unwrap();
    writer.close().await.unwrap()
}

/// The two content plugin rows: admins and owners choose what the workspace offers, every member
/// enables an offered plugin for themselves, and a stranger finds nothing (Plugins stage).
#[tokio::test]
async fn content_plugin_actions_follow_the_matrix_over_rest() {
    let (api, ada) = logged_in().await;
    let ws = api.first_workspace().await;
    let mut logins = vec![("owner", ada.clone())];
    for (n, role) in ["member", "admin"].into_iter().enumerate() {
        let id = format!("11111111-0000-7000-8000-00000000000{n}");
        let login = api
            .add_member(&ws, &id, &format!("{role}@example.org"), role)
            .await;
        logins.push((role, login));
    }
    let stranger = api
        .add_and_login("22222222-0000-7000-8000-000000000001", "eve@example.org")
        .await;
    logins.push(("stranger", stranger));
    // `hello` is the content plugin built into the test binary.
    let offer = format!("/workspaces/{ws}/plugins/hello");
    let mine = format!("{offer}/me");

    for (role, login) in &logins {
        let (read, manage) = match *role {
            "stranger" => (404, 404),
            "member" => (200, 403),
            _ => (200, 204),
        };
        let got = api.raw("PUT", &offer, &ada.headers(), b"").await;
        assert_eq!(got.status, 204, "{got:?}");

        let got = api.get(login, &format!("/workspaces/{ws}/plugins")).await;
        assert_eq!(got.status, read, "{role} lists: {got:?}");
        let body = json!({ "enabled": true });
        let got = api.send("PUT", &mine, &login.headers(), body).await;
        let want = if read == 200 { 204 } else { 404 };
        assert_eq!(got.status, want, "{role} enables for themselves: {got:?}");

        let got = api.raw("DELETE", &offer, &login.headers(), b"").await;
        assert_eq!(got.status, manage, "{role} withdraws: {got:?}");
        let got = api.raw("PUT", &offer, &login.headers(), b"").await;
        assert_eq!(got.status, manage, "{role} offers: {got:?}");
        // The role comes before the id.
        let missing = format!("/workspaces/{ws}/plugins/missing");
        let want = if manage == 204 { 404 } else { manage };
        let got = api.raw("PUT", &missing, &login.headers(), b"").await;
        assert_eq!(got.status, want, "{role} offers a missing plugin: {got:?}");
    }
}

/// The plugin install and removal rows (ADR 0036): with `CADOCS_PLUGIN_UPLOAD` unset, both routes
/// are `404` to everyone; set, they are the instance admin's, with the password.
#[tokio::test]
async fn plugin_installs_follow_the_setting_over_rest() {
    let manifest = json!({
        "id": "dark", "version": "2.0.0", "family": "user", "api": 1,
        "name": { "en": "Dark", "fr": "Sombre" }, "css": "theme.css",
    });
    let mut writer = async_zip::base::write::ZipFileWriter::new(Vec::new());
    for (name, text) in [
        ("plugin.json", manifest.to_string()),
        ("theme.css", String::new()),
    ] {
        let entry = async_zip::ZipEntryBuilder::new(name.into(), async_zip::Compression::Stored);
        writer
            .write_entry_whole(entry, text.as_bytes())
            .await
            .unwrap();
    }
    let zip = writer.close().await.unwrap();
    let remove = "/admin/plugins/dark/2.0.0";
    let password = json!({ "current_password": common::PASSWORD });

    for upload in [None, Some("false"), Some("true")] {
        let settings: Vec<(&str, &str)> = upload
            .map(|value| ("CADOCS_PLUGIN_UPLOAD", value))
            .into_iter()
            .collect();
        let api = start_tuned(ORIGIN, "", &settings).await;
        let reply = api.setup().await;
        assert_eq!(reply.status, 201, "{reply:?}");
        let admin = Login::from(&reply);
        let user = api.add_and_login(BOB, "bob@example.org").await;
        let on = upload == Some("true");
        let list = api.get(&admin, "/admin/plugins").await;
        assert_eq!(list.body["upload"], on, "{upload:?}: {list:?}");

        let anonymous: Vec<(&str, &str)> = Vec::new();
        for (who, headers, installs, removes) in [
            ("anonymous", anonymous, 401, 401),
            ("user", user.headers().to_vec(), 403, 403),
            ("instance admin", admin.headers().to_vec(), 201, 204),
        ] {
            let (installs, removes) = if on { (installs, removes) } else { (404, 404) };
            let mut with_password = headers.clone();
            with_password.push(("content-type", "application/zip"));
            with_password.push(("x-current-password", common::PASSWORD));
            let got = api
                .raw("POST", "/admin/plugins", &with_password, &zip)
                .await;
            assert_eq!(got.status, installs, "{upload:?} {who} installs: {got:?}");
            let got = api.send("DELETE", remove, &headers, password.clone()).await;
            assert_eq!(got.status, removes, "{upload:?} {who} removes: {got:?}");
            if !on {
                assert_eq!(got.code(), "not_found", "{upload:?} {who}");
            }
        }
    }
}
