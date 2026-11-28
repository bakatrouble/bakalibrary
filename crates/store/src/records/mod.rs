//! Durable records other crates see.
//!
//! One module per table holds its record; the state, method, manifest-kind
//! and cleanup enums are in [`state`]. SeaORM models never leave the crate:
//! every row crosses this boundary through [`crate::sql`]'s entity methods,
//! and callers store and read these records.

pub mod event;
pub mod file;
pub mod manifest;
pub mod match_record;
pub mod meta_record;
pub mod override_record;
pub mod release;
pub mod review_item;
pub mod source_root;
pub mod state;
pub mod trash_item;

pub use event::EventRecord;
pub use file::{FileRecord, FileScan};
pub use manifest::ManifestEntry;
pub use match_record::MatchRecord;
pub use meta_record::MetaRecord;
pub use override_record::{OverridePayload, OverrideRecord};
pub use release::ReleaseRecord;
pub use review_item::ReviewItem;
pub use source_root::SourceRootRecord;
pub use state::{CleanupReason, ManifestEntryKind, MatchMethod, ReleaseState, TrashState};
pub use trash_item::TrashItemRecord;
