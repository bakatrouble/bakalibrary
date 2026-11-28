//! One module per repo. A repo holds the inner handles it needs and exposes
//! inherent methods; callers take the concrete type.
//!
//! `MetaRepo` is the provider metadata cache, `ReleaseRepo` reads releases and
//! moves their pipeline state, `MatchRepo` stores match decisions and reads
//! the review queue, `OverrideRepo` stores the user's rules, `ManifestRepo`
//! records the owned output paths, `SourceRootRepo` resolves a release's
//! root, and `TrashRepo` records the cleanup trash.

pub mod event;
pub mod file;
pub mod manifest;
pub mod match_repo;
pub mod meta;
pub mod override_repo;
pub mod release;
pub mod source_root;
pub mod trash;

pub use event::EventRepo;
pub use file::FileRepo;
pub use manifest::ManifestRepo;
pub use match_repo::MatchRepo;
pub use meta::MetaRepo;
pub use override_repo::OverrideRepo;
pub use release::ReleaseRepo;
pub use source_root::SourceRootRepo;
pub use trash::TrashRepo;
