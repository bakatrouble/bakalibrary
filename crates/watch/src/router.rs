//! What one debounced event means for the dirty queue.
//!
//! [`Router`] is the pure part of the watcher: it maps paths to release keys,
//! recognises rename pairs and new folders, and turns a rescan flag into a
//! full rescan request. The daemon applies the signals to the queue and the
//! store, so the rules here are testable without a live inotify stream.

use std::fs;
use std::path::{Path, PathBuf};

use bakalibrary_engine::queue::ReleaseKey;
use notify::event::{AccessKind, AccessMode, CreateKind, ModifyKind, RenameMode};
use notify::{Event, EventKind};

use crate::error::WatchError;
use crate::mapping::Mapper;

/// Why a full rescan was requested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RescanReason {
    /// The process started, so the store may be behind the tree.
    Startup,
    /// The kernel queue overflowed or the backend reported missed events.
    Overflow,
    /// The debouncer reported an error.
    Error,
    /// The safety-net timer fired.
    Periodic,
}

impl RescanReason {
    /// The payload and log text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Overflow => "overflow",
            Self::Error => "error",
            Self::Periodic => "periodic",
        }
    }
}

/// One change the daemon has to apply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    /// A release changed. `finished` means a close-after-write was seen, so
    /// the release is due at the next tick.
    Dirty {
        /// The release that changed.
        key: ReleaseKey,
        /// Whether the writer closed the file after its last write.
        finished: bool,
    },
    /// A path was renamed. `carry` means the release row and its match should
    /// follow by inode instead of being recreated.
    Renamed {
        /// The old release.
        from: ReleaseKey,
        /// The new release.
        to: ReleaseKey,
        /// Whether the release identity moves with the path.
        carry: bool,
    },
    /// A folder was created. It gets its watch and the release is rescanned,
    /// because files written in the same instant as `mkdir` arrive before the
    /// watch exists.
    NewDirectory {
        /// The new folder.
        path: PathBuf,
        /// The release it belongs to.
        key: ReleaseKey,
    },
    /// Every root has to be compared with the store.
    Rescan(RescanReason),
}

/// Maps notify events to [`Signal`]s.
#[derive(Clone, Debug)]
pub struct Router {
    mapper: Mapper,
}

impl Router {
    /// A router over these roots.
    #[must_use]
    pub fn new(mapper: Mapper) -> Self {
        Self { mapper }
    }

    /// The mapper, for the daemon's startup rescan and rename check.
    #[must_use]
    pub const fn mapper(&self) -> &Mapper {
        &self.mapper
    }

    /// The signals one debounced event produces.
    ///
    /// # Errors
    ///
    /// A path cannot be mapped, because its root or a root-level entry cannot
    /// be read.
    pub fn signals(&self, event: &Event) -> Result<Vec<Signal>, WatchError> {
        let mut signals = Vec::new();
        if event.need_rescan() {
            signals.push(Signal::Rescan(RescanReason::Overflow));
            return Ok(signals);
        }
        match &event.kind {
            EventKind::Access(AccessKind::Close(AccessMode::Write)) => {
                self.dirty(&event.paths, true, &mut signals)?;
            }
            // Open and close-for-read events carry no content change and are
            // filtered out by the watcher config; an unknown access kind is
            // not worth a scan either, and a bare `Other` carries no paths.
            EventKind::Access(_) | EventKind::Other => {}
            EventKind::Modify(ModifyKind::Name(mode)) => {
                self.rename(&event.paths, *mode, &mut signals)?;
            }
            EventKind::Create(CreateKind::Folder) => {
                self.new_folders(&event.paths, &mut signals)?;
            }
            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) | EventKind::Any => {
                self.dirty(&event.paths, false, &mut signals)?;
            }
        }
        Ok(signals)
    }

    fn dirty(
        &self,
        paths: &[PathBuf],
        finished: bool,
        signals: &mut Vec<Signal>,
    ) -> Result<(), WatchError> {
        for path in paths {
            if let Some(key) = self.mapper.key(path)? {
                signals.push(Signal::Dirty { key, finished });
            }
        }
        Ok(())
    }

    fn new_folders(&self, paths: &[PathBuf], signals: &mut Vec<Signal>) -> Result<(), WatchError> {
        for path in paths {
            if let Some(key) = self.mapper.key(path)? {
                signals.push(Signal::NewDirectory {
                    path: path.clone(),
                    key,
                });
            }
        }
        Ok(())
    }

    fn rename(
        &self,
        paths: &[PathBuf],
        mode: RenameMode,
        signals: &mut Vec<Signal>,
    ) -> Result<(), WatchError> {
        if matches!(mode, RenameMode::Both | RenameMode::Any)
            && let Some((from_path, to_path)) = paths.split_first()
            && let Some(to_path) = to_path.last()
        {
            let from = self.mapper.key(from_path)?;
            let to = self.mapper.key(to_path)?;
            Self::renamed(from, to, from_path, to_path, signals);
            return Ok(());
        }
        // A half of a rename whose pair was not delivered: mark whatever the
        // path still maps to. The rescan after the settle window sorts out
        // which release is gone and which is new.
        self.dirty(paths, false, signals)
    }

    fn renamed(
        from: Option<ReleaseKey>,
        to: Option<ReleaseKey>,
        from_path: &Path,
        to_path: &Path,
        signals: &mut Vec<Signal>,
    ) {
        match (from, to) {
            (Some(from), Some(to)) if from != to => {
                let carry = from.root_id == to.root_id && is_folder_move(from_path, to_path);
                signals.push(Signal::Renamed { from, to, carry });
            }
            (Some(key), _) | (None, Some(key)) => {
                signals.push(Signal::Dirty {
                    key,
                    finished: false,
                });
            }
            (None, None) => {}
        }
    }
}

/// True when the pair names a folder that moved, rather than a file inside a
/// release. The target exists after the rename; the source is already gone.
fn is_folder_move(from: &Path, to: &Path) -> bool {
    let is_folder =
        |path: &Path| fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir());
    is_folder(to) || is_folder(from)
}
