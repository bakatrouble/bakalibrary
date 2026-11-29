# Deploy

How to run the bakalibrary image with Docker Compose on a Docker host. The image
is built from the root `Dockerfile` (Alpine runtime; the binary runs as root
with no init process). This page covers the image, the mounts, the config, the Compose file
and the first start.

## Build and push

Pass the git revision so the web footer and telemetry show it. `.git` is not
in the build context.

```sh
docker build \
  --build-arg GIT_SHA="$(git rev-parse HEAD)" \
  -t registry.example.com/owner/bakalibrary:<tag> .
```

Log in to the registry with a token, then push:

```sh
printf '%s' "$REGISTRY_TOKEN" | docker login registry.example.com -u <user> --password-stdin
docker push registry.example.com/owner/bakalibrary:<tag>
docker logout registry.example.com
```

Rebuilds reuse the BuildKit cache mounts (cargo registry, git, target and the
bun install cache), so only changed crates recompile.

## Mounts

Three paths are needed. Container paths are fixed by the defaults in
`src/config/mod.rs`; host paths are up to the compose file. In the examples
below, `<SOURCE_ROOT>`, `<STATE_DIR>` and `<PROJECT_DIR>` stand for your own
host paths.

| Host path | Container path | Mode | Purpose |
| --- | --- | --- | --- |
| `<SOURCE_ROOT>` | `/data/media` (container default) | `ro` while cleanup is off, `rw` when cleanup is on | Source roots. One bind mount for the whole tree. |
| `<SOURCE_ROOT>/.library` | `/data/media/.library` | `rw` | Output root, bind-mounted read-write on top of the read-only tree. |
| `<STATE_DIR>` (any host folder or named volume) | `/var/lib/bakalibrary` | `rw` | SQLite database, HTTP cache, anime-lists copy. |

Rules that follow from the plan (PLAN section 8):

- Keep the source tree as one mount. Cleanup moves folders into
  `.bakalibrary-trash` with a plain `rename`; a rename across two bind mounts
  of the same filesystem fails with `EXDEV`.
- The container runs as root, so the state folder needs no ownership change.
  A host folder the root user cannot write to (for example on a
  root-squashing NFS export) still fails with `unable to open database file`.
- Mount the source tree read-only until cleanup is turned on. The output
  folder is the only path the service writes while cleanup is off.

## Configuration

The service reads, lowest first: built-in defaults, then a TOML file, then
`BAKALIBRARY_*` environment variables. The image looks for the file at
`/app/config.toml` (the working directory) or at the path given with
`--config`.

Minimal `config.toml`, kept on the host and mounted read-only at
`/app/config.toml`:

```toml
output = "/data/media/.library"  # container path; see the mounts table
state_dir = "/var/lib/bakalibrary"
listen = "0.0.0.0:8790"

[[source]]
path = "/data/media/anime"  # container path
kind = "anime"

[[source]]
path = "/data/media/movies"  # container path
kind = "auto"
default = "movie"

[web]
user_header = "x-auth-request-user"
```

Check the `kind` and `default` values against `src/config/source.rs` before
use; the example shows the shape, not a verified set of sources.

Secrets never go in the TOML file. Pass them as environment variables through
a `.env` file next to `compose.yaml` (keep it out of git):

- `BAKALIBRARY__TMDB_TOKEN` — TMDB read token (double underscore).
- `BAKALIBRARY__JELLYFIN_API_KEY` — only if the Jellyfin calls are enabled.
- `BAKALIBRARY__TRAKT_CLIENT_ID` — Trakt client ID (the `trakt-api-key`
  header). Optional: without it, titles TMDB's search misses are not retried
  on Trakt.

Proxy settings for outbound HTTP are read from `[http]` in the TOML file, or
from `BAKALIBRARY_HTTP_PROXY`, `BAKALIBRARY_HTTP_NO_PROXY` and the per-provider
`BAKALIBRARY_HTTP_ANILIST_PROXY`, `BAKALIBRARY_HTTP_TMDB_PROXY` and
`BAKALIBRARY_HTTP_JELLYFIN_PROXY` names. Use `none` for a provider that must
connect directly.

Video-less folder cleanup is off by default. To allow moves, set
`BAKALIBRARY_CLEANUP_ENABLED=true` and make the source tree `rw`. The startup
probe checks that `cleanup.trash_dir` (default
`/data/media/.bakalibrary-trash` (container path)) is on the same mount as every source
root; the service logs a failure if it is not.

