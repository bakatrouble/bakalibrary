//! The `OverrideRepo`: stored rules, payload validation, Glob resolution and
//! the transactional pin write.

use std::collections::BTreeMap;

use bakalibrary_schema::{EpisodeKey, MediaKind};
use bakalibrary_store::StoreError;
use bakalibrary_store::records::{
    MatchMethod, MatchRecord, OverridePayload, ReleaseRecord, ReleaseState,
};
use bakalibrary_store::test_helpers;
use serde_json::json;

use crate::fixtures::source_root;
use crate::support::scratch;

fn payload() -> OverridePayload {
    OverridePayload {
        reference: Some("anilist:154587".parse().expect("a provider ref")),
        ..OverridePayload::default()
    }
}

fn ignore_payload() -> OverridePayload {
    OverridePayload {
        ignore: true,
        ..OverridePayload::default()
    }
}

fn keep_payload() -> OverridePayload {
    OverridePayload {
        keep: true,
        ..OverridePayload::default()
    }
}

#[tokio::test]
async fn a_rule_round_trips_with_its_payload() {
    let scratch = scratch().await;
    let stored = scratch
        .store
        .overrides
        .put("Anime/Frieren", &payload(), test_helpers::instant(10))
        .await
        .unwrap();

    assert_eq!(stored.key, "Anime/Frieren");
    assert_eq!(stored.payload, json!({"ref": "anilist:154587"}));
    assert_eq!(stored.decoded_payload().unwrap(), payload());
    assert_eq!(
        scratch.store.overrides.get("Anime/Frieren").await.unwrap(),
        Some(stored)
    );
    assert_eq!(scratch.store.overrides.list().await.unwrap().len(), 1);
}

#[tokio::test]
async fn putting_the_same_key_replaces_the_rule() {
    let scratch = scratch().await;
    scratch
        .store
        .overrides
        .put("Anime/Frieren", &payload(), test_helpers::instant(10))
        .await
        .unwrap();
    let replaced = scratch
        .store
        .overrides
        .put(
            "Anime/Frieren",
            &ignore_payload(),
            test_helpers::instant(20),
        )
        .await
        .unwrap();

    assert_eq!(replaced.updated_at, test_helpers::instant(20));
    assert!(replaced.decoded_payload().unwrap().ignore);
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "override")
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn rules_are_listed_and_deleted_by_key() {
    let scratch = scratch().await;
    for key in ["Anime/Zeta", "Anime/Alpha"] {
        scratch
            .store
            .overrides
            .put(key, &ignore_payload(), test_helpers::instant(10))
            .await
            .unwrap();
    }

    let keys: Vec<String> = scratch
        .store
        .overrides
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|record| record.key)
        .collect();
    assert_eq!(keys, ["Anime/Alpha", "Anime/Zeta"]);
    assert!(scratch.store.overrides.delete("Anime/Alpha").await.unwrap());
    assert!(!scratch.store.overrides.delete("Anime/Alpha").await.unwrap());
    assert_eq!(scratch.store.overrides.list().await.unwrap().len(), 1);
}

#[tokio::test]
async fn put_many_writes_every_rule() {
    let scratch = scratch().await;
    let written = scratch
        .store
        .overrides
        .put_many(
            &[
                ("Anime/Alpha".to_owned(), ignore_payload()),
                ("Anime/Beta".to_owned(), keep_payload()),
            ],
            test_helpers::instant(10),
        )
        .await
        .unwrap();

    assert_eq!(written, 2);
    assert_eq!(scratch.store.overrides.list().await.unwrap().len(), 2);
}

#[tokio::test]
async fn put_many_writes_nothing_when_one_rule_is_invalid() {
    let scratch = scratch().await;
    let error = scratch
        .store
        .overrides
        .put_many(
            &[
                ("Anime/Alpha".to_owned(), ignore_payload()),
                ("Anime/Beta".to_owned(), OverridePayload::default()),
            ],
            test_helpers::instant(10),
        )
        .await
        .unwrap_err();

    assert!(
        matches!(error, StoreError::InvalidOverride { .. }),
        "{error:?}"
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "override")
            .await
            .unwrap(),
        0
    );
}

mod resolution;

