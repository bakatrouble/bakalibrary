# web

Files: `web/` — `src/main.ts`, `src/App.vue`, `src/router/index.ts`,
`src/api/queries.ts`, `src/api/generated/` (generated), `src/realtime/`,
`src/pages/Home.vue`.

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

`src/api/queries.ts` owns the vue-query key factory and the read queries.
Detail keys nest under their collection key (`['releases', id]` under
`['releases']`), so invalidating a prefix refreshes the list and its details.
Only the `GET /api/stats` query exists so far; pages add their own reads with
the same keys.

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

## App shell

`src/router/index.ts` maps `/` to the Home page and sends unknown paths back
to `/`; the Rust SPA router already serves `index.html` for non-`/api`
paths. `App.vue` is the `UApp` shell with the product header, the stream
badge and the API document link. `Home.vue` is a scaffold landing page: it
reads `/api/stats` through the generated client and the shared query key, so
the stream, the query cache and the client are wired end to end before the
real pages land.

## Checks

From `web/`:

- `bun run check` — Biome CI and ESLint;
- `bun run test` — vitest;
- `bunx vue-tsc --noEmit` — strict type check;
- `bun run build` — type check, then the Vite production build.
