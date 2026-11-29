//! The actions a person triggers from the API: pin a reference, write an
//! override, rescan one release, preview the library or apply it.
//!
//! Every action records the forward-auth user name the reverse proxy passed
//! in the activity log. The header is never used for authorization; the API
//! only hands the name down, and a missing header is stored as no actor.
//!
//! The rules live here rather than in the API so the transport stays a thin
//! translation layer: an override always beats automatic matching, a pin
//! writes the rule and its match row in one transaction, and a rescan runs
//! the same pipeline the watcher feeds. [`overrides`] holds the pin and
//! override writes, since both touch the override store and the match rows
//! the same way.

mod cleanup;
mod overrides;
mod rematch;
mod trash;

use std::sync::Arc;

use bakalibrary_schema::MediaKind;
use bakalibrary_schema::ProviderRef;
use bakalibrary_store::records::ReleaseRecord;
use serde_json::{Value as Json, json};
use time::OffsetDateTime;

use crate::engine::Engine;
use crate::error::EngineError;
use crate::events::{Event, EventKind};
use crate::pipeline::{Preview, SyncReport};
use crate::queue::ReleaseKey;

/// The optional fields of a pin, as the web UI sends them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PinFields {
    /// The media kind, when the caller sends one.
    pub kind: Option<MediaKind>,
    /// The library season to force.
    pub season: Option<i32>,
    /// Added to every parsed episode number.
    pub offset: Option<i32>,
}

/// What one pin wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinResult {
    /// The provider entry every matching release now links to.
    pub reference: ProviderRef,
    /// How many releases carry the pinned path.
    pub releases: usize,
}

/// Add the actor to an event payload.
///
/// A missing actor adds no key, so the activity log distinguishes a person
/// action from the pipeline's own events.
pub(crate) fn payload(mut value: Json, actor: Option<&str>) -> Json {
    if let Some(actor) = actor
        && let Json::Object(map) = &mut value
    {
        map.insert("actor".to_owned(), Json::String(actor.to_owned()));
    }
    value
}

impl Engine {
    /// Rescan one release now, regardless of the settle window.
    ///
    /// # Errors
    ///
    /// [`EngineError::MissingRelease`] for an unknown id, or any pipeline
    /// error a batch would report.
    pub async fn rescan_by_id(
        &self,
        release_id: i64,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<crate::pipeline::RunReport, EngineError> {
        let release: ReleaseRecord = self
            .store
            .releases
            .get(release_id)
            .await?
            .ok_or(EngineError::MissingRelease { id: release_id })?;
        self.events
            .publish(Event::new(
                EventKind::ReleaseRescan,
                now,
                Some(release_id),
                payload(json!({"rel_path": release.rel_path}), actor),
            ))
            .await?;
        let key = ReleaseKey::new(release.root_id, release.rel_path);
        self.run_keys(std::slice::from_ref(&key), now).await
    }

    /// Link the library and diff it against the manifest without writing.
    ///
    /// # Errors
    ///
    /// A store read, the linking stage or the plan build fails.
    pub async fn preview(&self) -> Result<Arc<Preview>, EngineError> {
        if let Some(cached) = self.previews.cached() {
            return Ok(cached);
        }
        let _worker = self.worker.lock().await;
        // A pass may have finished while this call waited for the worker.
        if let Some(cached) = self.previews.cached() {
            return Ok(cached);
        }
        let generation = self.previews.generation();
        let pipeline = self.pipeline();
        let preview = Arc::new(crate::pipeline::sync::preview(&pipeline).await?);
        self.previews.store(generation, Arc::clone(&preview));
        Ok(preview)
    }

    /// Link the library and apply the reconcile now.
    ///
    /// # Errors
    ///
    /// As [`Engine::preview`], plus a failing write.
    pub async fn apply_now(
        &self,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<SyncReport, EngineError> {
        let _invalidate = self.previews.guard();
        let _worker = self.worker.lock().await;
        let pipeline = self.pipeline();
        crate::pipeline::sync::reconcile(&pipeline, now, actor).await
    }

    /// The borrowed pipeline state one action needs.
    pub(crate) fn pipeline(&self) -> crate::pipeline::Pipeline<'_> {
        crate::pipeline::Pipeline::new(
            &self.store,
            &self.events,
            self.catalog.as_ref(),
            self.artwork.as_ref(),
            &self.config,
        )
    }
}
