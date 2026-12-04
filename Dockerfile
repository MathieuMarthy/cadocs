# syntax=docker/dockerfile:1
# The cadocs image: one binary on a small glibc base, with one volume on the data folder
# (docs/OPERATIONS.md). It starts as root and the binary gives root up at once (ADR 0025). `--build-arg FEATURES=s3` adds the S3 file store (ADR 0020).
# `--target binary --output <dir>` gives the binary alone, which is how releases get theirs.
# Images are pinned by digest, and Dependabot moves them.

# The front end, which the binary embeds. Its build checks the editor schema against fixtures of
# cadocs-content.
FROM node:26-slim@sha256:5adad64f9a1fca2d51972caa65983634c8a774eb300d72b20f7f2a0f60368072 AS web
WORKDIR /src
COPY web/package.json web/package-lock.json web/
RUN npm --prefix web ci
COPY web web
COPY crates/cadocs-content/tests crates/cadocs-content/tests
RUN npm --prefix web run build

# Bookworm's glibc 2.36, the oldest a release binary asks for. The toolchain is the one CI pins.
FROM rust:1.100.1-slim-bookworm@sha256:e7e97f5b70b6b2ddad4aa07a235d2cf56863618ea254483aebf9e93fbac6f3bc AS build
ARG FEATURES=""
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY --from=web /src/web/dist web/dist
RUN cargo build --release --locked -p cadocs-server --features "$FEATURES" \
    && cp target/release/cadocs /cadocs \
    && mkdir /data

FROM scratch AS binary
COPY --from=build /cadocs /cadocs

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:29ee70762214fe8190cea04ef1c0a84a8365879e047ce8f911ae5a5ab2355fa2
COPY --from=build /cadocs /usr/local/bin/cadocs
# Owned by the image's user, so a new named volume is too.
COPY --from=build --chown=nonroot:nonroot /data /data
# Root only until the binary has read its settings: it then runs as the owner of /data, or as
# `nonroot` once it has taken a /data that root owns, such as a bind mount Docker made.
USER 0:0
ENV CADOCS_DATA_DIR=/data \
    CADOCS_BIND=0.0.0.0:3000 \
    CADOCS_RUN_AS=65532:65532
VOLUME /data
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/cadocs"]
CMD ["serve"]
