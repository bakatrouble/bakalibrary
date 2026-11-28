# Spike: TMDB client

Date: 2026-11-28

## Question

Which TMDB client covers the five calls the pipeline needs (movie and tv
search with year and language, tv details with seasons, season details,
episode details, images), sent through our own proxy-aware HTTP client, and
which reqwest major does the workspace then land on?

Candidates: `tmdb-api` 1.0.0-alpha.5, `tmdb-rs` 1.0.4, and a thin
`reqwest` + `serde` client for those five endpoints.

## Method

A scratch binary outside the repo (`/tmp/opencode/bakalibrary-spike-tmdb`)
ran both crates against one wiremock server used as an HTTP proxy, with the
API base set to a host that does not resolve (`http://tmdb.invalid/3`) and a
fake key. Every response was a recorded real TMDB payload. A second set of
tests served 401, 404, 429 and a non-JSON 502. `cargo tree` resolved the two
possible dependency sets.

## Result

Both clients can be driven through a client we build, and all fourteen
requests arrived at the proxy in absolute form, so neither ignores the
proxy:

- `tmdb-api` takes the client as its `Executor` (plain reqwest 0.12 or a
  `reqwest-middleware` client).
- `tmdb-rs` takes a `reqwest::Client` through `with_http_client`.

Both handle all five endpoints typed. `tmdb-rs` also parsed a messy real
tv-details payload and sparse/empty seasons.

The blockers found:

- `tmdb-api` alpha.5 fails a required call on a real payload: one guest star
  with `person_id` and no numeric `id` makes `get_tvshow_season_details`
  return `Decode("missing field id")`, losing the whole season. The fix is on
  upstream master (merged 2026-11-20) but not in the published alpha.
- `tmdb-api` alpha.5 pins reqwest 0.12 and `reqwest-middleware` 0.4 and brings
  `chrono`, so the whole workspace would drop to 0.12 for one provider.
- `tmdb-rs` 1.0.4 requires reqwest 0.13.4+ and `time`, matching the current
  stack. `tmdb-rs` + reqwest 0.13.5 + middleware 0.5.2 +
  `http-cache-reqwest` 1.0.0-alpha.11 resolve to exactly one reqwest.

Bounded gaps in the chosen crate:

- The language parameter is an `isolang::Language`, so it is a 639-1 primary
  subtag: `en-US` is sent as `en`, `ru-RU` as `ru` (TMDB serves the same data
  for en and ru), and region variants such as `zh-TW` and `pt-BR` cannot be
  requested. Textless artwork is filtered client-side by `iso_639_1` because
  `include_image_language` cannot be sent.
- It accepts a plain `reqwest::Client`, so TMDB traffic cannot pass through
  `http-cache-reqwest`. TMDB metadata caching must stay in `meta_record`.
- It is a young, single-author crate. Pin the exact version and keep the
  thin-client fallback.

Measured error handling: a 401 and a 404 keep the TMDB status code
(`Tmdb { code: 7 }`, `NotFound`); a 429 with a TMDB body becomes
`Tmdb { code: 25 }` after one internal retry that sleeps for `Retry-After`
and blocks inside `send()`; a non-JSON 502 keeps the HTTP status. Tokens may
be a v3 API key or a v4 read token.

One related trap: reqwest 0.12 and 0.13 both gate environment proxy
detection behind the `system-proxy` feature, which is part of the default
features. The workspace turns default features off, so `system-proxy` must
be listed explicitly or the "nothing configured -> environment" precedence
rule silently stops working.

## Decision

Use `tmdb-rs` 1.0.4 exactly, and put the workspace on reqwest `=0.13.5` with
`json`, `query`, `rustls`, `hickory-dns` and `system-proxy`; middleware 0.5
and `http-cache-reqwest` 1.0.0-alpha.11 for the other providers. Accept the
two gaps above, writing the 639-1 truncation into the plan and keeping TMDB
caching in `meta_record`.

If a git pin becomes acceptable, `tmdb-api` at upstream `6a5060d` is the
better long-term codebase on the same reqwest 0.13 and keeps region subtags
and the middleware executor. If region-exact languages or middleware caching
of TMDB become hard requirements, switch to the thin client.
