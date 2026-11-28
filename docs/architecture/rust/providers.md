# providers

Files: `crates/providers/src/lib.rs`, `meta.rs`, `http/mod.rs`,
`http/settings.rs`, `http/factory.rs`, `http/error.rs`, `anilist/mod.rs`,
`anilist/client.rs`, `anilist/graphql.rs`, `anilist/cache.rs`,
`anilist/rate_limit.rs`, `anilist/error.rs`, `tmdb/mod.rs`, `tmdb/client.rs`,
`tmdb/cache.rs`, `tmdb/convert.rs`, `tmdb/payload.rs`, `tmdb/error.rs`,
`tmdb/language.rs`, plus the committed `schema/anilist.graphql`.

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
`Retry-After` or `X-RateLimit-Reset` themselves, and `tmdb-rs` retries once
inside its own `send`. TMDB takes the plain client, so it applies
`retry_policy()` to transport errors itself and leaves `429` to the crate.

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

## TMDB client

`TmdbClient::new(factory, token, metadata_language, MetaRepo)` wraps a
`tmdb-rs` client around the factory's plain `reqwest::Client` for
`Provider::Tmdb`, so the proxy, user agent and timeouts apply. The token comes
from `BAKALIBRARY__TMDB_TOKEN`: a JWT-shaped v4 read token is sent as a bearer
token, anything else as a v3 `api_key`. A blank token is
`TmdbError::MissingToken`, and a configured language without a 639-1 subtag is
`TmdbError::UnsupportedLanguage`; neither reaches the network. The factory's
TMDB governor limiter is used when the config gives the provider a quota.

`search_movies` and `search_tv` take the optional release year and send a
639-1 language: Russian when `whatlang::detect_script` sees a Cyrillic title,
and `naming.metadata_language` truncated to its primary subtag otherwise, so
`en-US` becomes `en` and `zh-TW` or `pt-BR` cannot be requested exactly. The
hits are returned as the crate's `MovieShort` and `TvShort`; searches are not
cached, because TMDB sits outside the middleware disk cache.

`movie`, `tv`, `season` and `episode` return the payload types in
`tmdb/payload.rs`. In the same operation the client fetches the image list
(`movie_images`, `tv_images`, `tv_season_images`) and, for a show, its
`external_ids`; the entry's own `poster_path` or `backdrop_path` fills an
empty list. `Images::poster` and `Images::backdrop` prefer a textless image
(no `iso_639_1`) and otherwise take the best-voted one. URLs use the crate's
size helpers: posters at `Poster::w185`, backdrops at `Backdrop::original`,
episode stills at `Still::w300`. A `404` on the entry is `Ok(None)`; a `404`
on the images call leaves the lists empty instead of losing the entry.
`tmdb-rs` exposes `tv_episode_images`, but its `Images` type has only
`posters`, `backdrops` and `logos`, while TMDB's documented episode-images
body carries `stills`, so that endpoint decodes to empty lists; the episode's
`still` from its details payload is what PLAN section 5.6 needs.

The crate types only deserialize, so the client copies the fields bakalibrary
uses into its own payload types, which round-trip through `meta_record` with
`provider = "tmdb"`. A movie is `kind = movie`; a show, a season and an
episode are `kind = show`. The provider id is composite, so one key space
covers all four: `movie/<id>`, `tv/<id>`, `tv/<id>/season/<n>` and
`tv/<id>/season/<n>/episode/<n>`. A payload answers from the cache while
`refresh_after` is in the future; an expired or undecodable record is fetched
again and replaced, one `MetaRepo::put` upsert on the same key. The window is
one day while the entry airs and fourteen days once it has finished
(`providers::meta`): a movie until its release date passes, a show while
`in_production` or until its last air date, a season while any episode has no
air date or a future one, an episode until its air date.

Transport failures are retried with the factory's policy, since the plain
client has no middleware; a `429` is not retried here. A transport error is
rebuilt with `without_url`, and TMDB error bodies never carry the token, so no
error message repeats the credential.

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

The TMDB tests serve fixtures in `crates/providers/tests/fixtures/tmdb/`.
There is no TMDB token, so the files are written from TMDB's documented v3
responses instead of being recorded: the sample titles' real ids (`Tremors`
9362, `Hannibal` 40008) with placeholder image paths. They cover a movie and a
show search with the year, a Cyrillic search, movie, show, season and episode
details with their artwork, the v4 bearer token, the configured proxy,
transport-error retry and the `429` the crate already retries once. A test
pins the crate's missing episode `stills` decode. The cache tests check the
hit, an expired and an unreadable record, a `404`, the artwork fallback, the
composite provider ids and the refresh window; policy tests cover the artwork
choice and every airing rule. Two live tests are `#[ignore]`d and read
`BAKALIBRARY__TMDB_TOKEN`.
