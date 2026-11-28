//! One release through scan, parse, sidecars, match and the state write.
//!
//! The pass is idempotent: every stage replaces what the previous run stored
//! for this release, and a release that has a match already keeps it, so a
//! filesystem event only redoes the cheap parts. A rename that changes the
//! folder name reaches the store as the same file snapshots, and the watcher
//! carries the match over by path before marking the new path dirty.

use bakalibrary_parse::ParsedRelease;
use bakalibrary_schema::{MediaKind, ProviderKind, ProviderRef};
use bakalibrary_store::Store;
use bakalibrary_store::records::{
    MatchMethod, MatchRecord, OverridePayload, ReleaseRecord, ReleaseState,
};
use serde_json::{Value as Json, json};
use time::OffsetDateTime;

use super::Pipeline;
use super::catalog::Catalog;
use super::r#match::{MatchOutcome, route};
use super::scan::{Scanned, scan_and_store};
use crate::error::EngineError;
use crate::events::{Event, EventKind};
use crate::queue::ReleaseKey;

/// Run one release's stages.
pub(crate) async fn process(
    pipeline: &Pipeline<'_>,
    key: &ReleaseKey,
    now: OffsetDateTime,
) -> Result<super::ReleaseReport, EngineError> {
    let store = pipeline.store;
    let root = store
        .sources
        .get(key.root_id)
        .await?
        .ok_or(EngineError::MissingRoot { id: key.root_id })?;
    let release = store
        .releases
        .ensure(key.root_id, &key.rel_path, now)
        .await?;
    let scanned = scan_and_store(pipeline, &release, key, now).await?;
    let (scanned, parsed, files) = match scanned {
        Scanned::Gone => {
            store.files.replace(release.id, &[]).await?;
            return mark_empty(pipeline, &release, key, now, 0, true).await;
        }
        Scanned::Empty { files } => {
            return mark_empty(pipeline, &release, key, now, files, false).await;
        }
        Scanned::Ready {
            scanned,
            parsed,
            files,
        } => (scanned, *parsed, files),
    };
    let videos = scanned.main_videos().count();
    emit(
        pipeline,
        EventKind::ReleaseScanned,
        now,
        Some(release.id),
        json!({"files": scanned.files.len(), "videos": videos}),
    )
    .await?;
    let rule = override_payload(store, &release.rel_path).await?;
    if rule.ignore {
        store
            .releases
            .set_state(release.id, ReleaseState::Ignored)
            .await?;
        emit(
            pipeline,
            EventKind::ReleaseIgnored,
            now,
            Some(release.id),
            json!({"key": release.rel_path}),
        )
        .await?;
        return Ok(super::ReleaseReport {
            release_id: release.id,
            key: key.clone(),
            state: ReleaseState::Ignored,
            files: files.len(),
            videos,
        });
    }
    let (record, state) = decide(pipeline, &release, &root.kind_hint, &parsed, &rule, now).await?;
    match &record {
        Some(row) => store.matches.apply(row, state).await?,
        None => store.matches.review_without_candidate(release.id).await?,
    }
    publish_decision(pipeline, &release, record.as_ref(), state, now).await?;
    Ok(super::ReleaseReport {
        release_id: release.id,
        key: key.clone(),
        state,
        files: files.len(),
        videos,
    })
}

/// Mark a release that has no main video, or whose folder is gone.
async fn mark_empty(
    pipeline: &Pipeline<'_>,
    release: &ReleaseRecord,
    key: &ReleaseKey,
    now: OffsetDateTime,
    files: usize,
    gone: bool,
) -> Result<super::ReleaseReport, EngineError> {
    pipeline
        .store
        .releases
        .record_scan(release.id, &json!({}), now)
        .await?;
    pipeline
        .store
        .releases
        .set_state(release.id, ReleaseState::Empty)
        .await?;
    emit(
        pipeline,
        EventKind::ReleaseEmpty,
        now,
        Some(release.id),
        json!({"files": files, "gone": gone}),
    )
    .await?;
    Ok(super::ReleaseReport {
        release_id: release.id,
        key: key.clone(),
        state: ReleaseState::Empty,
        files,
        videos: 0,
    })
}

