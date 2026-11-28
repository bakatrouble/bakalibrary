//! One module per repo. A repo holds the inner handles it needs and exposes
//! inherent methods; callers take the concrete type.
//!
//! `MetaRepo` is the provider metadata cache, `ReleaseRepo` reads releases and
//! moves their pipeline state, `MatchRepo` stores match decisions and reads
//! the review queue, and `OverrideRepo` stores the user's rules.

pub mod match_repo;
pub mod meta;
pub mod override_repo;
pub mod release;

pub use match_repo::MatchRepo;
pub use meta::MetaRepo;
pub use override_repo::OverrideRepo;
pub use release::ReleaseRepo;
