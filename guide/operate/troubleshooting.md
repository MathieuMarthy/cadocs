# Fix a problem

This page is for whoever runs the server, when someone reports that something does not work. Find what they see, then follow the fix.

Most answers are in the log: `docker compose logs cadocs`, or `journalctl -u cadocs` with the binary. An error at start ends the process, and its last lines say why.

## A page stays grey and says `offline, retrying`

The editor reaches cadocs through a WebSocket, and the proxy does not let it through.

- With nginx, the `location` lacks the upgrade lines. Add `proxy_http_version 1.1` and the `Upgrade` and `Connection` headers, as in [the proxy page](../install/reverse-proxy), then `nginx -s reload`.
- Another proxy, a CDN or a firewall in between may block WebSockets. Try from the server itself, through the proxy, to rule out the network.

## A page flips between `synced` and `offline, retrying`

The socket opens, then the proxy closes it when nothing passes for a while. cadocs sends a ping every 30 seconds (`CADOCS_PING_SECS`), so the proxy's idle timeout must be longer: with nginx, `proxy_read_timeout 120s;` as in [the proxy page](../install/reverse-proxy). A timeout of a few seconds gives this flipping.

## A page says `storage failing, retrying`

cadocs cannot write to its data folder: the disk is full, or it fails. Edits wait in memory and in the browsers. Free space at once, then look at [When things fail](./failures).

## Login says `wrong email or password`

- The password is wrong. With mail on, the person uses `forgot your password?`. Without it, an instance admin makes a reset link, or you print one on the server:

  ```sh
  docker compose exec cadocs cadocs reset-password ada@example.org
  ```

  It prints a link such as `https://wiki.example.org/reset-password/8cfc08…5e2fcf`, which works once, for an hour. `no account uses ada@example.org` means the address is wrong.

- The account is disabled. An instance admin enables it again in the admin screen. The login says the same as for a wrong password, on purpose.

## Login says `too many attempts, retry in 15s`

Someone tried too many passwords from this address. It waits, then allows one try every 15 seconds. When this happens to everyone at once, cadocs counts every visitor as the proxy: set `CADOCS_TRUSTED_PROXIES`, as in [Set the address and the port](../configure/address).

## Login says `forbidden`

The browser opened cadocs at another address than `CADOCS_PUBLIC_URL`, such as `http://127.0.0.1:3000` for `http://localhost:3000`. Open the address of `CADOCS_PUBLIC_URL`, or [change it](../configure/address).

## Someone lost their authenticator app

If they kept their recovery codes, one of them replaces the app's code at login. Otherwise, turn the app off for them, and let them set it up again:

```sh
docker compose exec cadocs cadocs reset-totp ada@example.org
```

It prints `the authenticator app of ada@example.org is off`. When the account may be in someone else's hands, run `reset-password` too.

## A passkey says `this passkey does not work here any more`

The account no longer has that passkey: a password reset removes them all. The person logs in with their password and registers the passkey again in their account screen. After a change of the host of `CADOCS_PUBLIC_URL`, the browser no longer offers the old passkeys at all: each person removes them and registers new ones.

## Mail does not arrive

First, check that mail is on: with no mail, the login screen says `forgot your password? ask an administrator for a reset link.` Then send a test message, which prints what the relay answers:

```sh
docker compose exec cadocs cadocs test-mail you@example.org
```

When the test works but a message from the wiki is missing, look in the log for the line that says why:

```
WARN cadocs_mail::outbox: a message was lost, the relay failed: Connection error: Connection refused (os error 111)
```

cadocs does not try again: the person asks again once the relay works. [Send mail](../configure/mail#when-it-fails) lists each error of the relay.

## Login through a provider fails

The login screen says `the login through your provider did not work`. [Log in through a provider](../configure/oidc) lists each cause and the line of the log that names it.

## cadocs does not start

The last lines of the log say why:

- `Error: CADOCS_PUBLIC_URL is required`, or `invalid CADOCS_...`: a setting is missing or wrong, see [Configure](../configure/).
- `is in use by another server`: a second cadocs runs on the same data folder.
- `migration ... was previously applied but is missing`: the database comes from a newer release, see [Go back](./upgrade#go-back).
- `Address already in use`: another program holds the port, see [Set the address and the port](../configure/address).
