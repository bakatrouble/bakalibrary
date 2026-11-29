//! Wire types: exactly the JSON the routes send and receive.
//!
//! The records in `bakalibrary-store` describe rows; these types describe the
//! public contract, so a field can be renamed or a store enum flattened
//! without changing the database. `oas-forge` turns the `@openapi` markers
//! into the committed `src/docs/openapi.yaml`, which the web client is
//! generated from.

mod cleanup;
mod config;
mod events;
mod library;
mod overrides;
mod plan;
mod releases;
mod search;
mod sources;
mod stats;

pub use cleanup::{
    CleanupFileView, CleanupRowView, CleanupView, TrashItemView, TrashRefusalView, TrashRequest,
    TrashRequestItem, TrashView,
};
pub use config::ConfigView;
pub use events::{ActivityQuery, EventView};
pub use library::{LibraryEntryView, LibraryReleaseView, LibraryView};
pub use overrides::{OverrideImport, OverrideImportView, OverrideRule};
pub use plan::{
    ApplyResponse, ConflictView, DuplicateView, OperationView, OrphanView, PlanSummary, PlanView,
    ProblemsView, SkippedView, SyncView,
};
pub use releases::{
    FileView, ManifestView, MatchRequest, MatchView, OverrideClearedView, OverrideRequest,
    OverrideView, ReleaseDetail, ReleaseRunView, ReleaseSummary, RematchRequest, RescanResponse,
    ReviewItemView, ReviewView, RunFailureView,
};
pub use search::{SearchHitView, SearchQuery, SearchView};
pub use sources::SourceRootView;
pub use stats::{BudgetView, StateCount, StatsView};
