# Install

This section is for whoever runs the server. At its end, cadocs runs on your machine, behind a reverse proxy with TLS, and you have written its first page.

You need a Linux server, `x86_64` or `aarch64`, a shell on it, and a domain name pointing at it for the proxy. cadocs runs as one program with one data folder: no database server, cache or queue to install beside it.

1. Start cadocs, one of three ways:
   - [Run with Docker Compose](./docker), the quickest.
   - [Run the release binary](./binary), with systemd and no Docker.
   - [Build from source](./source), to run code that is not released yet.
2. [Set up the first account](./first-run), with the link the server logs, and write a first page.
3. [Put it behind a reverse proxy](./reverse-proxy), Caddy or nginx, so others reach it over HTTPS.
4. [Size the server](./sizing): memory, CPU and disk.

On one machine, you can try cadocs at `http://localhost:3000` with steps 1 and 2 alone, then add the proxy.
