//! One module per repo. A repo holds the inner handles it needs and exposes
//! inherent methods; callers take the concrete type.
//!
//! `MetaRepo` is the first repo: the provider metadata cache that the
//! providers crate reads before it asks AniList again.

pub mod meta;

pub use meta::MetaRepo;
