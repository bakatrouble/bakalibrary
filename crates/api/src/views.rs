//! Row-to-wire conversions.
//!
//! The store records are internal shapes; the wire types above are the
//! contract. These functions are the one place the two meet, so a store enum
//! or field can move without changing the JSON.

use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_store::records::state::{ManifestEntryKind, MatchMethod};
use bakalibrary_store::records::{
    EventRecord, FileRecord, ManifestEntry, MatchRecord, OverrideRecord, ReleaseRecord,
    ReleaseState, SourceRootRecord,
};

use crate::wire::{
    DuplicateView, EventView, FileView, ManifestView, MatchView, OverrideView, ReleaseSummary,
    SearchHitView, SourceRootView,
};

/// The text form of a release state.
#[must_use]
pub const fn state_name(state: ReleaseState) -> &'static str {
    match state {
        ReleaseState::Pending => "pending",
        ReleaseState::Matched => "matched",
        ReleaseState::Review => "review",
        ReleaseState::Ignored => "ignored",
        ReleaseState::Empty => "empty",
    }
}

/// The text form of a match method.
#[must_use]
pub const fn method_name(method: MatchMethod) -> &'static str {
    match method {
        MatchMethod::Auto => "auto",
        MatchMethod::Override => "override",
        MatchMethod::Review => "review",
    }
}

/// The text form of a manifest kind.
#[must_use]
pub const fn manifest_kind_name(kind: ManifestEntryKind) -> &'static str {
    match kind {
        ManifestEntryKind::Dir => "dir",
        ManifestEntryKind::Symlink => "symlink",
        ManifestEntryKind::Nfo => "nfo",
        ManifestEntryKind::Image => "image",
    }
}

/// The text form of a file role.
#[must_use]
pub fn role_name(role: bakalibrary_schema::FileRole) -> &'static str {
    use bakalibrary_schema::FileRole;
    match role {
        FileRole::Video => "video",
        FileRole::Subtitle => "subtitle",
        FileRole::Audio => "audio",
        FileRole::Font => "font",
        FileRole::Extra => "extra",
        FileRole::Image => "image",
        FileRole::Ignored => "ignored",
    }
}

/// The text form of a media kind.
#[must_use]
pub const fn media_kind_name(kind: bakalibrary_schema::MediaKind) -> &'static str {
    use bakalibrary_schema::MediaKind;
    match kind {
        MediaKind::Anime => "anime",
        MediaKind::Movie => "movie",
        MediaKind::Show => "show",
    }
}

/// The text form of a candidate format.
#[must_use]
pub const fn format_name(format: Format) -> &'static str {
    match format {
        Format::Movie => "movie",
        Format::Tv => "tv",
        Format::TvShort => "tv_short",
        Format::Ova => "ova",
        Format::Ona => "ona",
        Format::Special => "special",
        Format::Music => "music",
        Format::Other => "other",
    }
}

/// One source root row.
#[must_use]
pub fn source_root(record: &SourceRootRecord) -> SourceRootView {
    SourceRootView {
        id: record.id,
        path: record.path.clone(),
        kind_hint: record.kind_hint.clone(),
    }
}

/// One release row.
#[must_use]
pub fn release(record: &ReleaseRecord, matched: Option<MatchView>) -> ReleaseSummary {
    ReleaseSummary {
        id: record.id,
        root_id: record.root_id,
        rel_path: record.rel_path.clone(),
        state: state_name(record.state).to_owned(),
        parsed: record.parsed.clone(),
        last_scan_at: record.last_scan_at,
        matched,
    }
}

/// One file row.
#[must_use]
pub fn file(record: &FileRecord) -> FileView {
    FileView {
        id: record.id,
        rel_path: record.rel_path.clone(),
        role: role_name(record.role).to_owned(),
        inode: record.inode,
        size: record.size,
        mtime: record.mtime,
        parsed: record.parsed.clone(),
        video_id: record.video_id,
        episode_key: record.episode_key.clone(),
        sidecar_name: record.sidecar_name.clone(),
    }
}

/// One match row.
#[must_use]
pub fn matched(record: &MatchRecord) -> MatchView {
    MatchView {
        release_id: record.release_id,
        provider: record.provider.clone(),
        provider_id: record.provider_id.clone(),
        kind: media_kind_name(record.kind).to_owned(),
        season: record.season,
        episode_offset: record.episode_offset,
        score: record.score,
        method: method_name(record.method).to_owned(),
        candidates: record.candidates.clone(),
        decided_at: record.decided_at,
    }
}

/// One manifest row.
#[must_use]
pub fn manifest(record: &ManifestEntry) -> ManifestView {
    ManifestView {
        path: record.path.clone(),
        kind: manifest_kind_name(record.entry_kind).to_owned(),
        target_or_hash: record.target_or_hash.clone(),
        release_id: record.release_id,
    }
}

/// One override row.
#[must_use]
pub fn overridden(record: &OverrideRecord) -> OverrideView {
    OverrideView {
        key: record.key.clone(),
        payload: record.payload.clone(),
        updated_at: record.updated_at,
    }
}

/// One activity row.
#[must_use]
pub fn event(record: &EventRecord) -> EventView {
    EventView {
        id: record.id,
        at: record.at,
        kind: record.kind.clone(),
        release_id: record.release_id,
        payload: record.payload.clone(),
    }
}

/// One provider search hit.
#[must_use]
pub fn search_hit(candidate: &Candidate) -> SearchHitView {
    SearchHitView {
        provider: candidate.provider.as_str().to_owned(),
        provider_id: candidate.provider_id.clone(),
        reference: reference(candidate.provider, &candidate.provider_id, candidate.kind),
        kind: media_kind_name(candidate.kind).to_owned(),
        format: format_name(candidate.format).to_owned(),
        titles: candidate.titles.clone(),
        episodes: candidate.episodes,
        year: candidate.year,
        airing: candidate.airing,
        season: candidate.season,
    }
}

/// The provider reference text for a candidate.
fn reference(provider: Provider, id: &str, kind: bakalibrary_schema::MediaKind) -> String {
    use bakalibrary_schema::MediaKind;
    match (provider, kind) {
        (Provider::Anilist, _) => format!("anilist:{id}"),
        (Provider::Tmdb, MediaKind::Show) => format!("tmdb-tv:{id}"),
        (Provider::Tmdb, _) => format!("tmdb-movie:{id}"),
    }
}

/// One duplicate that lost its slot.
#[must_use]
pub fn duplicate(
    slot: &bakalibrary_matcher::duplicates::LibrarySlot,
    winner: &str,
    duplicate: &bakalibrary_matcher::duplicates::DuplicateRelease,
) -> DuplicateView {
    let reason = match duplicate.reason {
        bakalibrary_matcher::duplicates::DuplicateReason::Override => "override",
        bakalibrary_matcher::duplicates::DuplicateReason::Source => "source",
        bakalibrary_matcher::duplicates::DuplicateReason::Resolution => "resolution",
        bakalibrary_matcher::duplicates::DuplicateReason::Version => "version",
        bakalibrary_matcher::duplicates::DuplicateReason::Tie => "tie",
    };
    DuplicateView {
        slot: serde_json::to_value(slot).unwrap_or_default(),
        winner: winner.to_owned(),
        duplicate: duplicate.claim.release.clone(),
        reason: reason.to_owned(),
    }
}
