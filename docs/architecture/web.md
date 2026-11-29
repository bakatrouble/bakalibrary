# web

Files: `web/` — `src/main.ts`, `src/App.vue`, `src/router/index.ts`,
`src/api/queries.ts`, `src/api/actions.ts`, `src/api/generated/` (generated),
`src/realtime/`, `src/model/`, `src/components/`, `src/pages/`, `src/utils/`,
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
`components/ReviewCard.vue` per item. The card is two columns from the `lg`
breakpoint. The left column has the parsed titles, season hint and episode
range, and the episode list (`EpisodeMapView`): each video, its parsed key, the
offset, and the library key it links as. The card reads the release's files
from `GET /api/releases/{id}` for that list, and the list follows the offset
field as it is typed. The right column has the match row when the matcher left
a suggestion, every scored candidate with its title similarity and signed
adjustments (`model/candidates.ts`), the kind, season and offset fields, and the
manual search. A candidate's Accept button posts its index to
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

Clearing a match: the release page's "Clear and match again" button and the
Releases list's selection bar call `rematchReleases` (`api/actions.ts`), which
posts the ids to `POST /api/releases/rematch` and refreshes the release caches.
The list keeps the selection until a pass finishes; a refused id (unknown
release) shows the server's message and changes nothing.

## Dashboard, Output preview and Library

`pages/Dashboard.vue` reads `/api/stats` through the shared key: the state
counts link to the Releases page with the state filter, and the same view
gives the watcher health (`store_healthy`, queue depth, last scan, last
full rescan and last apply), the provider budgets and the newest events.
Orphan and conflict counts are not part of the stats call because they need
the linking pass; the Problems page computes them.

`pages/Plan.vue` reads `/api/plan` and shows the counts, the operations
grouped by action (`model/plan.ts`) and the conflicts and skipped releases.
`planChanged` (`model/plan.ts`) decides the "manifest already matches" notice
from operations, conflicts and skipped releases together, so a plan that only
skips releases still shows its skipped section instead of reporting nothing
to do. The page itself is the dry run: nothing is written until
`components/ApplyPanel.vue` posts `/api/apply` after its confirm step, and
the panel shows what the reconcile wrote. The daemon has no dry-run switch
yet, so there is no toggle to turn one on.

`pages/Library.vue` reads `/api/library` and builds the manifest paths into a
tree (`model/library.ts`): the four library folders, each item, its seasons,
the linked files with their targets, the NFO and image counts, and the
release that owns each path. `components/LibraryNode.vue` renders one folder
recursively and opens the first level. Refresh metadata is an apply: the NFO
and artwork are files the reconcile rewrites from the stored matches, so
Jellyfin rereads them on its next scan. A provider refetch is the `refresh`
command's work, which is still a stub.

## Problems and Activity

`pages/Problems.vue` reads `/api/problems` and `/api/releases`: the
duplicates come back named by release path, so `model/problems.ts` resolves
each path to the release id the switch-in write needs, both the duplicate's
and the current winner's (`row.winnerId`). Switch in (`switchInRelease` in
`api/actions.ts`) fetches the duplicate's release detail, merges `prefer`
into its effective rule (`model/overrides.ts`) and saves it through the
override route, so a reference, season or file key the release already
carries is kept. Before that it clears the winner's own `prefer`, when it
carries one from an earlier switch: the duplicate ranking breaks a tie
between two preferred claims by source order, so leaving the old flag set
would undo the switch the next time either release is preferred. Clearing it
removes the rule outright, through `DELETE /api/releases/{id}/overrides`
(`removeOverrides`), when `prefer` was the winner's only field, since the
store refuses a rule that would be left empty. The engine treats a write or
a removal whose only change is `prefer` or `keep` as a preference edit: the
release stays matched, so Apply relinks the slot without a rescan, and the
Problems row flips to the new winner. Provider failures show the payload's
error, conflicts show the blocked output path, skipped releases link to
their page, and an orphan sidecar links to its release, where a drag moves
it onto a video.

`pages/Activity.vue` reads `/api/activity` with a page size, a release and a
kind list in the query key. Each row shows the kind, the release and the
headline `model/activity.ts` picks from the payload; the payload itself opens
as JSON. The live stream invalidates the page, so new events appear without a
reload.

## Cleanup

`pages/Cleanup.vue` reads `GET /api/cleanup` and `GET /api/trash`. The Folders
tab lists every video-less folder and orphan loose sidecar with its reason
(`sidecars only`, `ignored files only`, `empty`, `loose sidecar`), size, role
counts, last change and fingerprint; a row expands to its file list.
`model/cleanup.ts` owns the labels, the row key, the selection summary and
`canTrash`. Selecting rows opens an inline confirmation that lists every path
and the total size and repeats the qBittorrent warning; the write posts the
paths and their fingerprints to `/api/cleanup/trash`, and the page shows what
moved and what the server refused. The Trash tab lists the trashed rows with
their purge date, restore and a two-step delete-now. When `enabled` is false
the list still loads and every action is disabled.

`cleanup.trashed`, `cleanup.restored` and `cleanup.purged` invalidate the
cleanup, trash, release and library caches, so the page and the rest of the
app agree before the watcher's follow-up rescan.

## Settings

`pages/Settings.vue` reads `/api/config` (already redacted by the server) and
renders it as dotted rows (`model/settings.ts`), with arrays of scalars joined
on one row and arrays of tables descended by index. Overrides export
downloads `GET /api/overrides` as JSON; import reads the file, checks it is an
array of `{key, payload}` and sends it to `PUT /api/overrides`, which merges
by key.

## App shell

`src/router/index.ts` maps `/` to the Dashboard, `/review`, `/releases` and
`/releases/:id`, `/library`, `/plan`, `/problems`, `/cleanup`, `/activity` and
`/settings` to their pages, and sends unknown paths back to `/`; the Rust SPA
router already serves `index.html` for non-`/api` paths. `App.vue` is the
`UApp` shell with the product header, the page links, the stream badge and the
API document link. The Review link carries a badge with the count of the
review queue and turns the link's text to the warning colour while the count is
above zero; the queue query is the shared `reviewQuery`, which the realtime
layer already refreshes on release events. `src/utils/instant.ts` formats the RFC 3339 values the pages
show.

## Checks

From `web/`:

- `bun run check` — Biome CI and ESLint;
- `bun run test` — vitest;
- `bunx vue-tsc --noEmit` — strict type check;
- `bun run build` — type check, then the Vite production build.

The model modules are pure and unit-tested: `plan.ts`, `library.ts`,
`problems.ts`, `activity.ts`, `settings.ts`, `overrides.ts`, `cleanup.ts` and
`utils/instant.ts`. The query and action wrappers are tested against a mocked
generated client.
