//! AniList's rate limit headers, the `429` wait and the runtime pacing.
//!
//! AniList documents 90 requests per minute but serves 30, and it also has an
//! undocumented burst limiter (spike: anilist-client). The factory therefore
//! starts at one request every two seconds, and this module corrects that
//! pace from `x-ratelimit-limit` on every response. A `429` is handled here
//! rather than by the retry middleware, which deliberately leaves it alone.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use reqwest::header::{HeaderMap, RETRY_AFTER};
use tokio::sync::Mutex;
use tokio::time::Instant;

/// Requests per minute before the server reports its own limit.
pub const DEFAULT_LIMIT_PER_MINUTE: u32 = 30;

/// Fallback wait after a `429` that names neither `Retry-After` nor a reset.
const DEFAULT_RETRY_DELAY: Duration = Duration::from_secs(60);

/// What one AniList response says about the budget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RateLimitHeaders {
    /// `x-ratelimit-limit`: requests allowed per minute.
    pub limit: Option<u32>,
    /// `x-ratelimit-remaining`: requests left in the current window.
    pub remaining: Option<u32>,
    /// `x-ratelimit-reset`: unix seconds when the window refills.
    pub reset_epoch_secs: Option<u64>,
    /// `Retry-After`: seconds the server asks us to wait.
    pub retry_after_secs: Option<u64>,
}

impl RateLimitHeaders {
    /// Read the four headers a response may carry.
    #[must_use]
    pub fn from_headers(headers: &HeaderMap) -> Self {
        Self {
            limit: number(headers, "x-ratelimit-limit").and_then(|value| u32::try_from(value).ok()),
            remaining: number(headers, "x-ratelimit-remaining")
                .and_then(|value| u32::try_from(value).ok()),
            reset_epoch_secs: number(headers, "x-ratelimit-reset"),
            retry_after_secs: headers
                .get(RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.trim().parse().ok()),
        }
    }

    /// How long to wait before retrying a `429`.
    ///
    /// `Retry-After` wins when present. AniList otherwise documents
    /// `x-ratelimit-reset` as unix seconds, so the wait is the remaining time
    /// to that instant, at least one second. With neither header the wait is
    /// one minute.
    #[must_use]
    pub fn retry_delay(&self, now_epoch_secs: u64) -> Duration {
        if let Some(secs) = self.retry_after_secs {
            return Duration::from_secs(secs);
        }
        self.reset_epoch_secs.map_or(DEFAULT_RETRY_DELAY, |reset| {
            Duration::from_secs(reset.saturating_sub(now_epoch_secs).max(1))
        })
    }
}

/// Reads one numeric header; a blank or non-numeric value counts as absent.
fn number(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse().ok())
}

/// The shared governor limiter, rebuilt when the server reports a different
/// limit. One cell per request period, burst one: AniList also rejects bursts.
pub(crate) struct Throttle {
    state: Mutex<ThrottleState>,
}

struct ThrottleState {
    limiter: Arc<DefaultDirectRateLimiter>,
    /// The pace the config allows; the server may only lower it.
    configured_limit: u32,
    /// The pace in force, after the server's last report.
    limit_per_minute: u32,
    /// When a rebuilt limiter must not be used before this instant. A fresh
    /// `governor` bucket starts full, so without the pause the first request
    /// after lowering the limit would be let through at once and the two
    /// requests around the change would form a burst of two.
    pause_until: Option<Instant>,
}

impl Throttle {
    /// `quota` is the configured AniList quota, when the config has one. Its
    /// replenish interval gives the configured requests per minute, which acts
    /// as a ceiling: a server that reports a higher limit does not make the
    /// pace faster than the config allows.
    pub(crate) fn new(
        limiter: Option<Arc<DefaultDirectRateLimiter>>,
        quota: Option<Quota>,
    ) -> Self {
        let limiter = limiter.unwrap_or_else(|| Arc::new(RateLimiter::direct(DEFAULT_QUOTA)));
        let configured_limit = quota.map_or(DEFAULT_LIMIT_PER_MINUTE, |quota| {
            implied_limit(quota.replenish_interval())
        });
        Self {
            state: Mutex::new(ThrottleState {
                limiter,
                configured_limit,
                limit_per_minute: configured_limit,
                pause_until: None,
            }),
        }
    }

    /// Wait until the next request is allowed.
    pub(crate) async fn acquire(&self) {
        let (limiter, pause_until) = {
            let state = self.state.lock().await;
            (state.limiter.clone(), state.pause_until)
        };
        if let Some(at) = pause_until {
            tokio::time::sleep_until(at).await;
        }
        limiter.until_ready().await;
    }

    /// Replace the pacing when `x-ratelimit-limit` lowers it below the
    /// configured pace. A change is logged once so a misconfigured quota is
    /// visible.
    pub(crate) async fn observe(&self, headers: &RateLimitHeaders) {
        let Some(reported) = headers.limit.filter(|limit| *limit > 0) else {
            return;
        };
        let mut state = self.state.lock().await;
        let effective = reported.min(state.configured_limit).max(1);
        if effective == state.limit_per_minute {
            return;
        }
        if let Some(quota) = quota_for(effective) {
            state.limiter = Arc::new(RateLimiter::direct(quota));
            state.limit_per_minute = effective;
            state.pause_until = Some(Instant::now() + period_for(effective));
            tracing::info!(
                limit_per_minute = effective,
                reported_limit_per_minute = reported,
                "AniList rate limit reported in the response headers"
            );
        }
    }

    pub(crate) async fn limit_per_minute(&self) -> u32 {
        self.state.lock().await.limit_per_minute
    }
}

const DEFAULT_QUOTA: Quota = Quota::per_minute(DEFAULT_LIMIT).allow_burst(NonZeroU32::MIN);

/// The limit used when nothing reports one.
const DEFAULT_LIMIT: NonZeroU32 = match NonZeroU32::new(DEFAULT_LIMIT_PER_MINUTE) {
    Some(limit) => limit,
    None => NonZeroU32::MIN,
};

/// Requests per minute that a one-cell-per-`period` quota implies.
fn implied_limit(period: Duration) -> u32 {
    let per_minute = 60_000_000_000_u128 / period.as_nanos().max(1);
    u32::try_from(per_minute).unwrap_or(u32::MAX).max(1)
}

/// One request period at `limit_per_minute`.
fn period_for(limit_per_minute: u32) -> Duration {
    let nanos = 60_000_000_000_u64 / u64::from(limit_per_minute.max(1));
    Duration::from_nanos(nanos.max(1))
}

/// One cell per [`period_for`], burst one.
fn quota_for(limit_per_minute: u32) -> Option<Quota> {
    Quota::with_period(period_for(limit_per_minute)).map(|quota| quota.allow_burst(NonZeroU32::MIN))
}
