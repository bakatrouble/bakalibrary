# web

Files: `web/` — `src/main.ts`, `src/App.vue`, `src/router/index.ts`,
`src/api/queries.ts`, `src/api/actions.ts`, `src/api/generated/` (generated),
`src/realtime/`, `src/model/`, `src/components/`, `src/pages/`,
`src/telemetry/ui-error.ts`.

The app is the plain-Vue variant of the bakasync web stack (PLAN section 5.9):
Vue 3 and Vite, Nuxt UI v4 through `@nuxt/ui/vite`, Tailwind v4,
`vue-router`, `@tanstack/vue-query`, Biome, ESLint (Vue and Tailwind rules
only), `vue-tsc` in strict mode, vitest and bun. There is no Nuxt framework
and no server-side rendering; the Rust server embeds `web/dist` in release
builds and debug builds proxy the Vite dev server.

## Client

`bun run gen:api` runs `@hey-api/openapi-ts` over `../src/docs/openapi.yaml`
into `src/api/generated/`. The document is rendered from the route and wire
annotations by `build.rs`; a schema change commits the regenerated YAML and
the generated client together, and the generated directory is never edited by
hand. The client uses relative URLs, so it follows the page's origin: `/api`
on the Rust server, and the Vite dev proxy to `127.0.0.1:8790` during
development.

`src/api/queries.ts` owns the vue-query key factory and the read (GET)
queries. Detail keys nest under their collection key (`['releases', id]`
under `['releases']`), so invalidating a prefix refreshes the list and its
details. The list key also carries its filters, so each filter set is cached
separately. `unwrap` turns a generated client result into data or an
`ApiError` with the server's problem detail and status.

`src/api/actions.ts` owns the writes: accepting a stored candidate, pinning a
search hit or reference, writing an override and ignoring a release. Each
action unwraps the answer and invalidates the review, release, plan, problem,
stats and activity caches, so a page does not wait for the next engine event
to see its own change. `searchProvider` sends the manual search and does not
touch the caches; the answer belongs to the card that asked.

## Live updates

`src/realtime/invalidation.ts` is the single mapping from an engine event
kind to the cache prefixes it makes stale. `GET /api/events` names every SSE
frame after its kind (`release.matched`, `sync.applied`, ...), so the event
name alone decides what reloads; the payload is only for the Activity page.
A `lag` frame means the client missed frames and reloads every cache.

`src/realtime/useEngineEvents.ts` opens one `EventSource` for the lifetime of
the app, listens for every kind plus `lag`, and invalidates through the query
client. The browser reconnects on its own; the composable reports
`connecting`, `live` or `offline` for the header badge. It is started in
`App.vue` and closed with the app's effect scope, so pages never open their
own stream.

## Review queue

`pages/Review.vue` reads `GET /api/review` and renders one
`components/ReviewCard.vue` per item. The card shows the parsed titles, season
hint and episode range, the match row when the matcher left a suggestion, and
every scored candidate with its title similarity and four signed adjustments
(`model/candidates.ts`). A candidate's Accept button posts its index to
`/releases/{id}/match`; the kind, season and offset fields are stored through
the override route; Ignore writes a rule without the reference fields. The
review item carries the release's effective override, so each card merges its
file and sidecar maps into the payload before writing, because the route
replaces the whole rule.

`components/ManualSearch.vue` searches AniList, TMDB TV or TMDB movies through
`GET /api/search/{provider}` and pins one hit by its reference. The server
applies the provider cache and rate limit, so the browser never spends the
budget itself. Search and action failures go through `reportUiError`, which
logs one `[bakalibrary]` line per error.

## Releases

`pages/Releases.vue` reads `GET /api/sources` for the root filter and
`GET /api/releases` with the state, kind, root and path filters. A release
opens `pages/Release.vue`, which shows the stored parse, the match, an
episode map and the file tree. `model/parsed.ts` narrows the stored `parsed`
JSON and `model/files.ts` builds the tree, the episode map and the override
payload.

`components/EpisodeMapView.vue` distinguishes the key the store saved
(`file.episode_key`) from a preview that applies the release offset to the
parsed episode. `components/FileBrowser.vue` shows each file's role, parsed
key and Jellyfin sidecar name. It drags a subtitle or audio file onto a video
to move it, and each video has an episode-key input; both changes are written
with `PUT /releases/{id}/overrides` as the `sidecars` and `files` maps, merged
into the effective rule so a `ref`, kind or offset is not dropped.

The stored payload keeps `files` as `EpisodeKey` values, whose JSON shape is
`{"season": 2, "episode": 5}`, while the request takes the text form
`s02e05`. `model/files.ts` reads both shapes, so a saved key shows in the
input after the detail refetch and travels back in the next sidecar or field
save.

## App shell

`src/router/index.ts` maps `/` to the Home page, `/review` to the queue,
`/releases` and `/releases/:id` to the release pages, and sends unknown paths
back to `/`; the Rust SPA router already serves `index.html` for non-`/api`
paths. `App.vue` is the `UApp` shell with the product header, the page links,
the stream badge and the API document link. `Home.vue` is the landing page: it
reads `/api/stats` through the generated client and the shared query key.

## Checks

From `web/`:

- `bun run check` — Biome CI and ESLint;
- `bun run test` — vitest;
- `bunx vue-tsc --noEmit` — strict type check;
- `bun run build` — type check, then the Vite production build.
