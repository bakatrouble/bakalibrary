# syntax=docker/dockerfile:1
#
# bakalibrary single-image deploy: Rust API/engine/watcher with web/dist
# embedded in the binary (rust-embed, read at compile time). Runs as root
# with no init process; the container's main process is the binary.
# Base images pinned by digest (human-readable tag kept in comments).
#   rust:1-alpine      (rustc 1.100.0, Alpine 3.24.4) -> sha256:2cccd8b212b37dad15a555589c1b6787da4ab913fe24d8a9b2d99d3498869409
#   oven/bun:1-debian  (bun 1.4.5, Debian 13 trixie)   -> sha256:3dddea58e1f8f2240eca906b023fedb944f9a8352515a35309fd0c879fe00aaa (glibc; web-build ONLY, see below)
#   alpine:3.22.8                                      -> sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f

# ---- web build ----
# bun, pinned by web/package.json `devEngines` and web/bun.lock. NOTE: glibc
# Debian here, NOT oven/bun's alpine variant. The `typescript` package is the
# typescript-native-bridge fork whose platform addon
# (@typescript-native-bridge/linux-x64/native/bridge.node) is linked against
# glibc (DT_NEEDED libc.so.6); it cannot be dlopen'ed on musl, so `vue-tsc`
# (run by `bun run build`) fails on Alpine with ERR_DLOPEN_FAILED. The final
# runtime stage below is still Alpine; only this stage needs glibc.
FROM oven/bun:1-debian@sha256:3dddea58e1f8f2240eca906b023fedb944f9a8352515a35309fd0c879fe00aaa AS web-build
WORKDIR /build/web
COPY web/package.json web/bun.lock ./
RUN --mount=type=cache,target=/root/.bun/install/cache \
    bun install --frozen-lockfile
COPY web/ ./
RUN bun run build

# ---- rust build ----
# The workspace has member crates under crates/ and a root build.rs that
# regenerates src/docs/openapi.yaml from the `@openapi`/`@route` annotations
# in src/ and crates/api, so the build context is the real layout. Dependency
# reuse comes from BuildKit cache mounts rather than a stub layer: the
# registry and /build/target persist across builds. web/dist comes from the
# web-build stage; rust-embed reads it at compile time (src/web.rs), so
# nothing from web/dist is copied into the final image - the binary is the
# only artifact. No OpenSSL anywhere: reqwest uses rustls (the `rustls`
# feature pulls rustls-native-certs, which reads the system CA store at
# runtime - ca-certificates is installed in the final stage for that).
FROM rust:1-alpine@sha256:2cccd8b212b37dad15a555589c1b6787da4ab913fe24d8a9b2d99d3498869409 AS rust-build
# mold links the release binary instead of GNU ld (faster incremental
# relinks across cached layers). gcc/musl-dev are already in rust:alpine
# (sea-orm's bundled sqlite and blake3's optimized backend need a C
# compiler); only mold is added here.
RUN apk add --no-cache mold
ENV RUSTFLAGS="-C link-arg=-fuse-ld=mold"
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY crates/ ./crates/
COPY src/ ./src/
COPY --from=web-build /build/web/dist ./web/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,target=/build/target,sharing=locked \
    cargo build --release --locked \
    && cp target/release/bakalibrary /tmp/bakalibrary

# ---- final ----
FROM alpine:3.22.8@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f
# OCI annotations: link the image to its source repository and license.
LABEL org.opencontainers.image.source="https://github.com/bakatrouble/bakalibrary.git" \
      org.opencontainers.image.title="bakalibrary" \
      org.opencontainers.image.description="Builds a Jellyfin library of symlinks from torrent folders, matched to AniList and TMDB" \
      org.opencontainers.image.licenses="MIT"
# ca-certificates: rustls-native-certs reads the system store for the AniList
# and TMDB HTTPS calls (PLAN section 9: proxy-aware HTTP clients, no OpenSSL).
RUN apk add --no-cache ca-certificates
COPY --from=rust-build /tmp/bakalibrary /usr/local/bin/bakalibrary
RUN mkdir -p /var/lib/bakalibrary
WORKDIR /app
# Defaults from src/config/mod.rs; override with config.toml at /app or
# BAKALIBRARY_* / BAKALIBRARY__TMDB_TOKEN / BAKALIBRARY__JELLYFIN_API_KEY /
# BAKALIBRARY__TRAKT_CLIENT_ID env.
ENV BAKALIBRARY_LISTEN=0.0.0.0:8790
EXPOSE 8790
VOLUME ["/var/lib/bakalibrary"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD wget -qO- http://127.0.0.1:8790/api/stats | grep -q '"store_healthy":true'
CMD ["bakalibrary"]
