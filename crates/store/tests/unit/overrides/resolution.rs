//! Rule resolution: an exact key beats every glob, and the longest glob
//! beats a shorter one.

use bakalibrary_store::test_helpers;

use crate::support::scratch;

use super::{ignore_payload, keep_payload, payload};

#[tokio::test]
async fn an_exact_key_beats_every_glob() {
    let scratch = scratch().await;
    for (key, payload) in [
        ("Anime/*", ignore_payload()),
        ("Anime/Show*", keep_payload()),
        ("Anime/Show S01", payload()),
    ] {
        scratch
            .store
            .overrides
            .put(key, &payload, test_helpers::instant(10))
            .await
            .unwrap();
    }

    let resolved = scratch
        .store
        .overrides
        .resolve("Anime/Show S01")
        .await
        .unwrap()
        .expect("the exact rule");
    assert_eq!(resolved.key, "Anime/Show S01");
}

#[tokio::test]
async fn the_longest_matching_glob_wins() {
    let scratch = scratch().await;
    for (key, payload) in [
        ("Anime/*", ignore_payload()),
        ("Anime/Show*", keep_payload()),
    ] {
        scratch
            .store
            .overrides
            .put(key, &payload, test_helpers::instant(10))
            .await
            .unwrap();
    }

    let resolved = scratch
        .store
        .overrides
        .resolve("Anime/Show S02")
        .await
        .unwrap()
        .expect("a glob");
    assert_eq!(resolved.key, "Anime/Show*");
    assert!(resolved.decoded_payload().unwrap().keep);
}

#[tokio::test]
async fn equal_length_globs_are_broken_by_key_order() {
    let scratch = scratch().await;
    for (key, payload) in [
        ("Anime/Show?", keep_payload()),
        ("Anime/Show*", ignore_payload()),
    ] {
        scratch
            .store
            .overrides
            .put(key, &payload, test_helpers::instant(10))
            .await
            .unwrap();
    }

    let resolved = scratch
        .store
        .overrides
        .resolve("Anime/Show1")
        .await
        .unwrap()
        .expect("a glob");
    assert_eq!(resolved.key, "Anime/Show*");
}

#[tokio::test]
async fn a_bracketed_folder_is_a_literal_key() {
    let scratch = scratch().await;
    scratch
        .store
        .overrides
        .put(
            "[VCB-Studio] Paprika",
            &payload(),
            test_helpers::instant(10),
        )
        .await
        .unwrap();

    assert!(
        scratch
            .store
            .overrides
            .resolve("[VCB-Studio] Paprika")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        scratch
            .store
            .overrides
            .resolve("V Paprika")
            .await
            .unwrap()
            .is_none(),
        "brackets without * or ? are not a character class"
    );
}

#[tokio::test]
async fn a_double_star_crosses_folders() {
    let scratch = scratch().await;
    scratch
        .store
        .overrides
        .put("Anime/**/S02", &payload(), test_helpers::instant(10))
        .await
        .unwrap();

    assert!(
        scratch
            .store
            .overrides
            .resolve("Anime/Show/S02")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        scratch
            .store
            .overrides
            .resolve("Anime/Show/S02/Extra")
            .await
            .unwrap()
            .is_none()
    );
}
