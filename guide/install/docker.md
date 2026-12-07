# Run with Docker Compose

This page is for anyone with Docker on a Linux server. At its end, cadocs runs in a container and its log shows the link to set up the first account.

You need Docker with its Compose plugin (`docker compose version` answers). The image `ghcr.io/mathieumarthy/cadocs` is built for `x86_64` and `aarch64`.

## Steps

1. Make a folder for cadocs, for example `~/cadocs`, and save this as `compose.yaml` in it:

<!--@include: ../../docs/OPERATIONS.md#compose-->

   Change `https://wiki.example.org` to the address people will open, or to `http://localhost:3000` for a first try on this machine, as said below the file.

2. Start it from that folder:

   ```sh
   docker compose up -d
   ```

   Docker pulls the image, then prints `Container cadocs-cadocs-1 Started` (the first part is the folder's name).

3. Read the setup link from the log:

   ```sh
   docker compose logs cadocs | grep setup
   ```

   You see one line such as this one, cut here in four:

   ```
   cadocs-1  | 2026-12-07T05:15:51.652414Z  WARN cadocs:
   first-run setup is pending:
   open http://localhost:3000/setup/4b7132…565ebb
   to create the first account
   ```

   The link is the part after `open`.

4. Go on with [Set up the first account](./first-run).

The data lives in the `cadocs-data` volume, and survives `docker compose down`. `docker compose down -v` deletes it. To keep the data in a folder beside `compose.yaml` instead, replace `cadocs-data:/data` with `./data:/data` and remove the `volumes:` block at the end.

## When it fails

- `Bind for 127.0.0.1:3000 failed: port is already allocated`: another program holds port 3000. Change the first number of the port, `127.0.0.1:3001:3000`, and the port of `CADOCS_PUBLIC_URL` with it.
- `docker compose logs cadocs` shows `Error: CADOCS_PUBLIC_URL is required`, or `must not have a path`: the address is missing, or ends with a path such as `/wiki`. cadocs lives at the root of its host.
- No setup line: someone already created the first account on this data, or the log filter hides warnings. Log in instead, or start from a new volume.

## About the image

<!--@include: ../../docs/OPERATIONS.md#docker-->
