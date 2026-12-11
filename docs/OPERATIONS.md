# Operations

How cadocs is configured and run: the reference. For a task, step by step (install behind a proxy, set up mail, back up, upgrade), follow the [user guide](https://mathieumarthy.github.io/cadocs/), which includes these sections. Default values are starting points, and the benchmark may change them.

## Configuration

Environment variables only, so no config file format has to be parsed or documented.

### Server

| Variable | Default | Meaning |
| --- | --- | --- |
| `CADOCS_DATA_DIR` | `./data` | Data folder, on a local disk |
| `CADOCS_RUN_AS` | unset | `uid:gid` that a server started as root falls back to. Started as root with this set, every command first becomes the owner of the data folder, or this user once the folder is given to it when root owns the folder (ADR 0025). Unset or empty, and for any other user, nothing changes. The Docker image sets `65532:65532` |
| `CADOCS_BIND` | `127.0.0.1:3000` | Listen address |
| `CADOCS_PUBLIC_URL` | none, required | Public URL: a scheme, a host and an optional port, with no path, as cadocs lives at the root of its host. Sets the allowed `Origin`, and the `Secure` cookie flag when it is `https`. `cadocs` refuses to start without it |
| `CADOCS_TRUSTED_PROXIES` | empty | Proxies allowed to set `X-Forwarded-For`, comma-separated: addresses or blocks such as `172.18.0.0/16`. The rightmost address no listed proxy covers is the client |
| `CADOCS_LOG` | `info` | Log filter |

### Changing the public URL

A new `CADOCS_PUBLIC_URL` on the same data logs everyone out, as browsers keep cookies by host, and its links, in mail and in the setup line, use the new address. A new host also leaves passkeys behind, since each belongs to the host it was made on, and needs the redirect URI changed at each OIDC provider. A new scheme or port alone keeps passkeys.

### Collaboration

| Variable | Default | Meaning |
| --- | --- | --- |
| `CADOCS_FLUSH_INTERVAL_MS` | `500` | Interval between flushes of a room |
| `CADOCS_COMPACT_UPDATES` | `500` | Stored updates of a page that trigger compaction |
| `CADOCS_ROOM_IDLE_SECS` | `60` | Delay before an empty room unloads |
| `CADOCS_ROOM_QUEUE_BYTES` | `4194304` | Unflushed updates a room may hold |
| `CADOCS_ROOM_MEMORY_MB` | `72` | What loaded rooms may take together, 1 to 1048576, counted as 12 times each document's encoded size and at least 64 KiB per room. It is the only bound on loaded rooms (ADR 0022). Past it, idle rooms unload first, then new connections get `503`. Rooms load one at a time, so the room that crosses it is the only one over |
| `CADOCS_MAX_SOCKETS` | `512` | Open WebSockets of any kind. Past this, `503`. `DocRegistry` holds the count, for page and events sockets alike |
| `CADOCS_MAX_FRAME_BYTES` | `8388608` | Largest incoming frame |
| `CADOCS_SEND_QUEUE` | `256` | Queued messages per socket. Also the events a workspace hub keeps, up to 4096, which an events socket may fall behind by before it gets `resync` |
| `CADOCS_PING_SECS` | `30` | Ping interval |
| `CADOCS_SOCKET_RECHECK_SECS` | `60` | Time between two checks of every open socket: the longest a socket outlives its session, or a change made by a command beside the server. A change made through the API closes sockets at once |
| `CADOCS_PING_TIMEOUT_SECS` | `90` | Silence before a socket closes, and the longest a single send may take. Must be above `CADOCS_PING_SECS` |
| `CADOCS_DOC_READS` | `2` | Concurrent document reads outside a room, at least 1 ([ARCHITECTURE.md](https://github.com/MathieuMarthy/cadocs/blob/main/docs/ARCHITECTURE.md#reading-a-document-outside-a-room)) |

`CADOCS_MAX_ROOMS` is no longer read: the room budget bounds loaded rooms (ADR 0022). A server that still gets it starts and logs at `warn` that it is ignored. To keep fewer rooms, lower `CADOCS_ROOM_MEMORY_MB`.

### Content

| Variable | Default | Meaning |
| --- | --- | --- |
| `CADOCS_SESSION_DAYS` | `30` | Session lifetime, 1 to 3650, extended by use |
| `CADOCS_WORKSPACE_CREATION` | `all` | Who creates workspaces: `all`, any user, or `admins`, instance admins only (ADR 0024). Each workspace has its own `CADOCS_WORKSPACE_QUOTA_MB`, so with `all` a user's storage grows with the workspaces they create |
| `CADOCS_PLUGIN_UPLOAD` | unset | `true` lets the instance admin install and remove plugin versions from the admin screen, with their password, and with no restart (ADR 0036). Unset, empty or `false`, those routes answer `404` and plugins are installed on the server only. **Warning:** a plugin's JavaScript runs on the instance's origin with each user's session, so with this on, whoever holds an instance admin's password can take over every account that loads it. Turn it on only if you trust every instance admin as you trust someone with a shell on the server. Uploads also need `plugins/` writable by the server, on the filesystem of the data folder |
| `CADOCS_MAX_UPLOAD_MB` | `25` | Largest attachment, 1 to 1048576 |
| `CADOCS_WORKSPACE_QUOTA_MB` | `0` | Attachment storage per workspace, `0` for no limit, at most 1048576 |
| `CADOCS_MAX_IMPORT_MB` | `100` | Largest import body, and the most a zip may unpack to, one page or many with their attachments, 1 to 1048576. Written to `data/tmp` as it arrives |
| `CADOCS_TRASH_DAYS` | `30` | Time in the trash before purging, 1 to 3650. The purge runs at start and then every hour |
| `CADOCS_REVISION_PAUSE_SECS` | `120` | Pause in editing that creates a revision. `0` takes one after each flush |
| `CADOCS_REVISION_MAX_SECS` | `600` | Longest editing time without a revision. At least the pause |
| `CADOCS_REVISION_KEEP_DAYS` | `30` | All revisions are kept this long. After that, one per day remains |

### Files

Attachments go to `data/files/` unless `CADOCS_FILE_STORE` is `s3` (ADR 0020). S3 needs a build with the `s3` feature (`cargo build --release --features s3`): a default build refuses `s3` at startup and carries no S3 code. The server checks the bucket with a `HEAD` at startup and refuses to start if it fails.

| Variable | Default | Meaning |
| --- | --- | --- |
| `CADOCS_FILE_STORE` | `local` | `local` or `s3` |
| `CADOCS_S3_ENDPOINT` | | Required for `s3`. The server's URL, `http` or `https`, with no path or credentials, such as `https://s3.internal.example.org`. Requests are path-style |
| `CADOCS_S3_BUCKET` | | Required for `s3`. The bucket must exist |
| `CADOCS_S3_ACCESS_KEY_ID` | | Required for `s3` |
| `CADOCS_S3_SECRET_ACCESS_KEY` | | Required for `s3`, unless the next one is set. Never both |
| `CADOCS_S3_SECRET_ACCESS_KEY_FILE` | | A file holding the secret, for container secrets. A final newline is ignored |
| `CADOCS_S3_REGION` | `us-east-1` | Used in signatures. Self-hosted servers accept the default |
| `CADOCS_S3_PREFIX` | empty | Put before every key, so applications can share a bucket. Segments such as `apps/cadocs`, with no leading `/`, no empty segment and no `.` or `..`. A `/` is added if missing. Two cadocs instances must never share a bucket and prefix: each one's cleanup would delete the other's files |
| `CADOCS_S3_DOWNLOADS` | `proxy` | `proxy`: the server streams each file. `redirect`: after the access check, the server answers `302` to a presigned link for safe images, and the browser fetches them from S3. Other files are still streamed. Use it only if browsers can reach `CADOCS_S3_ENDPOINT` |
| `CADOCS_S3_LINK_SECS` | `3600` | Lifetime of a presigned link, 2 to 604800. A link is the same for half of it, so browsers keep files in cache, and a leaked link works at most this long |
| `CADOCS_S3_CA_FILE` | | A PEM bundle trusted besides the system roots, for an internal certificate authority |

### Mail

Mail is off unless `CADOCS_SMTP_HOST` is set (ADR 0026). Off, accounts come from first-run setup and invitations, and an instance admin makes reset links. On, cadocs hands each message to this relay, one connection per message, and keeps none: a message the relay cannot take is logged and lost. The server tries the relay at start and logs whether it answers. A relay that is down does not stop the start. `cadocs test-mail <email>` sends one message and prints what the relay answered.

With mail on, the login screen links to a form that mails a reset link to the address of an account, and to registration: anyone gets a 6-digit code at their address, and the code, a name and a password make an account that belongs to no workspace. `CADOCS_WORKSPACE_CREATION=admins` and `CADOCS_WORKSPACE_QUOTA_MB` bound what a stranger can then store. `CADOCS_REGISTRATION=closed` keeps recovery and turns registration off. Codes are hashed with a key new at each start, so a restart kills the codes not used yet: they live 10 minutes anyway. Messages wait in memory, 64 at most, for one of 4 connections to the relay. One that waited two minutes, or arrives when 64 already wait, is logged and dropped. Nothing waits on disk, so a restart loses what was not sent: the person asks again.

Each account can also turn on a second factor in its account screen, once a code mailed to its address proved that address: a login then asks for a code mailed after the password. That ties the account to its mailbox, as recovery already does. Turning mail off later does not lock anyone out: without a relay the factor is not asked for, and the server logs at start how many accounts have it on. `cadocs reset-password` does not turn it off.

| Variable | Default | Meaning |
| --- | --- | --- |
| `CADOCS_SMTP_HOST` | unset | The relay: a host name or an address, with no scheme or port. Unset or empty turns mail off, whatever the others say. An empty value of any setting below counts as unset |
| `CADOCS_SMTP_FROM` | | Required with a host. The sender, as `wiki@example.org` or `Team wiki <wiki@example.org>`. Its domain, in ASCII, is also the name cadocs greets the relay with |
| `CADOCS_SMTP_TLS` | `starttls` | `starttls`: plain, then `STARTTLS`, and no message if the relay does not offer it. `tls`: TLS from the first byte. `none`: plain text, for a relay on the same host or a private network. The certificate is checked against the system roots |
| `CADOCS_SMTP_PORT` | `587`, `465` or `25` | By default the port of the chosen `CADOCS_SMTP_TLS`, in that order |
| `CADOCS_SMTP_USERNAME` | | For a relay that asks for a login. Needs a password, and is refused with `CADOCS_SMTP_TLS=none` |
| `CADOCS_SMTP_PASSWORD` | | The password, unless the next one is set. Never both |
| `CADOCS_SMTP_PASSWORD_FILE` | | A file holding the password, for container secrets. A final newline is ignored |
| `CADOCS_REGISTRATION` | `open` | `open`: with mail on, anyone can make an account, and anyone an OIDC provider lets in makes one at their first login. `closed`: no one can, mail serves recovery, and a provider only logs into accounts already linked to it. Without mail or a provider no one registers, whatever this says |

A Postfix on the same Docker network that relays for it needs only `CADOCS_SMTP_HOST=postfix`, `CADOCS_SMTP_TLS=none` and `CADOCS_SMTP_FROM`.

### Single sign-on (OIDC)

Logins through OpenID Connect providers, such as Authentik or Keycloak, beside passwords (ADR 0028). None unless `CADOCS_OIDC_PROVIDERS` names one. Each provider has an id, of lowercase letters and digits, which names its settings and its routes. Register cadocs at the provider as a confidential client using the authorization code flow, with this redirect URI:

```
<CADOCS_PUBLIC_URL>/api/v1/auth/oidc/<id>/callback
```

The provider must sign ID tokens with RS256, and give the `email` claim: cadocs asks for the `openid email profile` scopes and sends the secret with HTTP Basic (`client_secret_basic`). It reaches the provider over HTTPS, checked against the system roots, or over plain HTTP only on a loopback address. A login fetches the discovery document and the keys each time, so nothing stays in memory between logins, and a provider that is down only fails its own logins.

A person is the provider's subject (`sub`), not an address. At their first login, someone with no account gets one, with no password and no workspace, unless `CADOCS_REGISTRATION=closed` or setup is pending: the provider decides who gets in, so let it admit only the people the wiki is for. Someone whose address an account already holds is sent back to the login screen: they log in as before and link the provider from their account. A login through a provider asks for no code by mail and no authenticator app: the provider's own second factor applies. A disabled account stays shut whatever the provider says.

| Variable | Default | Meaning |
| --- | --- | --- |
| `CADOCS_OIDC_PROVIDERS` | unset | The ids of the providers, separated by commas, as `keycloak,authentik`. Unset or empty turns OIDC off |
| `CADOCS_OIDC_<ID>_ISSUER` | | Required. The issuer, exactly as the provider's discovery document names it, with no query: `https://sso.example.org/realms/main` for Keycloak, `https://sso.example.org/application/o/<slug>/` for Authentik |
| `CADOCS_OIDC_<ID>_CLIENT_ID` | | Required. The client id the provider gave |
| `CADOCS_OIDC_<ID>_CLIENT_SECRET` | | The client secret, unless the next one is set. Never both |
| `CADOCS_OIDC_<ID>_CLIENT_SECRET_FILE` | | A file holding the secret, for container secrets. A final newline is ignored |

`<ID>` is the id in capitals: `keycloak` reads `CADOCS_OIDC_KEYCLOAK_ISSUER`. A failed login logs why at `warn`, and the person lands on `/login?oidc=failed`; `taken` and `closed` are the two refusals above.

The login screen shows one button per provider, labelled with its id. Someone who has an account links a provider on the account screen, which also unlinks it, except when it is their only way in: an account made by a provider has no password until it gets one through a reset link. A person with the authenticator app on skips it through a provider, whose own factors apply, and the account screen says so.

#### Manual check against a real provider

No test reaches a provider over TLS, so check each one you deploy against, with the redirect URI above registered:

1. Start cadocs with the four settings, and open `/login`: the provider's button shows.
2. Log in as a new person: an account exists with no password, then log out and in again: the same account.
3. As an account with a password, link the provider on the account screen and log in through it: the same account, not a new one.
4. With the address of an existing account and no link: the login screen says `taken`.
5. Unlink it, and check that an account with no password refuses (`409`).
6. A wrong secret and a wrong issuer log a `warn` line and land on `/login?oidc=failed`.

Results so far: Keycloak 26.4 passed 1, 2, 4 and 6 on 2026-12-07, over plain HTTP on loopback, with 3 and 5 not run. Authentik not checked.

## Commands

| Command | Purpose |
| --- | --- |
| `cadocs` or `cadocs serve` | Run the server |
| `cadocs reset-password <email>` | Print a one-time reset link (ADR 0013) |
| `cadocs reset-totp <email>` | Turn off the authenticator app of an account, and its recovery codes |
| `cadocs test-mail <email>` | Send one message through the mail relay and print what it answered. Opens no database |
| `cadocs backup <dir>` | Write a consistent backup, on a running or stopped server |
| `cadocs restore <dir>` | Restore a backup into an empty data folder, on a stopped server |

Every command reads the same settings as the server, including `CADOCS_PUBLIC_URL`, so it runs with the server's environment: `docker exec` in a container, or the service's environment file. `reset-password` refuses a disabled account. It never creates or migrates the database, and refuses one of another version, so after an upgrade the server must have started once. `reset-password`, `reset-totp` and `backup` can run beside a live server, because they only open the database as an ordinary SQLite client. The exclusive lock of ADR 0006 is taken by `serve` and `restore`. [Backup and restore](#backup-and-restore) describes the last two.

## Data folder

```
data/
├── cadocs.lock      exclusive lock, held while serving
├── cadocs.db        with -wal and -shm while running; the WAL is cut back to 64 MiB after a checkpoint
├── files/           attachments, by opaque id, under two folders named from its last four digits (empty with S3)
├── plugins/         optional, the plugin library: <id>/<version>/, read at startup and after an upload (PLUGINS.md)
└── tmp/             uploads and exports in progress, emptied at startup
```

The database frees deleted pages within the hour, through the `maintain_database` job (ADR 0019). The first start on a database created before that ADR runs one `VACUUM`. It needs free disk space of about twice the size of `cadocs.db`, for the rewritten copy and the WAL that receives it. Without that space, `serve` refuses to start until space is freed.

## Deployment

### Releases

- **Platforms:** Linux `x86_64` and `aarch64`, on the `-gnu` targets. The server calls glibc's `malloc_trim` and `mallopt` (ADR 0015, ADR 0023), so a `musl` build does not link. musl's allocator is also too slow for this workload.
- **Releases:** each `v*` tag publishes, on the GitHub release, `cadocs-<tag>-<target>.tar.gz` for `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`, each with a `.sha256`, and the same with `-s3` for the build with the S3 file store. They need glibc 2.36 or later (Debian 12, Ubuntu 24.04, RHEL 10). The images are `ghcr.io/mathieumarthy/cadocs:<version>` (also `latest`) and `:<version>-s3` (also `s3`), for both architectures. The default build carries no S3 code (ADR 0020).

### Docker

The image is the binary on a distroless glibc base, with `CADOCS_DATA_DIR=/data`, `CADOCS_BIND=0.0.0.0:3000`, `CADOCS_RUN_AS=65532:65532` and one volume on `/data`. The container starts as root and the binary gives root up before it opens anything (ADR 0025): it runs as the owner of `/data`, so a bind-mounted folder you made stays yours, and as `nonroot` (uid 65532) on a named volume or on a folder root owns, such as a bind mount Docker created, which it first gives to that user. With `user:` set to anything but root it runs as that user and changes no owner, so the folder must already be writable by it. That is the way with `cap_drop: ALL`, as giving up root needs `CHOWN`, `SETUID` and `SETGID`, or where root is not allowed (`runAsNonRoot`): `user: "65532:65532"`. The image has no shell, so no `HEALTHCHECK`: an orchestrator checks `GET /health` from outside. Build it from the repository with `docker build .`, and `--build-arg FEATURES=s3` for S3.

### Compose

A Compose file, behind a proxy on the host:

```yaml
services:
  cadocs:
    image: ghcr.io/mathieumarthy/cadocs:latest
    restart: unless-stopped
    environment:
      CADOCS_PUBLIC_URL: https://wiki.example.org
      # The bridge network's gateway, which is how the proxy on the host reaches the container.
      CADOCS_TRUSTED_PROXIES: 172.16.0.0/12
    ports:
      - "127.0.0.1:3000:3000"
    volumes:
      - cadocs-data:/data
    mem_limit: 256m

volumes:
  cadocs-data:
```

To try it on one machine before the proxy is set up, set `CADOCS_PUBLIC_URL` to `http://localhost:3000` and open that address: plain HTTP works on `localhost` only.

### From source

`npm --prefix web ci && npm --prefix web run build`, then `cargo build --release` (with `--features s3` for S3), as [the Dockerfile](https://github.com/MathieuMarthy/cadocs/blob/main/Dockerfile) does. The binary embeds `web/dist`, so the front end is built first. CI builds with Rust 1.99 and Node.js 24, the Dockerfile with Rust 1.100 and Node.js 26. The binary is `target/release/cadocs`, about 20 MB, and needs nothing beside it but its data folder.

### Reverse proxy

- **TLS:** handled by a reverse proxy (Caddy, nginx, Traefik). cadocs has no TLS code. Plain HTTP works on `localhost` only, because browsers accept `Secure` cookies there.
- **WebSocket:** the proxy must forward WebSocket upgrades and keep them open past the ping interval. Without it, an open page stays grey and its top bar shows `offline, retrying` instead of `synced`.
- **Client address:** set `CADOCS_TRUSTED_PROXIES` to the address the proxy connects from, otherwise rate limits see the proxy as one client.
- **Body size:** the proxy must accept a body as large as the larger of `CADOCS_MAX_UPLOAD_MB` and `CADOCS_MAX_IMPORT_MB`.

Caddy forwards WebSocket upgrades on its own, sets `X-Forwarded-For` and gets a certificate. cadocs leaves `Strict-Transport-Security` to the proxy:

```
wiki.example.org {
	reverse_proxy 127.0.0.1:3000
	header Strict-Transport-Security "max-age=31536000"
}
```

nginx needs the upgrade forwarded (`proxy_http_version 1.1`, `Upgrade` and `Connection` headers), `proxy_read_timeout` above `CADOCS_PING_TIMEOUT_SECS`, and `client_max_body_size` at least the larger of `CADOCS_MAX_UPLOAD_MB` and `CADOCS_MAX_IMPORT_MB`. With the certificate from Let's Encrypt, in `/etc/nginx/conf.d/cadocs.conf`:

```nginx
map $http_upgrade $connection_upgrade {
    default upgrade;
    ''      close;
}

server {
    listen 443 ssl;
    server_name wiki.example.org;
    ssl_certificate     /etc/letsencrypt/live/wiki.example.org/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/wiki.example.org/privkey.pem;

    # The larger of CADOCS_MAX_UPLOAD_MB and CADOCS_MAX_IMPORT_MB.
    client_max_body_size 100m;
    add_header Strict-Transport-Security "max-age=31536000" always;

    location / {
        proxy_pass http://127.0.0.1:3000;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $connection_upgrade;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        # Above CADOCS_PING_TIMEOUT_SECS, so an idle page keeps its socket.
        proxy_read_timeout 120s;
    }
}
```

### systemd

Without Docker, run the binary as its own user with a systemd unit:

```ini
[Unit]
Description=cadocs
After=network.target

[Service]
User=cadocs
EnvironmentFile=/etc/cadocs.env
Environment=CADOCS_DATA_DIR=/var/lib/cadocs
StateDirectory=cadocs
ExecStart=/usr/local/bin/cadocs serve
Restart=on-failure
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true

[Install]
WantedBy=multi-user.target
```

`/etc/cadocs.env` holds `CADOCS_PUBLIC_URL` and the other settings, and the commands read it too: `sudo -u cadocs sh -c 'set -a; . /etc/cadocs.env; CADOCS_DATA_DIR=/var/lib/cadocs cadocs backup /srv/backups/cadocs'`.

### Sizing

- **Memory:** cadocs is meant for 10 to 30 MB idle and under 100 MB with a few dozen active users. A container limit of 256 MB leaves room for login peaks: a password hash takes 19 MB while it runs, and one runs at a time.
- **CPU:** one core is enough for a team. The measures ran each server on one core of a desktop machine, where opening a page took under 10 ms at p95 and a search over 10,000 pages under 20 ms ([MVP results](https://github.com/MathieuMarthy/cadocs/blob/main/docs/ARCHITECTURE.md#mvp-results)). A slower core, such as a Raspberry Pi's, was not measured.
- **Disk:** the database grows with pages, their revisions and the search index, and attachments are files beside it, or in S3. Keep room in `data/tmp` for uploads and imports in progress, and as much again as the data folder wherever backups go: a backup copies the database, `files/` and `plugins/`.

## S3

An object's key is `CADOCS_S3_PREFIX`, then the file's path under `data/files/`: `<prefix>/ab/89/0190a1b2-…-0123456789ab`. A local folder therefore moves to S3 as it is, and back:

1. Stop the server.
2. Copy the files: `mc mirror data/files/ <alias>/<bucket>/<prefix>/`, or `rclone copy data/files/ <remote>:<bucket>/<prefix>/`.
3. Set `CADOCS_FILE_STORE=s3` and the `CADOCS_S3_*` settings, then start the server.

The local files can be deleted once the server serves them from S3. Uploads still go through `data/tmp`, which needs room for `CADOCS_MAX_UPLOAD_MB` per upload in progress.

Give cadocs its own key, limited to its bucket and prefix. With bucket versioning on, a compromised server can delete objects, but not their earlier versions. A policy for MinIO or any S3 server that reads IAM policies:

```json
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Effect": "Allow",
      "Action": ["s3:GetObject", "s3:PutObject", "s3:DeleteObject"],
      "Resource": ["arn:aws:s3:::wiki/cadocs/*"]
    },
    {
      "Effect": "Allow",
      "Action": ["s3:ListBucket"],
      "Resource": ["arn:aws:s3:::wiki"],
      "Condition": { "StringLike": { "s3:prefix": ["cadocs/*"] } }
    }
  ]
}
```

`HEAD` on the bucket at startup is allowed by `s3:ListBucket`. The orphan cleanup lists the prefix and needs listings in the S3 XML namespace, as AWS, MinIO, Garage and Ceph send them: a gateway that drops it makes that job fail on every run, while uploads and downloads keep working.

In `redirect` mode, only safe images (AVIF, GIF, JPEG, PNG, WebP) are redirected, and S3 serves them with the type, disposition and cache lifetime cadocs signed into the link. Every other file, SVG and HTML included, is still streamed by cadocs, with its sandbox CSP and `nosniff`, because S3 sends neither and its origin may be shared. `img-src` in the CSP adds the endpoint's origin.

## Security

- **First run:** until the first account exists, `cadocs serve` logs `first-run setup is pending: open <public url>/setup/<code> to create the first account` at each start. Setup needs that code, so whoever reaches the instance first cannot claim it (ADR 0021). Read it with `docker logs cadocs` or `journalctl -u cadocs`. The code changes at each start, and a log filter above `warn` hides it.
- **Writers are trusted:** anyone with write access to a page can crash the server with a crafted update, which loses unflushed edits (ADR 0014). Give write access to known people only. Public shares stay read-only.
- **Authenticator app:** any account can turn on TOTP in its account screen, with or without mail. A login then asks for a code from the app, or one of ten recovery codes shown when the app was set up, and no longer mails a code. Each account gets 5 guesses at the code at once, then one a minute, counted only after a right password. Someone who lost both the app and the codes gets back in through `cadocs reset-totp <email>`, which turns the app off and leaves the password alone: `reset-password` is the other half when that is lost too. Neither a reset link nor an admin can turn the app off. The app's secret is stored readable, since the server computes the codes from it, so a backup of the database deserves the care of the server itself (ADR 0027).
- **Passkeys (ADR 0032):** any account can register passkeys from its account screen, with its password (or, made by a provider, a login of the last 10 minutes). A passkey logs in with no address and no second factor, since it verifies the user itself. Browsers allow passkeys only on a domain name or `localhost`, over HTTPS or on `localhost`: an instance reached by an IP address has none. A passkey belongs to the host of `CADOCS_PUBLIC_URL`, so changing that host leaves every passkey dead, to be removed and registered again. A password reset, from a mailed link or `cadocs reset-password`, removes every passkey of the account.
- **TLS:** the session cookie is `__Host-session` over HTTPS, so no other host of the domain can set or replace it. Let the proxy send `Strict-Transport-Security`, which cadocs leaves to it (with Caddy: `header Strict-Transport-Security "max-age=31536000"`).
- **Invitations (step 73):** an admin of any workspace can find the accounts of the whole instance, by a word of their name or the start of their address, 3 characters at least, 10 at most per search, 30 searches at once then one a second. Someone who is admin of a workspace of their own, which any user can make by default (ADR 0024), can so list the names and addresses of the instance slowly. Decided when V1.2 started, so that inviting someone does not need their exact address; set `CADOCS_WORKSPACE_CREATION=admins` where the list of accounts must stay private. An invitation made for an account is accepted by id without the link, and only by the account that held the address when it was made, so moving to an address does not collect its invitations. Without a relay an address is not proven: an account that took one before the invitation was made gets it, and the admin sees its name in the suggestions.
- **Accepted by the review of step 24:**
  - Password guesses are limited per client (a burst of 10, then one every 15 seconds), not per account, and hashes run one at a time. Many addresses can guess in parallel, and a flood of logins makes others wait, then answer `503`. On an instance open to the internet, a limit at the proxy helps.
  - A session lasts `CADOCS_SESSION_DAYS` after its last use, with no absolute limit. Logout, a password change or reset, disabling and deletion end it.
  - Invitation links can be read without a limit: a token has 256 bits, so this only costs a hash and a read per request.
  - An attachment id works as a key inside its workspace ([PERMISSIONS.md](https://github.com/MathieuMarthy/cadocs/blob/main/docs/PERMISSIONS.md#special-cases)).
- **Accepted at the end of the MVP:** a user who can invite learns whether an address has an account, from `has_account` in `GET /invitations/{token}`, and, without a relay, from the `409` of `PATCH /me`. Hiding it would leave the invitation page unable to choose between login and sign-up, and needs mail to answer a taken address. It reveals no content and needs an account.
  - A page's position key grows a little with each move between two close siblings, so an editor scripting moves can make the keys of their own spaces long. Writers are trusted.
  - `style-src` allows inline styles (see below). Scripts only load from the instance itself.
- **Accepted by the review of step 55** (shares, OIDC, TOTP, comments):
  - Unlinking a provider needs a session but not the password, and does not end the sessions it opened. Someone holding a stolen session can untie the owner's provider, which costs the owner single sign-on, not the account. A password reset ends every session and unties every provider.
  - `cadocs reset-totp` leaves the providers tied: run `reset-password` too when the account may be in other hands.
  - With the default `CADOCS_REGISTRATION=open`, a provider that lets people set an address they do not hold can make an account under someone else's address, unverified, before its owner arrives. The owner takes it back with a reset link, which unties the provider. Prefer providers that prove addresses, or close registration.
  - A client that reads a public page slowly, or not at all, holds one of 16 render turns, 4 at most per address, for at most 60 seconds, then loses the turn and the page; the kernel also closes a connection whose data waits 60 seconds (`TCP_USER_TIMEOUT`, Linux only). Clients from 4 addresses that keep reconnecting can make public pages answer `503`, while logged-in use is unaffected. Behind a proxy, set `CADOCS_TRUSTED_PROXIES`, or every visitor counts as the proxy's address and shares its 4 turns. A download paused for more than a minute is cut, and so is a public page whose HTML takes more than 60 seconds to reach a slow link (about 3 MB at 400 kbit/s; images are separate requests). A proxy that buffers answers, as nginx does by default, takes that load instead.

## Security headers

Sent on every response, unless a handler sets its own value.

| Header | Value |
| --- | --- |
| `Content-Security-Policy` | `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'` |
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `same-origin` |

With `CADOCS_S3_DOWNLOADS=redirect`, `img-src` also lists the origin of `CADOCS_S3_ENDPOINT`. `style-src` needs `'unsafe-inline'` because ProseMirror and table column widths use inline styles. Public pages use a stricter policy, with `script-src 'none'`, and `X-Robots-Tag: noindex` unless the share allows indexing.

## Backup and restore

A backup is a folder with `cadocs.db`, from `VACUUM INTO`, a copy of `files/`, and a copy of `plugins/`, the plugins installed by hand or from the admin screen (ADR 0036). With S3, the backup holds the database and `plugins/` only, and the files are backed up on the S3 side: bucket versioning, replication or a mirror. Restoring an older database beside a newer bucket leaves orphans, which the cleanup removes.

`cadocs backup <dir>` runs beside a live server, or a stopped one, and creates `<dir>` if needed. It refuses a folder inside the data folder, or one that holds it.

1. It copies the files, then the database, then the files again. A file the database points to was there for the first pass or is new for the second, and a file newer than the database is at worst an orphan, which the cleanup job removes. Only a file uploaded between the first pass and the database copy, then dropped as an orphan before the second pass reaches it, can be missing from a backup whose database points to it.
2. Each copy goes to a `.partial` file, then takes its name, so a run cut short leaves the previous `cadocs.db` whole.
3. Running it again into the same folder replaces `cadocs.db` and copies only the files the folder lacks, as an attachment never changes once stored. It never deletes a file from the backup folder, so files deleted since the last run stay there, and a restore brings them back as orphans that the cleanup removes. Start a new folder, for example one per day, to keep several backups and to let old files go.
4. `plugins/` is copied whole after the database, to `plugins.partial`, which then replaces the backup's `plugins/`, so a plugin version removed since the last run does not come back with a restore.

`VACUUM INTO` reads one snapshot and rewrites the database without its free pages, so the copy is often smaller than `cadocs.db`. It holds a read transaction while it runs, during which the WAL can grow past its usual size: the server keeps writing. The command prints the number of files it copied.

`cadocs restore <dir>` runs on a stopped server: it takes the lock `serve` takes, and refuses a data folder that holds a database (`cadocs.db`, or a leftover `-wal` or `-shm`). A folder with no database counts as empty, so a restore cut short can simply be run again. It checks the backup's database with `PRAGMA quick_check` and refuses one from a newer cadocs. An older one is fine: the next start migrates it. It copies the files and `plugins/`, then moves the database in last. With S3 it copies the database and `plugins/` only, whatever else the backup folder holds.

With Docker, the backup folder is a second mount:

```sh
docker exec cadocs cadocs backup /backup                 # with /backup mounted in the container
docker compose stop cadocs
docker compose run --rm -v ./backup:/backup cadocs restore /backup   # into an empty volume
```

Both commands run as the server does, as the owner of the data folder, which must be able to write to the backup folder, and to read it for a restore.

Restoring on a stopped server replaces the data folder. Browsers still open on older content push their newer edits back when they reconnect, which is normal CRDT behaviour.

## Upgrades

- Migrations run at startup, inside transactions, and the server refuses to start if the database is newer than the binary.
- There are no down migrations. Take a backup first, and roll back by restoring it.
- Releases follow semantic versioning from V1. Every release can upgrade from any earlier one.

## Failure behaviour

| Failure | Behaviour |
| --- | --- |
| Flush fails (disk full, I/O error) | Updates stay in the room queue and the flush retries with backoff. `/health` returns `503`. See below |
| Room queue full while flushes fail | The room stops accepting updates and closes its write sockets with `1013`. Clients keep their edits and resend them when they reconnect |
| Page deleted under a live room | The next flush drops the room's edits and closes its sockets with `4404`. `/health` stays `200` |
| Upload hits a full disk | The upload fails with `500`, its temporary file is removed, and nothing is recorded |
| S3 unreachable or refusing | At startup, the server does not start. Later, an upload fails with `500` and records nothing, and a download in `proxy` mode fails with `500`. In `redirect` mode the link is still given, and the browser gets the error from S3 |
| Job fails | Retried with backoff, then kept as `failed` for inspection |
| Second instance on the same folder | Refuses to start, because of the lock |

While a flush is failing, edits exist only in memory and in the clients. A process crash in that state loses what no client still holds.
