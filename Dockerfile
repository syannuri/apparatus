# API server + ingest worker in one image (used by render.yaml).
#   docker build -t apparatus .
#   docker run -e DATABASE_URL=... -e APPARATUS_ADMIN_TOKEN=... -p 8787:8787 apparatus
#   docker run -e DATABASE_URL=... apparatus apparatus-ingest --dry-run

FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
# The workspace release profile is tuned for small wasm; servers want speed and faster builds.
ENV CARGO_PROFILE_RELEASE_OPT_LEVEL=3 \
    CARGO_PROFILE_RELEASE_LTO=thin \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
RUN cargo build --release --locked -p apparatus-server -p apparatus-ingest

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 apparatus
WORKDIR /app
COPY --from=build /src/target/release/apparatus-server /src/target/release/apparatus-ingest /usr/local/bin/
# apparatus-ingest reads crates/ingest/sources.toml relative to the working directory.
COPY crates/ingest/sources.toml /app/crates/ingest/sources.toml
USER apparatus
ENV PORT=8787 RUST_LOG=info
EXPOSE 8787
CMD ["apparatus-server"]
