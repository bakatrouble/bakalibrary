//! Proxy precedence and the pure parts of the settings.

use std::time::Duration;

use bakalibrary_providers::http::{
    HttpClientFactory, HttpError, HttpSettings, Provider, ProviderProxy, ProxySetting,
};
use governor::Quota;

fn with_global(proxy: &str) -> HttpSettings {
    HttpSettings {
        proxy: Some(proxy.to_owned()),
        ..HttpSettings::default()
    }
}

#[test]
fn a_provider_override_beats_the_global_proxy() {
    let mut settings = with_global("http://global.example:3128");
    settings.providers.insert(
        Provider::Tmdb,
        ProviderProxy {
            proxy: Some("socks5h://tmdb.example:1080".to_owned()),
        },
    );
    assert_eq!(
        settings.proxy_for(Provider::Tmdb),
        ProxySetting::Url("socks5h://tmdb.example:1080")
    );
    assert_eq!(
        settings.proxy_for(Provider::Anilist),
        ProxySetting::Url("http://global.example:3128")
    );
}

#[test]
fn none_forces_a_direct_connection_over_the_global_proxy() {
    let mut settings = with_global("http://global.example:3128");
    settings.providers.insert(
        Provider::Jellyfin,
        ProviderProxy {
            proxy: Some("none".to_owned()),
        },
    );
    assert_eq!(settings.proxy_for(Provider::Jellyfin), ProxySetting::Direct);
}

#[test]
fn nothing_configured_keeps_the_environment() {
    let settings = HttpSettings::default();
    for provider in Provider::ALL {
        assert_eq!(settings.proxy_for(provider), ProxySetting::Environment);
    }
}

#[test]
fn blank_values_count_as_unset_and_none_is_case_insensitive() {
    assert_eq!(ProxySetting::from_value("  "), ProxySetting::Environment);
    assert_eq!(ProxySetting::from_value(" NONE "), ProxySetting::Direct);
    assert_eq!(
        ProxySetting::from_value(" http://proxy.example "),
        ProxySetting::Url("http://proxy.example")
    );
}

#[test]
fn a_blank_provider_proxy_falls_through_to_the_global_proxy() {
    let mut settings = with_global("http://global.example:3128");
    for blank in ["", "   "] {
        settings.providers.insert(
            Provider::Tmdb,
            ProviderProxy {
                proxy: Some(blank.to_owned()),
            },
        );
        assert_eq!(
            settings.proxy_for(Provider::Tmdb),
            ProxySetting::Url("http://global.example:3128"),
            "blank value {blank:?} must inherit the global proxy"
        );
    }
}

#[test]
fn an_unsupported_scheme_proxy_is_redacted_in_the_summary_and_debug() {
    let settings = with_global("ftp://user:hunter2@leaky.example:21");
    let summary = settings.summary();
    assert!(summary.contains("ftp://***@leaky.example"), "{summary}");
    assert!(!summary.contains("hunter2"), "{summary}");
    assert!(!summary.contains("user:"), "{summary}");
    let debug = format!("{settings:?}");
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(!debug.contains("user:"), "{debug}");
}

#[test]
fn no_proxy_entries_are_trimmed_and_joined() {
    let settings = HttpSettings {
        no_proxy: vec![
            " localhost ".to_owned(),
            String::new(),
            ".home.example".to_owned(),
        ],
        ..HttpSettings::default()
    };
    assert_eq!(
        settings.no_proxy_list().as_deref(),
        Some("localhost,.home.example")
    );
    let empty = HttpSettings {
        no_proxy: Vec::new(),
        ..HttpSettings::default()
    };
    assert_eq!(empty.no_proxy_list(), None);
}

#[test]
fn the_summary_redacts_every_proxy_url() {
    let mut settings = with_global("socks5h://user:hunter2@global.example:1080");
    settings.providers.insert(
        Provider::Tmdb,
        ProviderProxy {
            proxy: Some("http://user:swordfish@tmdb.example:3128".to_owned()),
        },
    );
    settings.providers.insert(
        Provider::Jellyfin,
        ProviderProxy {
            proxy: Some("none".to_owned()),
        },
    );
    let summary = settings.summary();
    assert!(
        summary.contains("socks5h://***@global.example:1080"),
        "{summary}"
    );
    assert!(
        summary.contains("http://***@tmdb.example:3128"),
        "{summary}"
    );
    assert!(summary.contains("jellyfin=none"), "{summary}");
    assert!(summary.contains("anilist=socks5h://***@global.example:1080"));
    assert!(!summary.contains("hunter2"), "{summary}");
    assert!(!summary.contains("swordfish"), "{summary}");
    assert!(!summary.contains("user:"), "{summary}");

    let debug = format!("{settings:?}");
    assert!(!debug.contains("hunter2"), "{debug}");
    assert!(!debug.contains("swordfish"), "{debug}");
    let provider_debug = format!(
        "{:?}",
        settings.providers.get(&Provider::Tmdb).expect("tmdb entry")
    );
    assert!(!provider_debug.contains("swordfish"), "{provider_debug}");
}

#[test]
fn every_supported_proxy_scheme_is_accepted() {
    for scheme in ["http", "https", "socks5", "socks5h"] {
        let settings = with_global(&format!("{scheme}://proxy.example:1080"));
        HttpClientFactory::new(settings)
            .unwrap_or_else(|error| panic!("{scheme} rejected: {error}"));
    }
}

#[test]
fn an_unsupported_scheme_is_rejected_without_the_credentials() {
    let settings = with_global("ftp://user:hunter2@proxy.example:21");
    let error = HttpClientFactory::new(settings).expect_err("ftp is not a proxy scheme");
    let message = error.to_string();
    assert!(message.contains("unsupported scheme"), "{message}");
    assert!(!message.contains("hunter2"), "{message}");
    assert!(!message.contains("user:"), "{message}");
}

#[test]
fn a_broken_proxy_url_is_rejected() {
    let settings = with_global("not a url");
    let error = HttpClientFactory::new(settings).expect_err("no scheme");
    assert!(matches!(error, HttpError::InvalidProxy { .. }), "{error}");
}

#[test]
fn bad_settings_are_rejected_before_a_client_is_built() {
    let zero_timeout = HttpSettings {
        timeout_secs: 0,
        ..HttpSettings::default()
    };
    assert!(matches!(
        HttpClientFactory::new(zero_timeout),
        Err(HttpError::InvalidSetting { .. })
    ));

    let blank_agent = HttpSettings {
        user_agent: "  ".to_owned(),
        ..HttpSettings::default()
    };
    assert!(matches!(
        HttpClientFactory::new(blank_agent),
        Err(HttpError::InvalidSetting { .. })
    ));

    let backwards = HttpSettings {
        retry_min: Duration::from_secs(10),
        retry_max: Duration::from_secs(1),
        ..HttpSettings::default()
    };
    assert!(matches!(
        HttpClientFactory::new(backwards),
        Err(HttpError::InvalidSetting { .. })
    ));
}

#[test]
fn default_limits_pace_anilist_only() {
    let settings = HttpSettings::default();
    assert_eq!(
        settings.limits.get(&Provider::Anilist),
        Some(
            &Quota::with_period(Duration::from_secs(2))
                .expect("non-zero period")
                .allow_burst(std::num::NonZeroU32::new(1).expect("one"))
        )
    );
    assert!(!settings.limits.contains_key(&Provider::Tmdb));
}