## Compose file

Layout on the host:

```text
<PROJECT_DIR>/
├── compose.yaml
├── .env               # BAKALIBRARY__TMDB_TOKEN=..., gitignored
├── config.toml        # the minimal config above
└── state/             # SQLite, HTTP cache
```

`compose.yaml`:

```yaml
services:
  bakalibrary:
    image: registry.example.com/owner/bakalibrary:<tag>
    restart: unless-stopped
    ports:
      - "127.0.0.1:8790:8790"
    environment:
      BAKALIBRARY__TMDB_TOKEN: ${BAKALIBRARY__TMDB_TOKEN}
    volumes:
      - <SOURCE_ROOT>:/data/media:ro
      - <SOURCE_ROOT>/.library:/data/media/.library
      - <STATE_DIR>:/var/lib/bakalibrary
      - ./config.toml:/app/config.toml:ro
```

Notes on the file:

- The port binds to `127.0.0.1` so only the reverse proxy on the same host
  reaches the web UI. Forward auth at the proxy (PLAN section 5.10) is the only
  access control; do not publish 8790 on a public interface.
- The source tree is `:ro`, the default while cleanup is off. Remove `:ro` on
  that one line only when cleanup is on.
- Compose resolves `${BAKALIBRARY__TMDB_TOKEN}` from `.env`. Do not put the
  token in `compose.yaml` itself.
- Add `BAKALIBRARY__JELLYFIN_API_KEY` to `environment` the same way when the
  Jellyfin calls are enabled.
- Add `BAKALIBRARY__TRAKT_CLIENT_ID` to `environment` the same way to enable
  the Trakt fallback search.

Start and inspect:

```sh
cd <PROJECT_DIR>
docker compose pull
docker compose up -d
docker compose logs -f bakalibrary
docker compose ps        # health: starting, then healthy
```

## First start

1. `docker compose up -d` and read the logs. Expect, in order: the migration
   `m20261128_000001_init` applied, `serving the API and the web UI` with the
   listen address, and `full rescan finished reason="startup"`.
3. Check the health endpoint from the host:

   ```sh
   curl -s http://127.0.0.1:8790/api/stats | grep -o '"store_healthy":true'
   ```

   The image's own HEALTHCHECK runs the same test every 30 seconds. A `starting`
   status for the first few seconds is normal.
4. Open `http://127.0.0.1:8790/` and confirm the Dashboard shows the source
   roots scanned. The Problems page lists anything the first pass could not
   settle.

## Upgrade and rollback

- Upgrade: push a new tag, change the `image:` line in `compose.yaml`, then
  `docker compose pull && docker compose up -d`. The state folder persists; the
  migrations run on start.
- Rollback: point the image at the previous tag. A migration that already ran
  is not reverted. Take a copy of the state folder before an upgrade that adds
  a migration:

  ```sh
  docker compose stop bakalibrary
  cp -a <PROJECT_DIR>/state <PROJECT_DIR>/state.bak-$(date +%F)
  docker compose start bakalibrary
  ```

- Trash: with cleanup on, items in `.bakalibrary-trash` are purged after
  `cleanup.purge_after_days` (default 30). Restore them from the Trash tab
  before then.

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| `store database error: unable to open database file`, container exits | host state folder not writable by root in the container | check the folder's permissions and any root-squash on the mount |
| `vue-tsc` or `ERR_DLOPEN_FAILED` during the image build | web build moved to an Alpine base | keep the web stage on `oven/bun:1-debian` (see the Dockerfile header) |
| Cleanup refuses every move with a rename error | source tree is two mounts, or the trash dir is on another filesystem | mount the tree once, keep `.bakalibrary-trash` inside it |
| HTTPS calls to AniList or TMDB fail | CA store missing | the image installs `ca-certificates`; a proxy with its own CA needs that CA added to the image |
| Health check `starting` for longer than a minute | first full scan of a large tree | expected on a big library; the check passes once the store answers |

## References

- `PLAN.md` section 5.10 (HTTP proxy), section 5.11 (video-less folder
  cleanup), section 8 (deployment).
- `Dockerfile` and `.dockerignore` at the repository root.
- `src/config/mod.rs` and `src/config/env.rs` for every key and environment
  name.
- `compose.yaml` on the host; the example above is the only compose file this
  repo documents.
