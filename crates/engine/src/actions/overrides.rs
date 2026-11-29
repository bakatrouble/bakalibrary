//! Pin and override writes.
//!
//! A pin ([`Engine::pin_release`]) and a plain override write
//! ([`Engine::write_override`]) both resolve to a stored override rule plus
//! match rows for every release at the path, so they share the state-change
//! rule below.

use bakalibrary_schema::{ProviderKind, ProviderRef};
use bakalibrary_store::records::{
    MatchMethod, MatchRecord, OverridePayload, OverrideRecord, ReleaseState,
};
use serde_json::json;
use time::OffsetDateTime;

use super::{PinFields, PinResult, payload};
use crate::engine::Engine;
use crate::error::EngineError;
use crate::events::{Event, EventKind};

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
        let _invalidate = self.previews.guard();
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
        let mut payload_fields = OverridePayload {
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
            payload_fields.files = existing.files;
            payload_fields.sidecars = existing.sidecars;
            payload_fields.prefer = existing.prefer;
            payload_fields.keep = existing.keep;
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
            .apply(&release.rel_path, &payload_fields, &decisions, now)
            .await?;
        self.events
            .publish(Event::new(
                EventKind::ReleaseMatched,
                now,
                Some(release_id),
                payload(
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
    /// A write whose only change from the rule already in effect is `prefer`
    /// or `keep` keeps every release at its current state: those fields steer
    /// the duplicate ranking and the cleanup list, not the match, so the
    /// linking stage sees the change without a rescan.
    ///
    /// # Errors
    ///
    /// [`EngineError::MissingRelease`], a payload the store rejects, or a
    /// store failure.
    pub async fn write_override(
        &self,
        release_id: i64,
        payload_fields: OverridePayload,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<OverrideRecord, EngineError> {
        let _invalidate = self.previews.guard();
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
        let stored = if let Some(reference) = payload_fields.reference {
            let decisions: Vec<(MatchRecord, ReleaseState)> = targets
                .iter()
                .map(|target| {
                    let record = MatchRecord {
                        release_id: target.id,
                        provider: provider_name(reference).to_owned(),
                        provider_id: reference.id.to_string(),
                        kind: payload_fields.kind.unwrap_or_else(|| reference.kind()),
                        season: payload_fields.season,
                        episode_offset: payload_fields.offset.unwrap_or(0),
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
                .apply(&release.rel_path, &payload_fields, &decisions, now)
                .await?
        } else {
            let existing = self
                .store
                .overrides
                .resolve(&release.rel_path)
                .await?
                .map(|record| {
                    record
                        .decoded_payload()
                        .map_err(|error| EngineError::Override {
                            release: release.rel_path.clone(),
                            reason: error.to_string(),
                        })
                })
                .transpose()?;
            let stored = self
                .store
                .overrides
                .put(&release.rel_path, &payload_fields, now)
                .await?;
            let state = if payload_fields.ignore {
                Some(ReleaseState::Ignored)
            } else if only_preferences_changed(existing.as_ref(), &payload_fields) {
                // The rule steers the duplicate ranking or the cleanup list
                // and nothing the pipeline computes; leave the releases as
                // they are so the linking stage sees the change at once.
                None
            } else {
                Some(ReleaseState::Pending)
            };
            if let Some(state) = state {
                for target in &targets {
                    self.store.releases.set_state(target.id, state).await?;
                }
            }
            stored
        };
        self.events
            .publish(Event::new(
                EventKind::OverrideWritten,
                now,
                Some(release_id),
                payload(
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

    /// Remove the override rule for one release's path, if any.
    ///
    /// A rule that would be left with nothing but `prefer` or `keep` turned
    /// off is not a rule the store accepts (every rule must set at least one
    /// field), so the Problems page's repeated switch-in clears the previous
    /// winner's rule entirely instead of writing one back. Removing a rule
    /// that only steered `prefer` or `keep` leaves the targets' states alone,
    /// the same as [`Engine::write_override`]'s preference-only write;
    /// removing anything else (a reference, an `ignore`) puts them back in
    /// `pending` so the next pass reconsiders them, same as writing a
    /// non-reference payload does.
    ///
    /// # Errors
    ///
    /// [`EngineError::MissingRelease`] for an unknown id, or a store failure.
    pub async fn clear_override(
        &self,
        release_id: i64,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<bool, EngineError> {
        let _invalidate = self.previews.guard();
        let release = self
            .store
            .releases
            .get(release_id)
            .await?
            .ok_or(EngineError::MissingRelease { id: release_id })?;
        let existing = self
            .store
            .overrides
            .resolve(&release.rel_path)
            .await?
            .map(|record| {
                record
                    .decoded_payload()
                    .map_err(|error| EngineError::Override {
                        release: release.rel_path.clone(),
                        reason: error.to_string(),
                    })
            })
            .transpose()?;
        let removed = self.store.overrides.delete(&release.rel_path).await?;
        if removed && !only_preferences_changed(existing.as_ref(), &OverridePayload::default()) {
            let targets = self
                .store
                .releases
                .find_by_rel_path(&release.rel_path)
                .await?;
            for target in &targets {
                self.store
                    .releases
                    .set_state(target.id, ReleaseState::Pending)
                    .await?;
            }
        }
        self.events
            .publish(Event::new(
                EventKind::OverrideWritten,
                now,
                Some(release_id),
                payload(json!({"key": release.rel_path, "removed": removed}), actor),
            ))
            .await?;
        Ok(removed)
    }

    /// Merge imported override rules, replacing every stored rule with the
    /// same key.
    ///
    /// This is the bulk form of [`Engine::write_override`]: the store
    /// validates every rule before the first row, and one event records the
    /// person's action with the count. Release states are left alone, so the
    /// rules apply on the next pipeline pass; the `overrides import` command
    /// has the same contract.
    ///
    /// # Errors
    ///
    /// A store failure or the first rule the store rejects.
    pub async fn import_overrides(
        &self,
        rules: Vec<(String, OverridePayload)>,
        actor: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<usize, EngineError> {
        let _invalidate = self.previews.guard();
        let imported = self.store.overrides.put_many(&rules, now).await?;
        self.events
            .publish(Event::new(
                EventKind::OverrideWritten,
                now,
                None,
                payload(json!({"imported": imported}), actor),
            ))
            .await?;
        Ok(imported)
    }
}

/// The `match.provider` name: the TMDB kind is already in `match.kind`.
fn provider_name(reference: ProviderRef) -> &'static str {
    match reference.provider {
        ProviderKind::Anilist => "anilist",
        ProviderKind::TmdbTv | ProviderKind::TmdbMovie => "tmdb",
    }
}

/// Whether a write changes only the linking and cleanup preferences.
///
/// `prefer` picks the duplicate winner and `keep` removes a folder from the
/// cleanup list; neither feeds the match or the episode map. Comparing the
/// incoming rule with the one already stored means a merged edit, such as the
/// duplicate switch-in that carries the release's existing file keys, is
/// still only a preference change. `None` means no rule applied before.
fn only_preferences_changed(existing: Option<&OverridePayload>, next: &OverridePayload) -> bool {
    fn match_inputs(payload: &OverridePayload) -> OverridePayload {
        OverridePayload {
            prefer: false,
            keep: false,
            ..payload.clone()
        }
    }
    existing.map_or_else(
        || match_inputs(next) == OverridePayload::default(),
        |existing| match_inputs(existing) == match_inputs(next),
    )
}
