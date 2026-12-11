//! HTTP and WebSocket layer. The only crate that knows about axum.

pub mod api;
pub mod assets;
pub mod backup;
pub mod cli;
pub mod client_ip;
pub mod config;
pub mod data_dir;
pub mod memory;
pub mod oidc;
pub mod password;
pub mod plugins;
pub mod privileges;
pub mod public;
pub mod rate_limit;
pub mod security;
pub mod session;
pub mod totp;
pub mod webauthn;
mod ws;

use std::future::{Future, IntoFuture};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware::{from_fn_with_state, map_response_with_state};
use axum::routing::{any, get};
use cadocs_collab::{Authorizer, DocRegistry};
use cadocs_core::permissions::WorkspaceCreation;
use cadocs_files::FileStore;
use cadocs_jobs::{
    Cleanup, Index, JobConfig, JobQueue, MailNotifications, Revisions, ServerJobs, Worker,
};
use cadocs_mail::Outbox;
use cadocs_store::{
    AccountStore, AttachmentStore, CommentStore, DocStore, GroupStore, JobStore, PageStore,
    PasskeyStore, RevisionStore, SearchStore, ShareStore, SpaceStore, TemplateStore,
    WorkspaceStore,
};
use rust_embed::RustEmbed;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, oneshot, watch};
use tokio::time::{MissedTickBehavior, interval, timeout};

use crate::config::{AttachmentLimits, HttpConfig, Registration, SocketConfig};
use crate::password::Passwords;
use crate::rate_limit::{AccountLimiter, AddressLimiter, RateLimiter, Turns};

/// How long shutdown waits for HTTP requests in progress.
const HTTP_GRACE: Duration = Duration::from_secs(2);
/// How long shutdown waits for sockets to finish closing.
const SOCKETS_GRACE: Duration = Duration::from_secs(3);

pub struct AppState<S, A> {
    pub registry: DocRegistry<S>,
    pub store: Arc<S>,
    pub authorizer: Arc<A>,
    pub socket: SocketConfig,
    pub http: Arc<HttpConfig>,
    pub passwords: Arc<Passwords>,
    pub files: Arc<dyn FileStore>,
    pub attachments: AttachmentLimits,
    /// Shared by the routes that check or hash a password.
    pub password_guesses: Arc<RateLimiter>,
    /// What first-run setup needs, new at each start and shown only in the log (ADR 0021).
    pub setup_code: Arc<str>,
    /// Who may create a workspace (ADR 0024): any user unless set otherwise after `new`.
    pub workspace_creation: WorkspaceCreation,
    /// Whether the instance admin installs and removes plugins (ADR 0036), set after `new` like
    /// `workspace_creation`. Off, those routes answer `404`.
    pub plugin_upload: bool,
    /// Where mail goes, set after `new` and before the router is built. `None` on an instance
    /// that sends none: the routes that need mail are then not even registered (ADR 0026).
    pub mail: Option<Outbox>,
    /// Whether people register by themselves, through `mail` or `oidc`, set after `new` like it.
    pub registration: Registration,
    /// The OpenID Connect providers, set after `new` like `mail`: none by default (ADR 0028).
    pub oidc: Arc<[oidc::Provider]>,
    /// Keys the hash of the codes sent by mail, new at each start: a copy of the database tells
    /// nothing about a code, and a restart kills the codes, which live 10 minutes anyway.
    pub code_key: Arc<[u8; 32]>,
    /// Shared by the routes that send mail: what one client may ask for.
    pub mail_requests: Arc<RateLimiter>,
    /// Shared by the routes that send mail: what one address may get, whoever asks.
    pub mail_addresses: Arc<AddressLimiter>,
    /// Shared by the public pages of shares and their files.
    pub public_requests: Arc<RateLimiter>,
    /// Turns of public pages rendering or sending (`public::MAX_RENDERS`).
    pub public_renders: Arc<Turns>,
    /// Guesses at the code of an authenticator app, per account.
    pub totp_guesses: Arc<AccountLimiter>,
    /// Comments written per account (`api::comments::WRITE_BURST`).
    pub comment_writes: Arc<AccountLimiter>,
    /// Searches for people to invite, per account (`api::invitations::SEARCH_BURST`).
    pub people_searches: Arc<AccountLimiter>,
    /// The space exports, running or waiting to be downloaded.
    pub exports: Arc<api::exports::Exports>,
    /// The plugin library, read at start and reloaded after a change (ADR 0036). Set after `new`
    /// like `mail`: empty by default.
    pub plugins: Arc<plugins::Plugins>,
    /// Each socket task holds a receiver, so shutdown can wait for them.
    sockets: watch::Sender<()>,
    /// Wakes the recheck of every socket.
    access: Arc<Notify>,
}

