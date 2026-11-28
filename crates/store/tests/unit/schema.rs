//! The schema the migration creates, and the connection settings it is meant
//! to run with: WAL, foreign keys, a real file.

use bakalibrary_store::{Store, StoreError, test_helpers};

use crate::support::scratch;

const TABLES: [&str; 9] = [
    "event",
    "file",
    "manifest",
    "match",
    "meta_record",
    "override",
    "release",
    "source_root",
    "trash_item",
];

const INDEXES: [&str; 11] = [
    "idx_event_at",
    "idx_event_release",
    "idx_file_inode_size",
    "idx_file_release_rel_path",
    "idx_file_video",
    "idx_manifest_release",
    "idx_meta_record_refresh_after",
    "idx_release_root_rel_path",
    "idx_release_state",
    "idx_trash_item_purge_after",
    "idx_trash_item_state",
];

#[tokio::test]
async fn connect_creates_a_wal_database_file() {
    let scratch = scratch().await;

    assert!(scratch.db_file.is_file(), "the database file exists");
    assert!(
        scratch.db_file.metadata().unwrap().len() > 0,
        "the database file is not empty"
    );
    assert_eq!(
        test_helpers::journal_mode(&scratch.store).await.unwrap(),
        "wal"
    );
    assert!(
        test_helpers::foreign_keys_enabled(&scratch.store)
            .await
            .unwrap(),
        "foreign keys are enforced"
    );
    assert!(scratch.store.is_healthy().await, "SELECT 1 succeeds");
}

#[tokio::test]
async fn connect_creates_missing_parent_folders() {
    let dir = tempfile::tempdir().unwrap();
    let db_file = dir.path().join("state/nested/bakalibrary.db");

    let store = test_helpers::connect_db_file(&db_file).await.unwrap();

    assert!(db_file.is_file(), "the nested database file exists");
    assert!(store.is_healthy().await);
}

#[tokio::test]
async fn only_sqlite_urls_are_accepted() {
    let err = Store::connect("postgres://user@localhost/bakalibrary")
        .await
        .expect_err("a Postgres URL is refused");
    assert!(matches!(err, StoreError::UnsupportedUrl(_)), "{err:?}");
    assert!(err.to_string().contains("sqlite:"), "{err}");
}

#[tokio::test]
async fn migrations_create_every_planned_table() {
    let scratch = scratch().await;

    let mut tables = test_helpers::table_names(&scratch.store).await.unwrap();
    tables.sort();

    for expected in TABLES {
        assert!(tables.iter().any(|table| table == expected), "{expected}");
    }
    assert_eq!(
        tables.len(),
        TABLES.len() + 1,
        "the nine tables plus seaql_migrations: {tables:?}"
    );
    assert!(tables.iter().any(|table| table == "seaql_migrations"));
    assert_eq!(
        test_helpers::count_rows(&scratch.store, "seaql_migrations")
            .await
            .unwrap(),
        1,
        "the initial migration is recorded once"
    );
}

#[tokio::test]
async fn tables_have_the_planned_columns() {
    let scratch = scratch().await;

    let expected: [(&str, &[&str]); 9] = [
        ("source_root", &["id", "path", "kind_hint"]),
        (
            "release",
            &[
                "id",
                "root_id",
                "rel_path",
                "state",
                "parsed",
                "last_scan_at",
            ],
        ),
        (
            "file",
            &[
                "id",
                "release_id",
                "rel_path",
                "inode",
                "size",
                "mtime",
                "role",
                "parsed",
                "video_id",
                "episode_key",
                "sidecar_name",
            ],
        ),
        (
            "match",
            &[
                "release_id",
                "provider",
                "provider_id",
                "kind",
                "season",
                "episode_offset",
                "score",
                "method",
                "candidates",
                "decided_at",
            ],
        ),
        (
            "meta_record",
            &[
                "provider",
                "provider_id",
                "kind",
                "payload",
                "fetched_at",
                "refresh_after",
            ],
        ),
        (
            "manifest",
            &["path", "entry_kind", "target_or_hash", "release_id"],
        ),
        ("override", &["id", "key", "payload", "updated_at"]),
        ("event", &["id", "at", "kind", "release_id", "payload"]),
        (
            "trash_item",
            &[
                "id",
                "source_root_id",
                "original_rel_path",
                "trash_path",
                "size",
                "file_count",
                "reason",
                "trashed_at",
                "purge_after",
                "state",
            ],
        ),
    ];

    for (table, columns) in expected {
        assert_eq!(
            test_helpers::column_names(&scratch.store, table)
                .await
                .unwrap(),
            columns,
            "columns of {table}"
        );
    }
}

#[tokio::test]
async fn migrations_create_the_lookup_indexes() {
    let scratch = scratch().await;

    let mut indexes = test_helpers::index_names(&scratch.store).await.unwrap();
    indexes.sort();

    assert_eq!(indexes, INDEXES, "named indexes");
}

#[tokio::test]
async fn a_reconnect_keeps_the_data_and_does_not_rerun_migrations() {
    let scratch = scratch().await;
    test_helpers::seed_source_root(
        &scratch.store,
        &bakalibrary_store::records::SourceRootRecord {
            id: 1,
            path: "/data/media/Anime".to_owned(),
            kind_hint: "anime".to_owned(),
        },
    )
    .await
    .unwrap();
    let db_file = scratch.db_file.clone();
    scratch.store.close().await.unwrap();

    let store = test_helpers::connect_db_file(&db_file).await.unwrap();

    assert_eq!(
        test_helpers::count_rows(&store, "seaql_migrations")
            .await
            .unwrap(),
        1,
        "the migration is not applied twice"
    );
    let root = test_helpers::load_source_root(&store, 1).await.unwrap();
    assert_eq!(root.unwrap().path, "/data/media/Anime");
}