#[tokio::test]
async fn put_rejects_an_empty_key_a_bad_glob_and_a_bad_payload() {
    let scratch = scratch().await;
    for (key, payload) in [
        ("", ignore_payload()),
        ("Anime/*[", ignore_payload()),
        ("Anime/Frieren", OverridePayload::default()),
        (
            "Anime/Frieren",
            OverridePayload {
                ignore: true,
                keep: true,
                ..OverridePayload::default()
            },
        ),
        (
            "Anime/Frieren",
            OverridePayload {
                ignore: true,
                prefer: true,
                ..OverridePayload::default()
            },
        ),
        (
            "Anime/Frieren",
            OverridePayload {
                season: Some(-1),
                ..OverridePayload::default()
            },
        ),
        (
            "Anime/Frieren",
            OverridePayload {
                reference: Some("anilist:154587".parse().expect("a provider ref")),
                kind: Some(MediaKind::Movie),
                ..OverridePayload::default()
            },
        ),
        (
            "Anime/Frieren",
            OverridePayload {
                files: BTreeMap::from([(String::new(), EpisodeKey::new(1, 1))]),
                ..OverridePayload::default()
            },
        ),
        (
            "Anime/Frieren",
            OverridePayload {
                sidecars: BTreeMap::from([("sub.ass".to_owned(), String::new())]),
                ..OverridePayload::default()
            },
        ),
    ] {
        let error = scratch
            .store
            .overrides
            .put(key, &payload, test_helpers::instant(10))
            .await
            .expect_err(&format!("{key:?} {payload:?} was stored"));
        assert!(
            matches!(error, StoreError::InvalidOverride { .. }),
            "{error:?}"
        );
    }
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "override")
            .await
            .unwrap(),
        0
    );
}

#[test]
fn a_payload_with_an_unknown_field_is_rejected() {
    let error = OverridePayload::from_json(&json!({"ignore": true, "typo": 1}))
        .expect_err("unknown fields are rejected");
    assert!(error.to_string().contains("unknown field"), "{error}");
}

#[tokio::test]
async fn apply_writes_the_override_match_and_state_together() {
    let scratch = scratch().await;
    seeded_release(&scratch.store, 10, "Anime/Frieren").await;
    let decision = decision(10);

    let stored = scratch
        .store
        .overrides
        .apply(
            "Anime/Frieren",
            &payload(),
            &[(decision.clone(), ReleaseState::Matched)],
            test_helpers::instant(10),
        )
        .await
        .unwrap();

    assert_eq!(stored.key, "Anime/Frieren");
    assert_eq!(
        scratch.store.matches.get(10).await.unwrap(),
        Some(decision),
        "the pin is visible without waiting for a rescan"
    );
    assert_eq!(
        scratch.store.releases.get(10).await.unwrap().unwrap().state,
        ReleaseState::Matched
    );
}

#[tokio::test]
async fn apply_rejects_a_missing_release_and_writes_nothing() {
    let scratch = scratch().await;
    let error = scratch
        .store
        .overrides
        .apply(
            "Anime/Frieren",
            &payload(),
            &[(decision(99), ReleaseState::Matched)],
            test_helpers::instant(10),
        )
        .await
        .unwrap_err();

    assert!(
        matches!(error, StoreError::MissingRelease { id: 99 }),
        "{error:?}"
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "override")
            .await
            .unwrap(),
        0,
        "the override is part of the rolled-back transaction"
    );
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "match")
            .await
            .unwrap(),
        0
    );
}

fn decision(release_id: i64) -> MatchRecord {
    MatchRecord {
        release_id,
        provider: "anilist".to_owned(),
        provider_id: "154587".to_owned(),
        kind: MediaKind::Anime,
        season: None,
        episode_offset: 0,
        score: None,
        method: MatchMethod::Override,
        candidates: json!([]),
        decided_at: test_helpers::instant(10),
    }
}

async fn seeded_release(store: &bakalibrary_store::Store, id: i64, rel_path: &str) {
    test_helpers::seed_source_root(store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(
        store,
        &ReleaseRecord {
            id,
            root_id: 1,
            rel_path: rel_path.to_owned(),
            state: ReleaseState::Review,
            parsed: json!({}),
            last_scan_at: test_helpers::instant(1),
        },
    )
    .await
    .unwrap();
}
