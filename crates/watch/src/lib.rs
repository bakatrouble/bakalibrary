//! inotify watches on the source roots, debouncing, rename pairing and the
//! dirty-release queue.
//!
//! [`Daemon::run`] is the daemon's watcher: a recursive `notify` watcher per
//! source root behind `notify-debouncer-full`, which merges bursts, pairs
//! renames and keeps a file-id cache. Event paths become
//! [`bakalibrary_engine::queue::ReleaseKey`]s and go to the engine queue; the
//! engine owns the settle window and the pipeline (PLAN section 5.8).
//!
//! The startup, overflow, error and periodic paths all run a full rescan that
//! compares snapshots with the store, so nothing that happened while the
//! process was down or while the kernel queue overflowed is lost. A folder
//! rename carries the release row, and with it the match, to the new path
//! after checking the stored files by inode and size.

pub mod carry;
pub mod daemon;
pub mod error;
pub mod mapping;
pub mod rescan;
pub mod router;

pub use daemon::{Daemon, Settings};
pub use error::WatchError;
pub use mapping::{Mapper, SourceRoot};
pub use rescan::changed_releases;
pub use router::{RescanReason, Router, Signal};
