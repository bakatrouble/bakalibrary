# bakalibrary

bakalibrary watches torrent download folders and builds a Jellyfin library
beside them. It matches each release folder to an AniList or TMDB entry and
writes a tree of symlinks to the real media files, plus NFO files and artwork.
Sidecars (external subtitles, external audio tracks) are linked together with
their video.

Nothing in the source folders is moved, renamed or written. The only folder the
service writes to is the output tree, and video-less folder cleanup is off
unless you turn it on.

Status: early development. The pipeline, the web UI and the API are
implemented, but interfaces may still change.

## What it does

- Watches source roots with inotify and rescans on a timer. Files may appear or
  disappear at any time.
- Groups each release folder, classifies its files and parses titles, season
  and episode numbers from the folder and file names.
- Matches anime against AniList, using the anime-lists crosswalk to resolve
  seasons, and movies and shows against TMDB.
- Builds the Jellyfin layout for three libraries: anime series, anime films and
  movies or shows. Each item gets provider ids in its folder name, such as
  `[tmdbid-40008]` or `[anilistid-16498]`.
- Writes NFO documents, artwork, and the fonts that external subtitles use, into
  the Jellyfin fallback font folder.
- Serves a web UI and a JSON API for reviewing matches, pinning releases,
  applying the plan and reading the activity log.
- Makes every outbound HTTP request through one client factory, so a proxy set
  in the config applies to AniList, TMDB and Jellyfin.

## Requirements

- Rust 2024 edition (stable toolchain)
- Bun, for the web UI (`web/`)
- Docker, for deployment (the main method)
- Python 3 and `mise`, optional, for the repository checks

## Build

```sh
cd web && bun install && bun run build && cd ..
cargo build --release
```

The web build output in `web/dist` is embedded into the binary at compile time,
so build the web UI before the Rust binary.

## Configuration

The service reads, lowest precedence first: built-in defaults, a TOML file, and
`BAKALIBRARY_*` environment variables. The file is `./config.toml`, or the path
given with `--config`.

A minimal `config.toml`:

```toml
output = "/data/media/.library"   # the generated Jellyfin tree
state_dir = "/var/lib/bakalibrary"
listen = "127.0.0.1:8790"

[[source]]
path = "/data/media/anime"
kind = "anime"

[[source]]
path = "/data/media/movies"
kind = "auto"
default = "movie"

[http]
proxy = "http://proxy.example.com:3128"   # optional
no_proxy = ["localhost", ".internal.example"]
```

`src/config/mod.rs` and `src/config/env.rs` list every key and environment
name. Check the `kind` and `default` values against `src/config/source.rs`.

Secrets come only from the environment, never from the TOML file:

- `BAKALIBRARY__TMDB_TOKEN` is the TMDB read token. Required for TMDB matching.
- `BAKALIBRARY__JELLYFIN_API_KEY` is optional, for library refreshes.
- `BAKALIBRARY__TRAKT_CLIENT_ID` is optional, for a Trakt fallback search.

Video-less folder cleanup is opt-in (`cleanup.enabled`). Trashed folders go to
`cleanup.trash_dir`, which must be on the same mount as every source root so
that a plain `rename` works.

## Deploy with Docker

Docker is the main way to run bakalibrary. The image holds the web UI and the
binary. It listens on port 8790 and keeps its database in
`/var/lib/bakalibrary`.

Build the image and push it to your registry:

```sh
docker build --build-arg GIT_SHA="$(git rev-parse --short=12 HEAD)" \
  -t registry.example.com/owner/bakalibrary:<tag> .
docker push registry.example.com/owner/bakalibrary:<tag>
```

A minimal `compose.yaml`. Keep the secrets in a `.env` file next to it:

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

Then start it and check the health endpoint:

```sh
docker compose up -d
curl -s http://127.0.0.1:8790/api/stats | grep -o '"store_healthy":true'
```

- The source tree is mounted read-only until video-less folder cleanup is
  turned on. Make it writable only then, and keep the trash folder inside the
  same mount.
- The port binds to localhost. The service has no login of its own, so put it
  behind a reverse proxy that handles authentication. Do not publish port 8790
  on a public interface.

`docs/deploy.md` has the full guide: mounts, the first start, upgrades,
rollback and troubleshooting.

## Run from source

For development, or a host without Docker:

```sh
export BAKALIBRARY__TMDB_TOKEN=...
bakalibrary --config config.toml serve
```

`serve` is the default subcommand. It runs the watcher, the engine and the web
UI on `listen`, and prints the listen address once the API is up.

Other subcommands work offline on a source root:

- `inspect <path>` prints the releases, file roles, parsed keys and sidecar
  links that the scanner and parser find.
- `explain <name>` shows how one release folder name scores against the
  candidates.
- `review`, `pin`, `overrides export` and `overrides import` manage match
  overrides from the command line.
- `plan` and `apply` build and write the output tree outside the web UI.

Run `bakalibrary --help` for the full list.

## Development

```sh
cargo nextest run --workspace          # Rust tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cd web && bun run check && bun run test   # web lint, types and tests
```

`mise run gate` runs formatting, clippy, the layout check and the tests in
order. `.pre-commit-config.yaml` runs the same checks on commit, with
[prek](https://github.com/j178/prek) (`prek install` once per clone).

Tests that call the live AniList, TMDB or anime-lists endpoints are marked
`#[ignore]`. Run them by hand with `cargo nextest run -p bakalibrary-providers --run-ignored only`,
with `BAKALIBRARY__TMDB_TOKEN` set for the TMDB ones. The fixtures under `crates/*/tests/fixtures`
hold recorded responses, and `crates/scan/tests/fixtures/sample-tree.txt` is a
path list from a sample library that tests rebuild as empty files.

Design notes and the implementation plan are in `docs/`:

- `docs/architecture/` describes each crate and the web UI.
- `docs/spikes/` records the experiments behind the main decisions.

## License

MIT. See [LICENSE](LICENSE).
