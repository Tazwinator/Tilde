# Tilde as a web app: tilde-server (crates/tilde-server) serving the built
# screens and the same commands the desktop app has, with Piper speech.
#
#   ./scripts/fetch-content-db.sh
#   docker build -t tilde .
#   docker run -d -p 8080:8080 -v tilde-data:/data -e TILDE_PASSWORD=... tilde
#
# Progress, backups and the speech cache live in /data. To run it on a server
# that keeps itself up to date there is deploy/ instead: see docs/SERVER.md.

# --- The screens --------------------------------------------------------------
FROM node:22-trixie-slim AS ui
WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY svelte.config.js vite.config.js tsconfig.json ./
COPY src ./src
COPY static ./static
RUN npm run build

# --- The server ---------------------------------------------------------------
FROM rust:1-slim-trixie AS server
WORKDIR /src
# The whole workspace, so Cargo.lock resolves; only tilde-server and what it
# uses get built (no Tauri, no WebKit).
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY src-tauri/Cargo.toml src-tauri/build.rs ./src-tauri/
COPY src-tauri/src ./src-tauri/src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p tilde-server \
 && cp target/release/tilde-server /usr/local/bin/tilde-server

# --- Speech -------------------------------------------------------------------
# Piper and its Castilian voice, and what understands the player's speech,
# pinned and checksummed by setup-tts.sh and the setup-hearing.sh it runs.
# Build with --build-arg PIPER=0 to leave them out (espeak-ng is still there).
FROM debian:trixie-slim AS tts
ARG PIPER=1
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/*
COPY scripts/setup-tts.sh scripts/setup-hearing.sh /
RUN mkdir -p /opt/tilde/tts \
 && if [ "$PIPER" = "1" ]; then TILDE_TTS_DIR=/opt/tilde/tts bash /setup-tts.sh; fi

# --- What runs ----------------------------------------------------------------
FROM debian:trixie-slim
# espeak-ng: the fallback voice if Piper is missing or fails. tzdata: so TZ
# sets the day boundaries in stats and the times on backups.
RUN apt-get update && apt-get install -y --no-install-recommends espeak-ng tzdata \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 1000 --home-dir /data --shell /usr/sbin/nologin tilde \
 && mkdir -p /data && chown tilde:tilde /data
COPY --from=server /usr/local/bin/tilde-server /usr/local/bin/tilde-server
COPY --from=ui /src/build /opt/tilde/web
COPY --from=tts /opt/tilde/tts /opt/tilde/tts
COPY src-tauri/resources/content.db src-tauri/resources/CONTENT_LICENSE.md /opt/tilde/

ENV TILDE_ADDR=0.0.0.0:8080 \
    TILDE_DATA_DIR=/data \
    TILDE_CONTENT_DB=/opt/tilde/content.db \
    TILDE_WEB_DIR=/opt/tilde/web \
    TILDE_TTS_DIR=/opt/tilde/tts \
    HOME=/data
USER tilde
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s --start-interval=1s \
    CMD ["tilde-server", "healthcheck"]
LABEL org.opencontainers.image.title=Tilde \
      org.opencontainers.image.source=https://github.com/Tazwinator/Tilde
CMD ["tilde-server"]