/// Choose the match row and state for a release.
async fn decide(
    pipeline: &Pipeline<'_>,
    release: &ReleaseRecord,
    kind_hint: &str,
    parsed: &ParsedRelease,
    rule: &OverridePayload,
    now: OffsetDateTime,
) -> Result<(Option<MatchRecord>, ReleaseState), EngineError> {
    if let Some(reference) = rule.reference {
        let mut record = pinned(release.id, reference, rule, now);
        apply_override(&mut record, rule);
        warm_pinned(pipeline.catalog, reference).await?;
        return Ok((Some(record), ReleaseState::Matched));
    }
    let existing = pipeline.store.matches.get(release.id).await?;
    match release.state {
        ReleaseState::Review => return Ok((existing, ReleaseState::Review)),
        ReleaseState::Matched => {
            if let Some(mut record) = existing {
                apply_override(&mut record, rule);
                return Ok((Some(record), ReleaseState::Matched));
            }
        }
        ReleaseState::Pending | ReleaseState::Ignored | ReleaseState::Empty => {}
    }
    let picked = super::r#match::match_release(
        pipeline.catalog,
        route(kind_hint, parsed),
        parsed,
        pipeline.config.thresholds,
        pipeline.config.crosswalk.as_ref(),
        release.id,
        now,
    )
    .await?;
    let MatchOutcome {
        mut record, state, ..
    } = picked;
    if let Some(row) = record.as_mut() {
        apply_override(row, rule);
    }
    Ok((record, state))
}

/// The row a pinned reference writes.
fn pinned(
    release_id: i64,
    reference: ProviderRef,
    rule: &OverridePayload,
    at: OffsetDateTime,
) -> MatchRecord {
    MatchRecord {
        release_id,
        provider: provider_name(reference).to_owned(),
        provider_id: reference.id.to_string(),
        kind: reference.kind(),
        season: rule.season,
        episode_offset: rule.offset.unwrap_or(0),
        score: None,
        method: MatchMethod::Override,
        candidates: json!([]),
        decided_at: at,
    }
}

/// The override's season, offset and kind win over the automatic values.
fn apply_override(record: &mut MatchRecord, rule: &OverridePayload) {
    if let Some(season) = rule.season {
        record.season = Some(season);
    }
    if let Some(offset) = rule.offset {
        record.episode_offset = offset;
    }
    if let Some(kind) = rule.kind {
        record.kind = kind;
    }
}

/// The `match.provider` text: the prefix without the TMDB kind, which
/// `match.kind` already carries.
fn provider_name(reference: ProviderRef) -> &'static str {
    match reference.provider {
        ProviderKind::Anilist => "anilist",
        ProviderKind::TmdbTv | ProviderKind::TmdbMovie => "tmdb",
    }
}

/// Cache the entry a pin names, so the next link pass has its details.
async fn warm_pinned(catalog: &dyn Catalog, reference: ProviderRef) -> Result<(), EngineError> {
    let candidate = bakalibrary_matcher::candidate::Candidate {
        provider: match reference.provider {
            ProviderKind::Anilist => bakalibrary_matcher::candidate::Provider::Anilist,
            ProviderKind::TmdbTv | ProviderKind::TmdbMovie => {
                bakalibrary_matcher::candidate::Provider::Tmdb
            }
        },
        provider_id: reference.id.to_string(),
        kind: reference.kind(),
        format: match reference.kind() {
            MediaKind::Movie => bakalibrary_matcher::candidate::Format::movie(),
            MediaKind::Show => bakalibrary_matcher::candidate::Format::show(),
            MediaKind::Anime => bakalibrary_matcher::candidate::Format::Other,
        },
        titles: Vec::new(),
        episodes: None,
        year: None,
        airing: false,
        season: None,
    };
    catalog.warm(&candidate).await?;
    Ok(())
}

/// The rule that applies to a release path, decoded.
async fn override_payload(store: &Store, rel_path: &str) -> Result<OverridePayload, EngineError> {
    let Some(record) = store.overrides.resolve(rel_path).await? else {
        return Ok(OverridePayload::default());
    };
    record
        .decoded_payload()
        .map_err(|error| EngineError::Override {
            release: rel_path.to_owned(),
            reason: error.to_string(),
        })
}

/// Publish the decision event.
async fn publish_decision(
    pipeline: &Pipeline<'_>,
    release: &ReleaseRecord,
    record: Option<&MatchRecord>,
    state: ReleaseState,
    at: OffsetDateTime,
) -> Result<(), EngineError> {
    let payload: Json = match (state, record) {
        (ReleaseState::Review, Some(row)) => json!({
            "provider": row.provider,
            "provider_id": row.provider_id,
            "score": row.score,
            "candidates": row.candidates.as_array().map_or(0, Vec::len),
        }),
        (ReleaseState::Review, None) => json!({"candidates": 0}),
        (_, Some(row)) => json!({
            "provider": row.provider,
            "provider_id": row.provider_id,
            "kind": row.kind,
            "score": row.score,
            "method": row.method,
        }),
        (_, None) => json!({}),
    };
    let kind = if state == ReleaseState::Review {
        EventKind::ReleaseReview
    } else {
        EventKind::ReleaseMatched
    };
    emit(pipeline, kind, at, Some(release.id), payload).await
}

/// Publish one event for a release.
async fn emit(
    pipeline: &Pipeline<'_>,
    kind: EventKind,
    at: OffsetDateTime,
    release_id: Option<i64>,
    payload: Json,
) -> Result<(), EngineError> {
    pipeline
        .events
        .publish(Event::new(kind, at, release_id, payload))
        .await?;
    Ok(())
}
