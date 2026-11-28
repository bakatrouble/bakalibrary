//! The governor limiter the factory hands to a provider.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use bakalibrary_providers::http::Provider;
use governor::Quota;

use crate::support::{factory, settings};

#[test]
fn anilist_is_paced_by_default() {
    let factory = factory(settings());
    let limiter = factory
        .rate_limiter(Provider::Anilist)
        .expect("anilist limit");
    assert!(limiter.check().is_ok());
    assert!(
        limiter.check().is_err(),
        "a burst of one must not let two requests through at once"
    );
}

#[test]
fn a_provider_without_a_quota_has_no_limiter() {
    let factory = factory(settings());
    assert!(factory.rate_limiter(Provider::Tmdb).is_none());
}

#[test]
fn a_configured_quota_is_used_and_shared() {
    let mut settings = settings();
    settings.limits.insert(
        Provider::Tmdb,
        Quota::with_period(Duration::from_secs(1))
            .expect("non-zero period")
            .allow_burst(NonZeroU32::new(2).expect("two")),
    );
    let factory = factory(settings);
    let first = factory.rate_limiter(Provider::Tmdb).expect("tmdb limit");
    let second = factory.rate_limiter(Provider::Tmdb).expect("tmdb limit");
    assert!(Arc::ptr_eq(&first, &second));
    assert!(first.check().is_ok());
    assert!(first.check().is_ok());
    assert!(first.check().is_err());
}
