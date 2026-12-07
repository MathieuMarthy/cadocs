# Run the release binary

This page is for those who run cadocs without Docker, as a systemd service. At its end, cadocs runs as its own user and its log shows the link to set up the first account.

You need a Linux server with glibc 2.36 or later (Debian 12, Ubuntu 24.04, RHEL 10, or newer), systemd and `sudo`.

<!--@include: ../../docs/OPERATIONS.md#releases-->

## Steps

1. Pick the release on the [releases page](https://github.com/MathieuMarthy/cadocs/releases) and your machine's target, then download the archive and its checksum, and check it:

   ```sh
   V=v0.3.2
   T=x86_64-unknown-linux-gnu    # or aarch64-unknown-linux-gnu
   curl -fsSLO https://github.com/MathieuMarthy/cadocs/releases/download/$V/cadocs-$V-$T.tar.gz
   curl -fsSLO https://github.com/MathieuMarthy/cadocs/releases/download/$V/cadocs-$V-$T.tar.gz.sha256
   sha256sum -c cadocs-$V-$T.tar.gz.sha256
   ```

   `sha256sum` answers `cadocs-v0.3.2-x86_64-unknown-linux-gnu.tar.gz: OK`.

2. Unpack it and install the binary:

   ```sh
   tar -xzf cadocs-$V-$T.tar.gz
   sudo install -m 755 cadocs-$V-$T/cadocs /usr/local/bin/cadocs
   ```

3. Make a user for it, and its settings file, `/etc/cadocs.env`:

   ```sh
   sudo useradd --system --no-create-home --shell /usr/sbin/nologin cadocs
   echo 'CADOCS_PUBLIC_URL=https://wiki.example.org' | sudo tee /etc/cadocs.env
   ```

   Use the address people will open. For a first try on this machine, `http://localhost:3000`.

4. Save the unit below as `/etc/systemd/system/cadocs.service`, then start it:

<!--@include: ../../docs/OPERATIONS.md#systemd-->

   ```sh
   sudo systemctl daemon-reload
   sudo systemctl enable --now cadocs
   ```

5. Read the setup link from the log:

   ```sh
   journalctl -u cadocs | grep setup
   ```

   You see a line ending in `first-run setup is pending: open https://wiki.example.org/setup/4b7132…565ebb to create the first account`.

6. Go on with [Set up the first account](./first-run).

To try the binary in a terminal first, with no service: `CADOCS_PUBLIC_URL=http://localhost:3000 ./cadocs-$V-$T/cadocs`. It makes `./data` and prints the setup link. `Ctrl+C` stops it.

## When it fails

- An error ending in `version 'GLIBC_2.3x' not found`: the system's glibc is older than the release needs. Use [Docker](./docker), or [build from source](./source) on that system.
- `Error: CADOCS_PUBLIC_URL is required`: `/etc/cadocs.env` is missing or not readable, or the variable is misspelled.
- `Address already in use`: another program holds port 3000. Set `CADOCS_BIND=127.0.0.1:3001` in `/etc/cadocs.env`, and point the proxy there.
