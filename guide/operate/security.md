# Secure an instance

This page is for whoever runs an instance that others reach, above all from the internet. At its end, you have gone through each setting that limits who gets in and what a stranger can do.

## Checklist

1. **HTTPS through the proxy.** cadocs has no TLS of its own: the [reverse proxy](../install/reverse-proxy) gives it, and adds `Strict-Transport-Security`, which cadocs leaves to it. Check it from any machine:

   ```sh
   curl -sI https://wiki.example.org | grep -i strict-transport
   ```

   You see `strict-transport-security: max-age=31536000`.

2. **Only the proxy reaches cadocs.** Keep the port published on `127.0.0.1`, as the [Compose file](../install/docker) does, and leave `CADOCS_BIND` on `127.0.0.1` for the binary.

3. **The proxy's address is trusted.** Set `CADOCS_TRUSTED_PROXIES` to it, as in [Set the address and the port](../configure/address). Without it, login limits count every visitor as one client: one person's wrong passwords then lock out everyone for a while.

4. **Who makes accounts.** With mail on, anyone can make an account by default. Set `CADOCS_REGISTRATION: closed` when people come in by invitation only. With registration open, set `CADOCS_WORKSPACE_CREATION: admins`, so that a stranger cannot create a workspace, store files in it, and list the instance's accounts through its invitation search.

5. **Write access for known people.** Anyone who can write a page can crash the server on purpose, and lose the edits of the last seconds. Give write access to people you know. Public shares are read-only.

6. **A second factor for admins.** Each account can turn on an authenticator app, or passkeys, in its account screen. Ask instance admins to do it.

7. **Backups kept like the server.** A backup holds password hashes and the secrets of authenticator apps. Store it where only the server's admins can read it.

8. **A limit at the proxy.** cadocs limits password guesses per client, but many addresses can still guess at once and slow down logins for everyone. On an instance open to the internet, limit requests to `/api/v1/auth/` at the proxy.

## Security headers

cadocs sends these headers itself. Check them with `curl -sI https://wiki.example.org`.

<!--@include: ../../docs/OPERATIONS.md#security-headers-->

## Details

<!--@include: ../../docs/OPERATIONS.md#security-->
