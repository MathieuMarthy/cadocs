# Set the address and the port

This page is for whoever runs the server. At its end, cadocs knows the address people open, listens where your proxy expects it, and sees each person's own address behind the proxy.

You need cadocs installed, by [Docker](../install/docker) or [the binary](../install/binary).

## Steps

1. Set `CADOCS_PUBLIC_URL` to the address people type in their browser: a scheme, a host, and a port only if it is not the scheme's own, with no path.

   ```
   CADOCS_PUBLIC_URL=https://wiki.example.org
   ```

   It is the one setting cadocs needs. Without it, the server stops at start with `Error: CADOCS_PUBLIC_URL is required`.

2. Choose where cadocs listens, with `CADOCS_BIND`. The binary listens on `127.0.0.1:3000`, where only a proxy on the same machine reaches it. To use another port, `CADOCS_BIND=127.0.0.1:8080`, and point the proxy at it. With Docker, leave `CADOCS_BIND` as the image sets it and change the published port in `compose.yaml` instead: `"127.0.0.1:8080:3000"`.
3. Set `CADOCS_TRUSTED_PROXIES` to the address your proxy connects from, as [the proxy page](../install/reverse-proxy) shows. cadocs then reads each person's address from `X-Forwarded-For`, and limits login attempts per person rather than for everyone at once.
4. Restart cadocs. The log shows `listening address=` with the address of `CADOCS_BIND`: `0.0.0.0:3000` inside a container.
5. Open the address of step 1 and log in.

## Change the address later

<!--@include: ../../docs/OPERATIONS.md#changing-the-public-url-->

## When it fails

- `invalid CADOCS_PUBLIC_URL`, then `must not have a path`: cadocs lives at the root of its host. Give it its own host, such as `wiki.example.org`, rather than `example.org/wiki`.
- `must be http or https`: the scheme is missing, as in `wiki.example.org`. Write `https://wiki.example.org`.
- Login or any form answers `forbidden`: the address in the browser's bar is not `CADOCS_PUBLIC_URL`. `http` against `https`, `www.` added, or `127.0.0.1` against `localhost` all count as other addresses.
- `invalid CADOCS_TRUSTED_PROXIES`, then `has an invalid prefix`: a block such as `10.0.0.0/33` does not exist. Write addresses or blocks, separated by commas.

## Settings

<!--@include: ../../docs/OPERATIONS.md#server-->
