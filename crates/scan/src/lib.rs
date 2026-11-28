//! Walk a source root, classify its files, apply the ignore globs and snapshot
//! size, mtime and inode.
//!
//! A source root holds **releases**. Every top-level folder is one release,
//! and every loose video at the root is one release together with the loose
//! sidecars that share its stem. [`Scanner::scan`] returns the whole root for
//! the startup scan; [`Scanner::scan_release`] returns one release for the
//! dirty-release queue, and [`Scanner::release_path`] maps an event path to
//! the release it changes.
//!
//! Classification is pure ([`classify`]): the only I/O here is reading the
//! tree and its metadata. Folder classes are the folder-path facts that the
//! sidecar stage needs (extras, specials, sidecar folders); the stored role
//! comes from [`bakalibrary_schema::FileRole`].

pub mod classify;
pub mod error;
pub mod ignore;
pub mod release;
pub mod scan;
pub mod snapshot;

pub use classify::FolderClass;
pub use error::ScanError;
pub use ignore::{DEFAULT_IGNORE_GLOBS, IgnoreGlobs};
pub use release::{Release, ReleaseKind, ScannedFile, SourceScan};
pub use scan::Scanner;
pub use snapshot::Snapshot;
