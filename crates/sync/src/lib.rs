//! Reconcile the desired tree with the manifest and the disk.
//!
//! The layout stage returns [`DesiredEntry`](bakalibrary_schema::DesiredEntry)
//! values for each release; this crate diffs the union of them against the
//! `manifest` table and the files on disk and writes the difference (PLAN
//! section 5.7):
//!
//! * [`Plan::build`] turns the desired entries into create, retarget and
//!   remove operations. A path the manifest does not record is never
//!   overwritten, a row whose file no longer matches its recorded target or
//!   hash is never deleted, and a row that belongs to a release this run did
//!   not plan is left alone. Those cases become [`Conflict`]s in the plan.
//! * [`apply`] executes the plan. A symlink is written under a temporary name
//!   and renamed into place; an NFO or artwork file goes through
//!   `tempfile::NamedTempFile::persist`; each write updates its manifest row.
//!   Empty owned folders are pruned by the removal operations, deepest first.
//! * [`Plan::render`] is the dry run: the same operations, printed, with no
//!   write to the output root. `Plan::build` still downloads artwork, because
//!   the hash is what decides between "unchanged" and "retarget".
//!
//! The reconcile unit is the whole library, not one release. A release whose
//! rows must not be touched is absent from the `planned` set and is never
//! removed; shared folders and `tvshow.nfo` files therefore survive as long
//! as any planned release wants them, regardless of run order.

pub mod apply;
mod entry;
mod error;
pub mod plan;

pub use apply::{Applied, apply};
pub use entry::{ArtworkSource, content_hash};
pub use error::SyncError;
pub use plan::{Action, Conflict, ConflictReason, Contribution, Operation, Plan};
