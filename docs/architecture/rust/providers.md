# providers

Files: `crates/providers/src/lib.rs`, `http/mod.rs`, `http/settings.rs`,
`http/factory.rs`, `http/error.rs`, `anilist/mod.rs`, `anilist/client.rs`,
`anilist/graphql.rs`, `anilist/cache.rs`, `anilist/rate_limit.rs`,
`anilist/error.rs`, plus the committed `schema/anilist.graphql`.

The crate owns every outbound client. Its first part is the shared HTTP
stack; the AniList client, the TMDB client and the crosswalk loader build on it
(PLAN section 5.10). No other crate creates a `reqwest::Client`.

## Settings

`HttpSettings` is the decoded `[http]` table. The root crate's `HttpConfig`
converts into it, so this crate does not depend on the binary. It carries the
global proxy, `no_proxy`, connect and request timeouts, the generic user
agent, the retry count and backoff bounds, per-provider proxy overrides, and
per-provider `governor` quotas.

`Provider` names the five clients: `anilist`, `tmdb`, `jellyfin`,
`anime-lists` and `images`. Only the first three have config sections; the
others inherit the global proxy and have no rate limit by default.

`HttpSettings::proxy_for` resolves one provider in this order:

1. the provider's own `proxy` value;
2. the global `proxy`;
3. `ProxySetting::Environment`, which leaves `reqwest` reading
   `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` itself.

`proxy = "none"` (case-insensitive) is `ProxySetting::Direct`, which calls
`ClientBuilder::no_proxy` and therefore also ignores the environment. A blank
provider value counts as unset and falls through to the global proxy; a blank
global value is `Environment`. The four accepted schemes are `http`, `https`,
`socks5` and `socks5h`; `reqwest`'s `socks` feature is enabled. `Config::validate`
runs the same URL check at load time, so an unsupported scheme fails startup
before the config summary is logged.

The environment names `BAKALIBRARY_HTTP_*` are mapped into the same table by
`src/config/env.rs`, so a configured value always beats `HTTP_PROXY`. The
`no_proxy` list is attached to a configured proxy; a proxy that comes from the
environment uses `NO_PROXY` as `reqwest` defines it.

`HttpSettings::summary` and the `Debug` impls are the only forms used for
logs and the Settings page. Every proxy URL goes through
`http::redact_proxy_url`, so the scheme, host and port survive and a user name
or password becomes `***`. This also covers schemes the factory rejects,
because the config summary is rendered before validation can fail. Errors
never repeat the URL, and a `reqwest` build error is stored with `without_url`.

## Clients

`HttpClientFactory::new` validates every URL and value once, then creates one
`governor::RateLimiter` per configured quota (AniList starts at one request
every two seconds, burst one, from the AniList spike).

- `client(provider)` returns a plain `reqwest::Client`. `tmdb-rs` takes this
  type, so TMDB does not pass through the middleware and caches in
  `meta_record`.
- `middleware_client(provider)` adds `reqwest-retry`'s exponential backoff for
  the other providers.
- `retry_policy()` exposes the same backoff for a plain-client provider.
- `rate_limiter(provider)` returns the shared limiter, or `None` when the
  provider has no quota.

The retry strategy repeats server errors, `408` and connection failures. It
deliberately does not retry `429`: AniList and the crosswalk read
`Retry-After` or `X-RateLimit-Reset` themselves, and TMDB retries once inside
its own `send`.

## AniList client

`AnilistClient::new` takes the factory and the store's `MetaRepo`. It builds
the factory's middleware client for `Provider::Anilist`, so the proxy, user
agent, timeouts and retry policy apply, and it shares the factory's governor
limiter.

Two documents, typed with `cynic` against the committed SDL in
`crates/providers/schema/anilist.graphql`:

- `search(query, per_page)` sends `Page(media(search:, type: ANIME))` and
  decodes `SearchHit` values: the three titles, synonyms, format, episodes,
  season year, status, cover and banner.
- `media(id)` sends `Media(id:)` and decodes the full entry with its relation
  edges (`Media`, `RelationMedia`, `MediaEdge`). A `404` from that query is
  `Ok(None)`: AniList reports a missing id as a GraphQL error with a null
  `Media`.

The fragments are decode-only. The cache stores the raw `Media` JSON object,
so a `meta_record.payload` is exactly the provider's shape. `media` answers
from `meta_record` while `refresh_after` is in the future; an expired or
undecodable record is fetched again and replaced. The window is one day for
`RELEASING` and `NOT_YET_RELEASED` entries and fourteen days otherwise
(`anilist::refresh_after`). Writes go through `MetaRepo::put`, one upsert on
`(provider, provider_id, kind)`, with `kind = anime`.

`429` handling is ours because the retry middleware leaves it alone. A call
waits `Retry-After`, then the remaining time to `x-ratelimit-reset`, then one
minute, and is tried at most three times. The limiter starts at one request
every two seconds. When a response reports a lower `x-ratelimit-limit` than
the configured quota, the pace is rebuilt to match it and the next request
waits one new period first: a fresh `governor` bucket starts full, and without
that pause the request after the change would be let through at once, forming
a burst of two around the change. A report at or above the configured quota
changes nothing; the config is a ceiling and the client never sends faster
than it. So the default two-second pace stays at 30/min when the server
reports 60, and a report of 15 spaces requests four seconds apart.

The SDL is regenerated only by the `schema-gen` feature-gated binary
(`cargo run -p bakalibrary-providers --features schema-gen --bin schema-gen`),
never by `build.rs`: introspection spends the rate budget.

## Tests

`crates/providers/tests/unit/` starts a wiremock server as the proxy. The
tests check that every client sends absolute-form requests to it, that
`no_proxy` and `"none"` connect directly, that a provider override beats the
global proxy, that the user agent and timeout are applied, that server errors
retry the configured number of times, that the limiter is shared and paced,
and that a proxy password never appears in the captured log output.

The AniList tests serve the recorded responses in
`crates/providers/tests/fixtures/anilist/` (a Frieren search, Shingeki no
Kyojin with relations, a missing id) and use a real SQLite file for the
metadata cache. They check the request body, decoding, the cache hit, an
expired record, an unreadable record, a `404`, a server error, the `429`
retry and the limit correction. The live test is `#[ignore]`d and rebuilds
nothing: it only proves the endpoint still answers.
