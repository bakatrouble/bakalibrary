//! SeaORM entities for the SQLite store.
//!
//! The models are crate-private: every other crate uses the records in
//! [`crate::records`], and a row crosses the boundary through the
//! `from_record` / `into_record` methods on each `Model`. The entity tables
//! are named after the data model tables; keyword-named tables (`match`,
//! `override`) map to modules with a `_record` suffix.

pub(crate) mod event;
pub(crate) mod file;
pub(crate) mod manifest;
pub(crate) mod match_record;
pub(crate) mod meta_record;
pub(crate) mod override_record;
pub(crate) mod release;
pub(crate) mod source_root;
pub(crate) mod trash_item;
