# Put it behind a reverse proxy

This page is for those who open cadocs to other people. At its end, cadocs answers at `https://` your domain, through Caddy or nginx, with live editing working.

You need cadocs running on `127.0.0.1:3000`, as [Docker](./docker) and [the binary](./binary) start it, a domain name whose DNS points at the server, and ports 80 and 443 open for the certificate.

<!--@include: ../../docs/OPERATIONS.md#reverse-proxy-->

## Steps

1. Set `CADOCS_PUBLIC_URL` to the `https://` address, with no path: in `compose.yaml`, or in `/etc/cadocs.env` for the binary.
2. Set `CADOCS_TRUSTED_PROXIES` to where the proxy connects from. With Docker and a proxy on the host, that is the bridge network, `172.16.0.0/12`, as in the Compose file. Check it: `docker network inspect cadocs_default` (your folder's name, then `_default`) shows the subnet Docker gave the network. If that subnet is not inside `172.16.0.0/12`, such as `192.168.0.0/20`, set `CADOCS_TRUSTED_PROXIES` to it instead. With the binary and a proxy on the same host, `127.0.0.1`.
3. Restart cadocs: `docker compose up -d`, or `sudo systemctl restart cadocs`.
4. Write the proxy's configuration above, with your domain in place of `wiki.example.org`, in `/etc/caddy/Caddyfile` or `/etc/nginx/conf.d/cadocs.conf`, then reload it: `sudo systemctl reload caddy`, or `sudo nginx -t && sudo systemctl reload nginx`. With nginx, the certificate must exist first, for example from `sudo certbot certonly --nginx -d wiki.example.org`.
5. Open the `https://` address. Log in, or open the setup link if you have not set up the first account yet, as the setup line now shows this address.
6. Open a page. The top bar shows `synced · 1 online`.

## When it fails

- The top bar shows `offline, retrying` and the page stays grey: the proxy does not forward the WebSocket upgrade, or closes it. With nginx, check the `Upgrade` and `Connection` headers and `proxy_http_version 1.1`.
- Login or any form answers `forbidden`: `CADOCS_PUBLIC_URL` differs from the address in the browser's bar, for example `http` against `https`, or `www.` added.
- An upload or an import fails, and nginx's error log shows `client intended to send too large body`: raise `client_max_body_size`.
