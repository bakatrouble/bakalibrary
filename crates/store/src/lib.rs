//! All SQL through SeaORM on SQLite: releases, files, matches, metadata, the
//! manifest, overrides, events and cleanup trash.
//!
//! The crate owns the whole database lifecycle. [`Store::connect`] opens (or
//! creates) the file, turns on WAL and foreign keys, and brings the schema to
//! the migration head; nothing outside this crate runs SQL.
//!
//! * [`records`]: the durable records other crates see (`SourceRootRecord`,
//!   `ReleaseRecord`, `FileRecord`, ...). These are plain data.
//! * [`store`]: the outer [`Store`] handle. Repos join it as fields as their
//!   crates land; for now it exposes the connection's health and closes the
//!   pool.
//! * `sql`: the SeaORM connection, the entities and the migrations. Both the
//!   entities and their row conversions are crate-private, so a `Model` never
//!   reaches another crate.
//! * `test_helpers`: fixtures and schema inspection behind the
//!   `test-helpers` feature, so release builds never carry them.

pub mod error;
pub mod records;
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
