//! Request parsing for the release routes.

use std::collections::BTreeMap;

use bakalibrary_matcher::candidate::Provider as CandidateProvider;
use bakalibrary_matcher::score::ScoredCandidate;
use bakalibrary_schema::{EpisodeKey, MediaKind, ProviderKind, ProviderRef};
use bakalibrary_store::records::{MatchRecord, OverridePayload, ReleaseRecord, ReleaseState};

use crate::error::ApiError;
use crate::state::ApiState;
use crate::wire::{MatchRequest, OverrideRequest};

/// The candidate at `index`, as a pin.
pub(super) async fn candidate_pick(
    state: &ApiState,
    release: &ReleaseRecord,
    index: usize,
    body: &MatchRequest,
) -> Result<(ProviderRef, MediaKind, Option<i32>, Option<i32>), ApiError> {
    let record =
        state.store.matches.get(release.id).await?.ok_or_else(|| {
            ApiError::NotFound(format!("release {} has no candidates", release.id))
        })?;
    let candidates = scored_candidates(&record)?;
    let picked = candidates.get(index).ok_or_else(|| {
        ApiError::NotFound(format!("release {} has no candidate {index}", release.id))
    })?;
    let candidate = &picked.candidate;
    let reference = candidate_reference(candidate)?;
    let season = body.season.or_else(|| {
        candidate
            .season
            .and_then(|season| i32::try_from(season).ok())
    });
    Ok((
        reference,
        candidate.kind,
        season,
        Some(body.offset.unwrap_or(record.episode_offset)),
    ))
}

/// Parse a pipeline state.
pub(super) fn parse_state(value: &str) -> Result<ReleaseState, ApiError> {
    match value {
        "pending" => Ok(ReleaseState::Pending),
        "matched" => Ok(ReleaseState::Matched),
        "review" => Ok(ReleaseState::Review),
        "ignored" => Ok(ReleaseState::Ignored),
        "empty" => Ok(ReleaseState::Empty),
        other => Err(ApiError::BadRequest(format!("unknown state {other:?}"))),
    }
}

/// Parse a media kind.
pub(super) fn parse_media_kind(value: &str) -> Result<MediaKind, ApiError> {
    match value {
        "anime" => Ok(MediaKind::Anime),
        "movie" => Ok(MediaKind::Movie),
        "show" => Ok(MediaKind::Show),
        other => Err(ApiError::BadRequest(format!(
            "unknown media kind {other:?}"
        ))),
    }
}

/// Convert the wire request into the typed override payload.
pub(crate) fn override_payload(body: OverrideRequest) -> Result<OverridePayload, ApiError> {
    let reference = body
        .reference
        .as_deref()
        .map(str::parse::<ProviderRef>)
        .transpose()
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    let kind = body.kind.as_deref().map(parse_media_kind).transpose()?;
    let files = body
        .files
        .unwrap_or_default()
        .into_iter()
        .map(|(path, key)| {
            key.parse::<EpisodeKey>()
                .map(|key| (path, key))
                .map_err(|error| ApiError::BadRequest(error.to_string()))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    Ok(OverridePayload {
        reference,
        kind,
        season: body.season,
        offset: body.offset,
        files,
        sidecars: body.sidecars.unwrap_or_default(),
        ignore: body.ignore.unwrap_or(false),
        prefer: body.prefer.unwrap_or(false),
        keep: body.keep.unwrap_or(false),
    })
}

/// The provider reference a stored candidate names.
fn candidate_reference(
    candidate: &bakalibrary_matcher::candidate::Candidate,
) -> Result<ProviderRef, ApiError> {
    let provider = match (candidate.provider, candidate.kind) {
        (CandidateProvider::Anilist, _) => ProviderKind::Anilist,
        (CandidateProvider::Tmdb, MediaKind::Show) => ProviderKind::TmdbTv,
        (CandidateProvider::Tmdb, _) => ProviderKind::TmdbMovie,
    };
    let id = candidate.provider_id.parse().map_err(|_| {
        ApiError::BadRequest(format!("invalid provider id {:?}", candidate.provider_id))
    })?;
    Ok(ProviderRef::new(provider, id))
}

/// Parse the stored candidate list of a match row.
fn scored_candidates(record: &MatchRecord) -> Result<Vec<ScoredCandidate>, ApiError> {
    serde_json::from_value(record.candidates.clone()).map_err(|error| {
        ApiError::BadRequest(format!(
            "the stored candidate list does not decode: {error}"
        ))
    })
}
