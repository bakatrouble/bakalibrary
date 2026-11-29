//! Own the dirty-release queue, run the pipeline stages and publish domain
//! events.
//!
//! [`Engine`] is the daemon's one handle: the watcher marks releases dirty on
//! [`Engine::queue`], a worker calls [`Engine::run_due`] after the settle
//! window, and the API subscribes to [`Engine::events`]. One pass scans,
//! parses, associates sidecars and matches a release, then relinks the library
//! and reconciles it against the manifest (PLAN sections 3, 5.7 and 5.8).
//!
//! The linking stage itself is [`link::link_library`]: it turns every matched
//! release into the desired output entries, ranks duplicates and returns the
//! global fallback-font folder. The pipeline calls it after each batch,
//! because duplicate ranking and shared show documents make the sync unit the
//! library rather than one release.

pub mod actions;
pub mod cleanup;
pub mod engine;
pub mod error;
pub mod events;
pub mod link;
pub mod pipeline;
pub mod preview_cache;
pub mod queue;

pub use actions::{PinFields, PinResult};
pub use cleanup::{
    CleanupError, CleanupFile, CleanupKind, CleanupList, CleanupRefusal, CleanupRoleCount,
    CleanupRow, CleanupSettings, TrashOutcome, TrashRequest,
};
pub use engine::Engine;
pub use error::EngineError;
pub use events::{Event, EventKind, Events};
pub use pipeline::{
    Catalog, CatalogError, PipelineConfig, Preview, ProviderBudget, ProviderCatalog,
    ReleaseFailure, ReleaseReport, RunReport, SyncReport,
};
pub use queue::{DirtyQueue, DirtyRelease, Queue, ReleaseKey};
