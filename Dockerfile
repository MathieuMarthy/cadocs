# syntax=docker/dockerfile:1
# The cadocs image: one binary on a small glibc base, with one volume on the data folder
# (docs/OPERATIONS.md). It starts as root and the binary gives root up at once (ADR 0025). `--build-arg FEATURES=s3` adds the S3 file store (ADR 0020).
# `--target binary --output <dir>` gives the binary alone, which is how releases get theirs.
# Images are pinned by digest, and Dependabot moves them.

# The front end, which the binary embeds. Its build checks the editor schema against fixtures of
# cadocs-content.
FROM node:26-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS web
WORKDIR /src
COPY web/package.json web/package-lock.json web/
RUN npm --prefix web ci
COPY web web
COPY crates/cadocs-content/tests crates/cadocs-content/tests
RUN npm --prefix web run build

# Bookworm's glibc 2.36, the oldest a release binary asks for. The toolchain is the one CI pins.
FROM rust:1.100.1-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a AS build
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

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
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
