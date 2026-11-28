# Spike: AniList client

Date: 2026-11-28

## Question

Can `cynic` 3.14 generate compile-time checked types from the AniList schema
and drive the two required operations (a `Page` search and a `Media` with
relations), with 30 requests per minute pacing and 429 handling, all through
our own proxy-aware HTTP client?

## Method

A scratch project (`/tmp/opencode/bakalibrary-spike-anilist`) introspected
`https://graphql.anilist.co` once and committed the generated SDL, then sent
the two documents with a reqwest 0.13.5 client through both a proxy and a
wiremock server. `governor` 0.10.4 paced the calls. Tests covered the request
body, decoding, `Retry-After` and `X-RateLimit-Reset` on 429, the pacing and
the proxy, using wiremock fixtures.

## Result

- One introspection POST produced 171,425 bytes / 9,090 lines / 190 type
  blocks of SDL, byte-identical on a second run. The file can be committed;
  `schema_path = "schema/anilist.graphql"` resolves against
  `CARGO_MANIFEST_DIR`.
- Both live documents work: the `Page` search returned the expected three
  hits for a sample title, and `Media(16498)` returned titles, synonyms,
  format, episodes, season year, start date, cover and banner, plus ten
  relation edges. The limiter paced two calls 1.86 s apart as intended.
- Live responses carry `x-ratelimit-limit: 30` and a decrementing
  `x-ratelimit-remaining`; the documented 90/min is currently degraded to 30,
  so the limit has to stay configurable and be corrected from the header.
- `cynic` with default features pulls no HTTP client and does not pin the
  reqwest major. Do not enable its `http-reqwest` feature; build the JSON body
  with `QueryBuilder::build` and send it with our client.
- Pitfalls that cost compile errors, now known: `Page` and `Media` root
  fields need `#[cynic(rename = ...)]`; every fragment whose Rust name differs
  from the GraphQL type needs `graphql_type`; enums are hand-declared with a
  fallback variant (a MANGA relation decodes as `Unrecognized` in a
  `MediaFormat` otherwise); nullable list items are
  `Option<Vec<Option<T>>>`; arguments use `name: $var`, not an expression;
  the `type` argument needs a renamed `media_type` variable; enum versions on
  `status`/`relationType` must not be mixed in one query set.
- 429 handling works when the HTTP status is checked before decoding the
  GraphQL body: wait `Retry-After`, else `max(1, reset - now)`, else 60 s,
  with at most three retries.
- A `Proxy::all` client sent `POST http://anilist-spike.invalid/graphql` to
  the wiremock proxy, so the proxy setting is honoured. SOCKS needs reqwest's
  `socks` feature.

## Decision

Adopt `cynic` 3.14 + `governor` 0.10.4 as the plan already says; the design
does not change. Operational rules for the implementation:

- the SDL lives at `crates/providers/schema/anilist.graphql` and is generated
  by a `schema-gen` feature-gated bin, never by `build.rs` (that would spend
  rate budget on every clean build);
- the limiter uses `Quota::per_minute(30).allow_burst(1)`, one cell every two
  seconds, because AniList also has an undocumented burst limiter;
- the limit comes from `x-ratelimit-limit` at runtime;
- the schema file is exempt from the 400-line cap and is only regenerated on
  a deliberate refresh.
