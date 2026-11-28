//! All SQL through SeaORM on SQLite: releases, files, matches, metadata, the
//! manifest, overrides, events and cleanup trash.
//!
//! The crate owns the whole database lifecycle. [`Store::connect`] opens (or
//! creates) the file, turns on WAL and foreign keys, and brings the schema to
//! the migration head; nothing outside this crate runs SQL.
//!
//! * [`records`]: the durable records other crates see (`SourceRootRecord`,
//!   `ReleaseRecord`, `FileRecord`, ...). These are plain data.
//! * [`repos`]: one module per repo. The store keeps the provider metadata
//!   cache, the releases and their files, match decisions, overrides, the
//!   manifest, source roots and the activity log.
//! * [`store`]: the outer [`Store`] handle. It exposes one repo field per
//!   stage and the connection's health.
//! * `sql`: the SeaORM connection, the entities and the migrations. Both the
//!   entities and their row conversions are crate-private, so a `Model` never
//!   reaches another crate.
//! * `test_helpers`: fixtures and schema inspection behind the
//!   `test-helpers` feature, so release builds never carry them.

pub mod error;
pub mod records;
pub mod repos;
mod sql;
pub mod store;

#[cfg(any(test, feature = "test-helpers"))]
#[allow(
    clippy::expect_used,
    reason = "test helpers panic on a broken fixture by design; a missing row or column is a test failure"
)]
pub mod test_helpers;

pub use error::StoreError;
pub use store::Store;
