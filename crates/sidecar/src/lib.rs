//! Link each sidecar to its video and build the Jellyfin name.
//!
//! The crate applies the association rules of the plan inside one release,
//! then turns each linked file into the name Jellyfin reads:
//! `<target stem>[.<title>].<lang>[.<flags>].<ext>`. Unmatched files become
//! orphans for the UI and are never linked.
//!
//! ```
//! use std::path::Path;
//!
//! let release = bakalibrary_scan::Release {
//!     rel_path: "Show".to_owned(),
//!     kind: bakalibrary_scan::ReleaseKind::Directory,
//!     files: Vec::new(),
//! };
//! let association = bakalibrary_sidecar::associate(
//!     Path::new("/nonexistent"),
//!     &release,
//!     &bakalibrary_sidecar::Options::default(),
//! );
//! assert!(association.links.is_empty());
//! ```

pub mod associate;
mod finalize;
pub mod language;
pub mod name;
mod words;

pub use associate::{Association, Options, Orphan, OrphanReason, Rule, SidecarLink, associate};
pub use name::Flags;
