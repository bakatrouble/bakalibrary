//! The TOML copy of the rules: export, import and their validation.

use std::path::Path;

use bakalibrary::overrides::{OverridesError, export, import};
use bakalibrary_store::records::{OverridePayload, OverrideRecord};
use bakalibrary_store::test_helpers;

use crate::support::{scratch as scratch_dir, store};

use super::{at, full_payload};

#[tokio::test]
async fn export_and_import_round_trip_every_field() {
    let scratch = store().await;
    let records = [
        OverrideRecord {
            id: 1,
            key: "Anime/Alpha".to_owned(),
            payload: OverridePayload {
                ignore: true,
                ..OverridePayload::default()
            }
            .to_json()
            .unwrap(),
            updated_at: at(10),
        },
        OverrideRecord {
            id: 2,
            key: "Anime/Beta*".to_owned(),
            payload: full_payload().to_json().unwrap(),
            updated_at: at(11),
        },
    ];
    for record in &records {
        test_helpers::seed_override(&scratch.store, record)
            .await
            .unwrap();
    }
    let folder = scratch_dir();
    let path = folder.path.join("overrides.toml");

    let exported = export(&scratch.store, &path).await.unwrap();
    assert_eq!(exported, 2);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# bakalibrary overrides."), "{text}");
    assert!(text.contains("key = \"Anime/Alpha\""), "{text}");
    assert!(text.contains("ignore = true"), "{text}");
    assert!(text.contains("prefer = true"), "{text}");
    assert!(text.contains("ref = \"anilist:154587\""), "{text}");
    assert!(
        text.contains("\"Anime/Frieren/Frieren - 01.mkv\" = \"s02e01\""),
        "{text}"
    );

    let imported_store = store().await;
    let imported = import(&imported_store.store, &path, at(40)).await.unwrap();
    assert_eq!(imported, 2);
    let loaded = imported_store.store.overrides.list().await.unwrap();
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded[0].key, "Anime/Alpha");
    assert_eq!(
        loaded[0].decoded_payload().unwrap(),
        records[0].decoded_payload().unwrap()
    );
    assert_eq!(loaded[1].key, "Anime/Beta*");
    assert_eq!(
        loaded[1].decoded_payload().unwrap(),
        records[1].decoded_payload().unwrap()
    );
}

#[tokio::test]
async fn import_merges_and_keeps_rules_the_file_omits() {
    let scratch = store().await;
    scratch
        .store
        .overrides
        .put(
            "Anime/Keep",
            &OverridePayload {
                keep: true,
                ..OverridePayload::default()
            },
            at(10),
        )
        .await
        .unwrap();
    scratch
        .store
        .overrides
        .put(
            "Anime/Changed",
            &OverridePayload {
                keep: true,
                ..OverridePayload::default()
            },
            at(10),
        )
        .await
        .unwrap();
    let folder = scratch_dir();
    let path = folder.path.join("import.toml");
    std::fs::write(
        &path,
        "[[override]]\nkey = \"Anime/New\"\nignore = true\n\n\
         [[override]]\nkey = \"Anime/Changed\"\nref = \"tmdb-movie:603\"\n",
    )
    .unwrap();

    let count = import(&scratch.store, &path, at(40)).await.unwrap();

    assert_eq!(count, 2);
    let keys: Vec<String> = scratch
        .store
        .overrides
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|record| record.key)
        .collect();
    assert_eq!(keys, ["Anime/Changed", "Anime/Keep", "Anime/New"]);
    let changed = scratch
        .store
        .overrides
        .get("Anime/Changed")
        .await
        .unwrap()
        .unwrap()
        .decoded_payload()
        .unwrap();
    assert_eq!(changed.reference, Some("tmdb-movie:603".parse().unwrap()));
    assert!(!changed.keep, "the file replaces the whole rule");
}

#[tokio::test]
async fn import_rejects_a_duplicate_key_and_writes_nothing() {
    let scratch = store().await;
    let folder = scratch_dir();
    let path = folder.path.join("duplicate.toml");
    std::fs::write(
        &path,
        "[[override]]\nkey = \"Anime/A\"\nignore = true\n\n\
         [[override]]\nkey = \"Anime/A\"\nkeep = true\n",
    )
    .unwrap();

    let error = import(&scratch.store, &path, at(40)).await.unwrap_err();

    assert!(
        matches!(error, OverridesError::DuplicateKey(ref key) if key == "Anime/A"),
        "{error:?}"
    );
    assert_eq!(scratch.store.overrides.list().await.unwrap().len(), 0);
}

#[tokio::test]
async fn import_rejects_an_unknown_field_a_bad_key_and_a_bad_rule() {
    for (name, body, expected) in [
        (
            "unknown",
            "[[override]]\nkey = \"Anime/A\"\nignore = true\ntypo = 1\n",
            "unknown field",
        ),
        (
            "episode",
            "[[override]]\nkey = \"Anime/A\"\n\n[override.files]\n\"a.mkv\" = \"1x02\"\n",
            "not an episode key",
        ),
        (
            "empty",
            "[[override]]\nkey = \"Anime/A\"\n",
            "sets no field",
        ),
    ] {
        let scratch = store().await;
        let folder = scratch_dir();
        let path = folder.path.join(format!("{name}.toml"));
        std::fs::write(&path, body).unwrap();

        let error = import(&scratch.store, &path, at(40)).await.unwrap_err();

        assert!(error.to_string().contains(expected), "{name}: {error}");
        assert_eq!(scratch.store.overrides.list().await.unwrap().len(), 0);
    }
}

#[tokio::test]
async fn import_of_a_missing_file_reports_the_path() {
    let scratch = store().await;
    let error = import(
        &scratch.store,
        Path::new("/nonexistent/overrides.toml"),
        at(40),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, OverridesError::Read { .. }), "{error:?}");
}

#[tokio::test]
async fn an_export_of_no_rules_imports_back_as_no_rules() {
    let scratch = store().await;
    let folder = scratch_dir();
    let path = folder.path.join("empty.toml");

    assert_eq!(export(&scratch.store, &path).await.unwrap(), 0);
    let imported = store().await;
    assert_eq!(import(&imported.store, &path, at(40)).await.unwrap(), 0);
    assert_eq!(imported.store.overrides.list().await.unwrap().len(), 0);
}
