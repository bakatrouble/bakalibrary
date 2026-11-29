//! The cached preview of the library, and the generation that keeps it honest.
//!
//! Linking and planning read every matched release and every artwork URL, so
//! a preview costs seconds even on a settled library. The Plan and Problems
//! pages both ask for one on every load. The result is cached until the next
//! write through the engine. Every engine action that writes takes an
//! [`Invalidation`] guard, which bumps the generation when the action ends,
//! whether it succeeded or not.
//!
//! A preview records the generation it started under and is stored only if
//! that generation still holds when it finishes, so a write that lands while
//! a preview is being built cannot leave the old result in the cache.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::pipeline::Preview;

/// The shared slot: a preview and the generation it was built under.
#[derive(Default)]
pub(crate) struct PreviewCache {
    generation: AtomicU64,
    slot: Mutex<Option<(u64, Arc<Preview>)>>,
}

impl PreviewCache {
    /// The cached preview, when it is still current.
    pub(crate) fn cached(&self) -> Option<Arc<Preview>> {
        let current = self.generation.load(Ordering::Acquire);
        let slot = self
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match slot.as_ref() {
            Some((generation, preview)) if *generation == current => Some(preview.clone()),
            _ => None,
        }
    }

    /// The generation a new preview starts under.
    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Store `preview` if nothing was written since `generation`.
    pub(crate) fn store(&self, generation: u64, preview: Arc<Preview>) {
        if self.generation.load(Ordering::Acquire) != generation {
            return;
        }
        let mut slot = self
            .slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some((generation, preview));
    }

    /// Mark the cached preview stale. Called when a write ends.
    pub(crate) fn invalidate(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    /// A guard that invalidates the cache when dropped.
    pub(crate) fn guard(&self) -> Invalidation<'_> {
        Invalidation(self)
    }
}

/// Invalidates the preview when the write it guards ends, on any path.
pub(crate) struct Invalidation<'a>(&'a PreviewCache);

impl Drop for Invalidation<'_> {
    fn drop(&mut self) {
        self.0.invalidate();
    }
}
