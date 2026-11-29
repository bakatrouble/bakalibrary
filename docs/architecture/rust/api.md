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
| `GET/PUT/DELETE /api/releases/{id}/overrides` | read the effective rule; `Engine::write_override`; `Engine::clear_override` |
| `POST /api/releases/{id}/rescan` | `Engine::rescan_by_id` |
| `POST /api/releases/rematch` | `Engine::rematch_releases`: clears each named release's match and runs it again |
| `GET /api/review` | `MatchRepo::review_queue` plus each release's effective override |
| `GET /api/search/{provider}` | `Catalog::search_*` through `Engine::catalog` |
| `GET /api/plan` | `Engine::preview` |
| `POST /api/apply` | `Engine::apply_now` |
| `GET /api/library` | manifest rows plus release names |
| `GET /api/problems` | orphan sidecars, duplicate report, plan conflicts, skipped releases, failed events |
| `GET /api/cleanup` | `Engine::cleanup`: a fresh scan of every root, with reasons and fingerprints |
| `POST /api/cleanup/trash` | `Engine::trash`: fingerprint-checked renames into the trash |
| `GET /api/trash` | `TrashRepo::list(Trashed)` |
| `POST /api/trash/{id}/restore` | `Engine::restore_trash` |
| `DELETE /api/trash/{id}` | `Engine::purge_trash_item`, the per-item delete-now |
| `GET /api/stats` | state counts, queue depth, provider budgets and recent events |
| `GET /api/activity` | stored event history with release and kind filters |
| `GET /api/events` | Server-Sent Events from the engine broadcast |
| `GET /api/config` | the redacted config value the binary built |
| `GET/PUT /api/overrides` | every stored rule as an exportable `{key, payload}` list; a merged bulk write through `Engine::import_overrides` |
| `GET /api/images` | allowlisted provider image proxy with a disk cache |

Every handler carries `@route`, `@tag`, `@scope http` and `@return` (error
statuses reference `$ProblemBody` with `application/problem+json`).
`oas-forge` reads those blocks in `build.rs` and
writes `src/docs/openapi.yaml`; `src/openapi.rs` embeds and serves it at
`GET /api/openapi.yaml`.

## Engine actions and the actor

The rules live in `crates/engine/src/actions/`: `mod.rs` holds `PinFields`,
`PinResult`, the actor-payload helper and `rescan_by_id`, `preview` and
`apply_now`; `overrides.rs` holds the pin and override writes, since both
resolve to a stored rule plus match rows the same way.

- `pin_release(id, ref, fields, actor, now)` writes the override keyed by the
  release path, the `method = override` match rows for every release at that
  path, and a `release.matched` event carrying the actor.
- `write_override(id, payload, actor, now)` writes the rule. A rule with a
  reference also writes the match rows and marks the releases matched;
  `ignore` marks them ignored; anything else returns them to `pending`,
  except a write whose only change from the rule in effect is `prefer` or
  `keep`: those steer the duplicate ranking and the cleanup list, not the
  match, so the release state stays and the linking stage sees the change
  without a rescan. The event is `override.written`.
- `clear_override(id, actor, now)` removes the rule outright and returns
  whether one was there. Every stored rule must set at least one field, so a
  caller that would otherwise leave a rule with nothing (the Problems page
  lifting a `prefer` that was the rule's only field) deletes it instead of
  writing it back empty. Removing a preference-only rule leaves the targets'
  states alone, the same as a preference-only write; removing anything else
  returns them to `pending`. The event is `override.written` with
  `"removed"` instead of a payload.
- `rescan_by_id` publishes `release.rescan` and runs the normal pipeline.
- `rematch_releases(ids, actor, now)` checks every id first (an unknown one
  refuses the whole batch), then clears each stored match, sets the release to
  `pending` and runs the batch. A matched release otherwise keeps its match on
  every pass, so this is the only way to replace a wrong one. Each release
  publishes `release.rematch` with the actor. A pinned override still wins.
- `preview()` links the library and diffs it against the manifest without
  writing. The result is cached until the next write (see engine.md); the
  artwork bytes come from the copies in `state_dir/artwork`, so a rebuild does
  not download an image it has seen.
- `apply_now(actor, now)` runs the same linking and plan, applies it, and
  publishes `sync.applied` with the actor.
- `import_overrides(rules, actor, now)` merges a rule set from the Settings
  page in one store transaction and publishes one `override.written` event
  with the count. It leaves release states alone: the rules apply on the next
  pipeline pass, as the `overrides import` command does.
- `cleanup(now)` scans every source root and returns the video-less rows.
- `trash(requests, actor, now)` re-checks each request and returns what moved
  and what was refused. `restore_trash(id, actor, now)` and
  `purge_trash_item(id, actor, now)` act on one row, and `purge_trash(now)`
  is the timed sweep the worker runs. All four publish a `cleanup.*` event;
  only the person actions carry the actor. A disabled cleanup is
  `CleanupError::Disabled`, which the API answers `400`.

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
404. `overrides.rs` covers the export's text-shaped episode keys, the import
merge with the actor event, a duplicate key and a rule the store refuses.
`routes.rs` also drives the whole duplicate switch-in: two matched releases
claim one film, a prefer write through the override route leaves them
matched, and the next problems call names the other release as the winner. `events.rs` covers the history filters, the SSE frame contract and the
`text/event-stream` response. `images.rs` covers the allowlist, the disk cache
(hit without a second fetch), the upstream 502 and malformed URLs.
`cleanup.rs` covers the list shape and fingerprint, the folder and loose
sidecar selection rules, trash/restore/delete-now over HTTP, a changed folder
refused without stopping the batch, the disabled list and 400 action, the
unknown trash id 404 and the actor in the `cleanup.trashed` event.
