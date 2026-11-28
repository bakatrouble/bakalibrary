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
//! the same pipeline the watcher feeds.

use bakalibrary_schema::{MediaKind, ProviderKind, ProviderRef};
use bakalibrary_store::records::{
    MatchMethod, MatchRecord, OverridePayload, OverrideRecord, ReleaseRecord, ReleaseState,
};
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
    /// Pin one release id to a provider reference.
    ///
    /// The override key is the release path, so every release with that path
    /// (under another source root) is pinned as well, which is the scope the
    /// stored rule has. The rule, the match rows and the release states are
    /// written in one transaction.
    ///
    /// # Errors
    ///
    /// [`EngineError::MissingRelease`] for an unknown id, a kind that
    /// disagrees with the reference, or a store failure.
    pub async fn pin_release(
        &self,
        release_id: i64,
        reference: ProviderRef,
        fields: PinFields,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<PinResult, EngineError> {
        if fields.kind.is_some_and(|kind| kind != reference.kind()) {
            return Err(EngineError::InvalidAction {
                reason: "the kind disagrees with the provider reference".to_owned(),
            });
        }
        let release = self
            .store
            .releases
            .get(release_id)
            .await?
            .ok_or(EngineError::MissingRelease { id: release_id })?;
        let targets = self
            .store
            .releases
            .find_by_rel_path(&release.rel_path)
            .await?;
        let mut payload = OverridePayload {
            reference: Some(reference),
            kind: Some(fields.kind.unwrap_or_else(|| reference.kind())),
            season: fields.season,
            offset: fields.offset,
            ..OverridePayload::default()
        };
        // A pin replaces the exact rule, which shadows any glob that applied
        // before. Keep the per-file keys, sidecar moves and the import
        // preferences the person set; only the match fields are the pin's.
        if let Some(existing) = self.store.overrides.resolve(&release.rel_path).await? {
            let existing = existing
                .decoded_payload()
                .map_err(|error| EngineError::Override {
                    release: release.rel_path.clone(),
                    reason: error.to_string(),
                })?;
            payload.files = existing.files;
            payload.sidecars = existing.sidecars;
            payload.prefer = existing.prefer;
            payload.keep = existing.keep;
        }
        let decisions: Vec<(MatchRecord, ReleaseState)> = targets
            .iter()
            .map(|target| {
                let record = MatchRecord {
                    release_id: target.id,
                    provider: provider_name(reference).to_owned(),
                    provider_id: reference.id.to_string(),
                    kind: reference.kind(),
                    season: fields.season,
                    episode_offset: fields.offset.unwrap_or(0),
                    score: None,
                    method: MatchMethod::Override,
                    candidates: json!([]),
                    decided_at: now,
                };
                (record, ReleaseState::Matched)
            })
            .collect();
        self.store
            .overrides
            .apply(&release.rel_path, &payload, &decisions, now)
            .await?;
        self.events
            .publish(Event::new(
                EventKind::ReleaseMatched,
                now,
                Some(release_id),
                payload_of(
                    json!({
                        "ref": reference.to_string(),
                        "season": fields.season,
                        "offset": fields.offset,
                        "method": "override",
                        "releases": targets.len(),
                    }),
                    actor,
                ),
            ))
            .await?;
        Ok(PinResult {
            reference,
            releases: targets.len(),
        })
    }

    /// Write an override rule for one release's path.
    ///
    /// A payload with a reference also writes the match row and marks every
    /// release at the path matched; `ignore` marks them ignored; any other
    /// payload puts them back in `pending` so the next pass recomputes.
    ///
    /// # Errors
    ///
    /// [`EngineError::MissingRelease`], a payload the store rejects, or a
    /// store failure.
    pub async fn write_override(
        &self,
        release_id: i64,
        payload: OverridePayload,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<OverrideRecord, EngineError> {
        let release = self
            .store
            .releases
            .get(release_id)
            .await?
            .ok_or(EngineError::MissingRelease { id: release_id })?;
        let targets = self
            .store
            .releases
            .find_by_rel_path(&release.rel_path)
            .await?;
        let stored = if let Some(reference) = payload.reference {
            let decisions: Vec<(MatchRecord, ReleaseState)> = targets
                .iter()
                .map(|target| {
                    let record = MatchRecord {
                        release_id: target.id,
                        provider: provider_name(reference).to_owned(),
                        provider_id: reference.id.to_string(),
                        kind: payload.kind.unwrap_or_else(|| reference.kind()),
                        season: payload.season,
                        episode_offset: payload.offset.unwrap_or(0),
                        score: None,
                        method: MatchMethod::Override,
                        candidates: json!([]),
                        decided_at: now,
                    };
                    (record, ReleaseState::Matched)
                })
                .collect();
            self.store
                .overrides
                .apply(&release.rel_path, &payload, &decisions, now)
                .await?
        } else {
            let stored = self
                .store
                .overrides
                .put(&release.rel_path, &payload, now)
                .await?;
            let state = if payload.ignore {
                ReleaseState::Ignored
            } else {
                ReleaseState::Pending
            };
            for target in &targets {
                self.store.releases.set_state(target.id, state).await?;
            }
            stored
        };
        self.events
            .publish(Event::new(
                EventKind::OverrideWritten,
                now,
                Some(release_id),
                payload_of(
                    json!({
                        "key": release.rel_path,
                        "payload": stored.payload,
                        "releases": targets.len(),
                    }),
                    actor,
                ),
            ))
            .await?;
        Ok(stored)
    }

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
                payload_of(json!({"rel_path": release.rel_path}), actor),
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
    pub async fn preview(&self) -> Result<Preview, EngineError> {
        let _worker = self.worker.lock().await;
        let pipeline = self.pipeline();
        crate::pipeline::sync::preview(&pipeline).await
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

/// The `match.provider` name: the TMDB kind is already in `match.kind`.
fn provider_name(reference: ProviderRef) -> &'static str {
    match reference.provider {
        ProviderKind::Anilist => "anilist",
        ProviderKind::TmdbTv | ProviderKind::TmdbMovie => "tmdb",
    }
}

/// An event payload with the actor attached.
fn payload_of(value: Json, actor: Option<&str>) -> Json {
    payload(value, actor)
}
