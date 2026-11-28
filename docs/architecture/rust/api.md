# api

Files: `crates/api/src/lib.rs`, `app.rs`, `state.rs`, `error.rs`, `views.rs`,
`images.rs`, `wire/*`, `routes/*`; the binary side is `src/openapi.rs`,
`src/web.rs`, `src/serve/*` and `build.rs`.

The crate is HTTP transport only: it validates a request, calls one engine
action or reads the store, and maps the result to a `wire` type. It holds no
pipeline stage, no SQL and no provider client. The forward-auth user header is
passed to the engine so the activity log records who acted; it never
authorizes anything (PLAN section 9, decision 9).

## Router and state

`app::router(ApiState)` nests `routes::router(state)` under `/api`; its own
fallback answers an unknown `/api` path with a JSON problem, so the SPA never
returns HTML for an API call. `ApiState` carries the engine (`Arc<Engine>`),
the store, the absolute output root, the already-redacted config value, the
actor header name, the image cache folder and the `ImageFetch` seam.

`state::parse_actor_header` validates the configured header at startup.
`ApiState::actor` reads it, trims it and caps it at 128 characters.

## Routes

| Route | Work |
| --- | --- |
| `GET /api/releases` | store reads; filters by state, root, kind and path text |
| `GET /api/sources` | `SourceRootRepo::list`; the ids releases' `root_id` values name |
| `GET /api/releases/{id}` | release, files, match, manifest rows and the effective override |
| `POST /api/releases/{id}/match` | `Engine::pin_release` from a candidate index or a `ref` |
| `GET/PUT /api/releases/{id}/overrides` | read the effective rule; `Engine::write_override` |
| `POST /api/releases/{id}/rescan` | `Engine::rescan_by_id` |
| `GET /api/review` | `MatchRepo::review_queue` plus each release's effective override |
| `GET /api/search/{provider}` | `Catalog::search_*` through `Engine::catalog` |
| `GET /api/plan` | `Engine::preview` |
| `POST /api/apply` | `Engine::apply_now` |
| `GET /api/library` | manifest rows plus release names |
| `GET /api/problems` | orphan sidecars, duplicate report, plan conflicts, skipped releases, failed events |
| `GET /api/stats` | state counts, queue depth, provider budgets and recent events |
| `GET /api/activity` | stored event history with release and kind filters |
| `GET /api/events` | Server-Sent Events from the engine broadcast |
| `GET /api/config` | the redacted config value the binary built |
| `GET /api/images` | allowlisted provider image proxy with a disk cache |

Every handler carries `@route`, `@tag`, `@scope http` and `@return` (error
statuses reference `$ProblemBody` with `application/problem+json`).
`oas-forge` reads those blocks in `build.rs` and
writes `src/docs/openapi.yaml`; `src/openapi.rs` embeds and serves it at
`GET /api/openapi.yaml`.

## Engine actions and the actor

The rules live in `crates/engine/src/actions.rs`:

- `pin_release(id, ref, fields, actor, now)` writes the override keyed by the
  release path, the `method = override` match rows for every release at that
  path, and a `release.matched` event carrying the actor.
- `write_override(id, payload, actor, now)` writes the rule. A rule with a
  reference also writes the match rows and marks the releases matched;
  `ignore` marks them ignored; anything else returns them to `pending`. The
  event is `override.written`.
- `rescan_by_id` publishes `release.rescan` and runs the normal pipeline.
- `preview()` links the library and diffs it against the manifest without
  writing; it still downloads artwork because the hash decides retargeting.
- `apply_now(actor, now)` runs the same linking and plan, applies it, and
  publishes `sync.applied` with the actor.

An action without the header records no `actor` key, so the Activity page can
tell a person action from the pipeline's own events.

## SSE

`routes::events::event_stream` maps a `broadcast::Receiver<Event>` to SSE
frames with `unfold`. Each frame's `event` is the dotted kind, its `id` is the
store row id and its data is the `EventView` JSON. A lagged subscriber gets a
`lag` frame with the missed count and reloads `/api/activity`; the stream
stays open. `frame_data` is the public pure part the tests assert on.

## Image proxy

The browser never calls AniList or TMDB. `images::allowed` accepts only
`https`, no credentials, no explicit port and a host in `images::IMAGE_HOSTS`
(`s4.anilist.co`, `image.tmdb.org`). The handler hashes the URL with BLAKE3,
answers from `<state>/cache/images/<hash>` when present, otherwise downloads
through `ImageFetch` and writes the cache. The binary backs the seam with the
shared `Provider::Images` client, so the proxy settings from `[http]` apply.
A failed cache write only costs a refetch.

## Serving

`src/serve/mod.rs` opens the store, registers every configured source root
(`SourceRootRepo::ensure`), builds the provider clients and the catalog, the
artwork client, the engine, and the watcher daemon. The engine worker ticks
once a second and calls `run_due`; the watcher marks releases dirty. The served
router merges `bakalibrary_api::router`, `openapi::router` and `web::spa_router`
last, so API paths keep priority. Release builds embed `web/dist` with
`rust-embed` and serve it through `axum-vite-spa-bundle`; debug builds proxy
`WEB_DEV_URL` (default the Vite dev server). `config.public_view()` redacts
proxy URLs, and secrets are not part of `Config` at all.

The committed `web/dist/index.html` is a placeholder until the web build
replaces the folder.

## Wire schema

`wire/*` holds every request and response type, with `@openapi` on each. The
routes map store records and matcher candidates into these shapes in
`views.rs`; no store `Model` and no SeaORM type crosses the boundary. Every
timestamp field uses `time::serde::rfc3339` (and its `option` module), so the
wire value is RFC 3339 and matches the document's `format: date-time`. The
web client is generated from `src/docs/openapi.yaml` with `bun run gen:api`
when the web app lands.

## Tests

`crates/api/tests/unit/` builds a temp source tree, a real SQLite store and an
engine with a fixed catalog and artwork, then drives the real router with
`tower::ServiceExt::oneshot`. `routes.rs` covers list filters, sources,
detail, review,
pin with the actor header, the disagreeing-kind refusal, ignore overrides,
rescan, manual search, plan/apply, orphan problems, stats/config and the JSON
404. `events.rs` covers the history filters, the SSE frame contract and the
`text/event-stream` response. `images.rs` covers the allowlist, the disk cache
(hit without a second fetch), the upstream 502 and malformed URLs.