impl<S, A> Clone for AppState<S, A> {
    fn clone(&self) -> Self {
        Self {
            registry: self.registry.clone(),
            store: self.store.clone(),
            authorizer: self.authorizer.clone(),
            socket: self.socket,
            http: self.http.clone(),
            passwords: self.passwords.clone(),
            files: self.files.clone(),
            attachments: self.attachments,
            password_guesses: self.password_guesses.clone(),
            setup_code: self.setup_code.clone(),
            workspace_creation: self.workspace_creation,
            plugin_upload: self.plugin_upload,
            mail: self.mail.clone(),
            registration: self.registration,
            oidc: self.oidc.clone(),
            code_key: self.code_key.clone(),
            mail_requests: self.mail_requests.clone(),
            mail_addresses: self.mail_addresses.clone(),
            public_requests: self.public_requests.clone(),
            public_renders: self.public_renders.clone(),
            totp_guesses: self.totp_guesses.clone(),
            comment_writes: self.comment_writes.clone(),
            people_searches: self.people_searches.clone(),
            exports: self.exports.clone(),
            plugins: self.plugins.clone(),
            sockets: self.sockets.clone(),
            access: self.access.clone(),
        }
    }
}

impl<S, A> AppState<S, A> {
    pub fn new(
        registry: DocRegistry<S>,
        store: Arc<S>,
        authorizer: Arc<A>,
        socket: SocketConfig,
        http: HttpConfig,
        files: Arc<dyn FileStore>,
        attachments: AttachmentLimits,
    ) -> Self {
        Self {
            registry,
            store,
            authorizer,
            socket,
            http: Arc::new(http),
            passwords: Arc::default(),
            files,
            attachments,
            password_guesses: Arc::new(RateLimiter::new(
                api::auth::GUESS_BURST,
                api::auth::GUESS_REFILL,
            )),
            // Without a random source no session could start either.
            setup_code: session::new_token()
                .expect("the system's random source")
                .into(),
            workspace_creation: WorkspaceCreation::default(),
            plugin_upload: false,
            mail: None,
            registration: Registration::default(),
            oidc: Arc::default(),
            code_key: Arc::new(session::new_key().expect("the system's random source")),
            mail_requests: Arc::new(RateLimiter::new(
                api::auth::MAIL_BURST,
                api::auth::MAIL_REFILL,
            )),
            mail_addresses: Arc::new(AddressLimiter::new(
                api::auth::ADDRESS_BURST,
                api::auth::ADDRESS_REFILL,
            )),
            public_requests: Arc::new(RateLimiter::new(
                public::PUBLIC_BURST,
                public::PUBLIC_REFILL,
            )),
            public_renders: Arc::new(Turns::new(public::MAX_RENDERS, public::CLIENT_RENDERS)),
            totp_guesses: Arc::new(AccountLimiter::new(
                api::auth::TOTP_BURST,
                api::auth::TOTP_REFILL,
            )),
            comment_writes: Arc::new(AccountLimiter::new(
                api::comments::WRITE_BURST,
                api::comments::WRITE_REFILL,
            )),
            people_searches: Arc::new(AccountLimiter::new(
                api::invitations::SEARCH_BURST,
                api::invitations::SEARCH_REFILL,
            )),
            exports: Arc::default(),
            plugins: Arc::default(),
            sockets: watch::Sender::new(()),
            access: Arc::default(),
        }
    }

    /// To call once a change that may alter what a user can reach is stored. Every socket gets
    /// rechecked soon after. This does not wait for that: a client that goes away cancels a handler,
    /// and changes in a burst share one pass.
    pub fn access_changed(&self) {
        self.access.notify_one();
    }
}

/// Starts the worker, which runs until the process ends: a job it cuts short runs again at the next
/// start. The queue is for whatever adds jobs.
pub fn start_jobs<
    S: DocStore + JobStore + AttachmentStore + SearchStore + RevisionStore + CommentStore,
    A,
>(
    state: &AppState<S, A>,
    config: JobConfig,
) -> JobQueue<S> {
    let queue = JobQueue::new(state.store.clone());
    let cleanup = Cleanup::new(
        state.store.clone(),
        state.registry.clone(),
        state.access.clone(),
        state.files.clone(),
        config.trash_retention,
    );
    let index = Index::new(state.store.clone(), state.registry.clone());
    let revisions = Revisions::new(
        state.store.clone(),
        state.registry.clone(),
        config.revision_retention,
    );
    let mail = MailNotifications::new(
        state.store.clone(),
        state.mail.clone(),
        state.http.public_url.origin().to_owned(),
    );
    let jobs = ServerJobs::new(cleanup, index, revisions, mail);
    tokio::spawn(Worker::new(queue.clone(), Arc::new(jobs), config).run());
    queue
}

