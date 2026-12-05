# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
# sqlx macros check queries against the committed .sqlx/ data (ADR 0013); no database at build time.
ENV SQLX_OFFLINE=true
RUN apt-get update && apt-get install -y --no-install-recommends cmake clang pkg-config && rm -rf /var/lib/apt/lists/*
COPY --from=planner /app/recipe.json recipe.json
# Dependencies are cached in this layer until Cargo.toml/Cargo.lock change.
# The `server` profile keeps line tables for error reports (ADR 0033).
RUN cargo chef cook --profile server --recipe-path recipe.json -p server_bundle
# `.sqlx/` and `migrations/` come with the source copy, before the build.
COPY . .
# One binary for the server and the worker (crates/server_bundle): with line tables each was about
# 240 MB, and they hold mostly the same code. `server` and `worker` are links to it that pick its
# mode, at the paths the Compose files and older images use (a rollback keeps working).
RUN cargo build --profile server -p server_bundle \
 && mkdir /out && cp target/server/tracklet-server /out/ \
 && ln -s tracklet-server /out/server && ln -s tracklet-server /out/worker

FROM gcr.io/distroless/cc-debian12
# `worker` runs the background workflows beside Temporal (deploy/compose.temporal.yml). Any number
# of containers of this image can run either mode: `server`, `worker`, or `tracklet-server <mode>`.
COPY --from=builder /out/ /usr/local/bin/
ENV BIND_ADDR=0.0.0.0:8080
# Named in Sentry events (docs/sentry.md): the commit's time and hash, given by deploy/ctl.sh. Last,
# so that a new commit rebuilds nothing above.
ARG TRACKLET_BUILD=
ARG TRACKLET_COMMIT=
ENV TRACKLET_BUILD=$TRACKLET_BUILD TRACKLET_COMMIT=$TRACKLET_COMMIT
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/server"]
