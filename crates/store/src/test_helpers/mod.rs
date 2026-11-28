//! Fixtures and schema inspection for the store's tests.
//!
//! Production code never calls this module: it is gated on the
//! `test-helpers` feature (enabled by the crate's dev-dependency) and is
//! absent from release builds. Tests use a real SQLite file in a temporary
//! folder, never an in-memory stand-in, so the connection options, WAL and
//! foreign keys under test are the production ones.

mod fixtures;
mod inspect;

pub use fixtures::{
    delete_file, delete_release, delete_source_root, load_event, load_file, load_manifest_entry,
    load_match, load_meta_record, load_override, load_release, load_source_root, load_trash_item,
    seed_event, seed_file, seed_manifest_entry, seed_match, seed_meta_record, seed_override,
    seed_release, seed_source_root, seed_trash_item,
};
pub use inspect::{
    column_names, connect_db_file, count_rows, foreign_keys_enabled, index_names, instant,
    journal_mode, sqlite_url, table_names,
};
