# Build from source

This page is for those who build cadocs themselves: to run a commit that is not released, or on a system the release does not fit. At its end, you have the `cadocs` binary, or an image, built from the repository.

<!--@include: ../../docs/OPERATIONS.md#from-source-->

## With Rust and Node.js

You need Git, Rust, Node.js with npm, and a C compiler (`build-essential` on Debian and Ubuntu).

1. Get the code:

   ```sh
   git clone https://github.com/MathieuMarthy/cadocs.git
   cd cadocs
   ```

   `git checkout v0.3.2` gives a release instead of the latest commit.

2. Build the front end, then the binary:

   ```sh
   npm --prefix web ci && npm --prefix web run build
   cargo build --release
   ```

   The first build takes several minutes. It ends with `Finished release profile`.

3. Run it, then go on with [Set up the first account](./first-run):

   ```sh
   CADOCS_PUBLIC_URL=http://localhost:3000 target/release/cadocs
   ```

   To run it as a service, install `target/release/cadocs` as in [Run the release binary](./binary), from step 3.

## With Docker only

The repository's `Dockerfile` builds the front end and the binary inside Docker, so you need nothing else:

```sh
docker build -t cadocs .
```

Then use [Run with Docker Compose](./docker) with `image: cadocs` in `compose.yaml`. `docker build --target binary --output out .` writes the binary alone to `out/cadocs`.
