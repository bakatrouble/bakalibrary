# providers

Files: `crates/providers/src/lib.rs`, `http/mod.rs`, `http/settings.rs`,
`http/factory.rs`, `http/error.rs`.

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

## Tests

`crates/providers/tests/unit/` starts a wiremock server as the proxy. The
tests check that every client sends absolute-form requests to it, that
`no_proxy` and `"none"` connect directly, that a provider override beats the
global proxy, that the user agent and timeout are applied, that server errors
retry the configured number of times, that the limiter is shared and paced,
and that a proxy password never appears in the captured log output.