/// Rechecks every socket after each change, and on a timer for what no request announces: a session
/// that expires, or a command run beside the server. The timer also retries a pass that failed.
async fn watch_access<S: DocStore, A: Authorizer>(
    registry: DocRegistry<S>,
    authorizer: Arc<A>,
    access: Arc<Notify>,
    every: Duration,
) {
    let mut timer = interval(every);
    timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = access.notified() => {}
            _ = timer.tick() => {}
        }
        // In a task of its own, so that a panic costs one pass and not every later revocation. The
        // registry logs a storage failure, and the runtime a panic.
        let registry = registry.clone();
        let authorizer = authorizer.clone();
        let pass = tokio::spawn(async move { registry.recheck(authorizer.as_ref()).await });
        let _ = pass.await;
    }
}

pub fn router<S, A, E>(state: AppState<S, A>) -> Router
where
    S: DocStore
        + AccountStore
        + WorkspaceStore
        + GroupStore
        + SpaceStore
        + PageStore
        + AttachmentStore
        + SearchStore
        + RevisionStore
        + CommentStore
        + ShareStore
        + TemplateStore
        + PasskeyStore,
    A: Authorizer,
    E: RustEmbed + 'static,
{
    Router::new()
        .route("/health", get(health::<S, A>))
        .route(
            "/ws/pages/{page}",
            get(ws::upgrade::<S, A>)
                .route_layer(from_fn_with_state(state.clone(), session::require::<S, A>))
                .route_layer(from_fn_with_state(state.http.clone(), api::check_origin)),
        )
        .route(
            "/ws/events",
            get(ws::upgrade_events::<S, A>)
                .route_layer(from_fn_with_state(state.clone(), session::require::<S, A>))
                .route_layer(from_fn_with_state(state.http.clone(), api::check_origin)),
        )
        .route(
            "/plugins/{id}/{version}/{*path}",
            get(plugins::serve::<S, A>),
        )
        .nest("/api/v1", api::router(&state))
        .route("/api/v1/", any(api::not_found))
        .merge(public::routes(&state))
        .fallback_service(get(assets::serve::<E>))
        .layer(map_response_with_state(
            Arc::new(security::SecurityHeaders::new(
                state.files.download_origin().as_deref(),
            )),
            security::add_headers,
        ))
        .with_state(state)
}

async fn health<S: DocStore, A: Authorizer>(State(state): State<AppState<S, A>>) -> StatusCode {
    if state.registry.healthy() && state.store.ping().await.is_ok() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

/// Serves until `shutdown` resolves, then closes every socket and flushes every room.
pub async fn serve<
    S: DocStore
        + AccountStore
        + WorkspaceStore
        + GroupStore
        + SpaceStore
        + PageStore
        + AttachmentStore
        + SearchStore
        + RevisionStore
        + CommentStore
        + ShareStore
        + TemplateStore
        + PasskeyStore,
    A: Authorizer,
    E: RustEmbed + 'static,
>(
    listener: TcpListener,
    state: AppState<S, A>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let registry = state.registry.clone();
    let sockets = state.sockets.clone();
    let watcher = tokio::spawn(watch_access(
        registry.clone(),
        state.authorizer.clone(),
        state.access.clone(),
        state.socket.recheck,
    ));
    let (stop, stopped) = oneshot::channel::<()>();
    let app = router::<S, A, E>(state).into_make_service_with_connect_info::<SocketAddr>();
    let listener = axum::serve::ListenerExt::tap_io(listener, cut_stalled_reader);
    let mut http = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = stopped.await;
        })
        .into_future();

    tokio::select! {
        result = &mut http => {
            watcher.abort();
            return result.context("the HTTP server stopped");
        }
        () = shutdown => {}
    }
    watcher.abort();
    let _ = stop.send(());

    // Before waiting on HTTP: a client that stalls mid-request must not hold back the flush.
    let flushed = registry.shutdown().await;
    if timeout(HTTP_GRACE, http).await.is_err() {
        tracing::warn!("some HTTP connections did not end in time");
    }
    // Upgraded sockets outlive `axum::serve`, and they still have a close frame to send.
    if timeout(SOCKETS_GRACE, sockets.closed()).await.is_err() {
        tracing::warn!("some sockets did not close in time");
    }
    flushed.context("some edits could not be flushed")
}
/// How long sent data may wait for the client to take it before the kernel closes the connection.
/// A client that never reads would otherwise hold its answer, and a public page its turn, forever.
const SEND_TIMEOUT: Duration = Duration::from_secs(60);

/// Sets `TCP_USER_TIMEOUT` on an accepted socket. Elsewhere than Linux nothing cuts such a client.
fn cut_stalled_reader(stream: &mut TcpStream) {
    #[cfg(target_os = "linux")]
    if let Err(error) = socket2::SockRef::from(&*stream).set_tcp_user_timeout(Some(SEND_TIMEOUT)) {
        tracing::debug!(%error, "TCP_USER_TIMEOUT not set");
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_accepted_socket_cuts_a_client_that_never_reads() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (mut accepted, _) = listener.accept().await.unwrap();
        cut_stalled_reader(&mut accepted);
        let set = socket2::SockRef::from(&accepted)
            .tcp_user_timeout()
            .unwrap();
        assert_eq!(set, Some(SEND_TIMEOUT));
    }
}
