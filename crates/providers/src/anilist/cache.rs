//! The metadata cache policy: when a cached AniList record is stale.
//!
//! The record itself lives in the store's `meta_record` table. AniList is the
//! only writer of `provider = "anilist"`; the kind is always
//! [`MediaKind::Anime`], and the provider id is the decimal AniList id.
//!
//! Airing entries are asked again after a day, because episode counts and
//! air dates move; finished entries keep for a fortnight (the rule in
//! `MetaRecord`'s documentation). A not-yet-released entry counts as airing:
//! its start date and season year change often.

use bakalibrary_schema::MediaKind;
use time::{Duration, OffsetDateTime};

use crate::anilist::graphql::fragments::MediaStatus;

/// `meta_record.provider` for every AniList record.
pub const PROVIDER: &str = "anilist";

/// `meta_record.kind` for every AniList record.
pub const KIND: MediaKind = MediaKind::Anime;

/// How long an airing entry stays fresh.
pub const AIRING_REFRESH: Duration = Duration::days(1);

/// How long a finished entry stays fresh.
pub const FINISHED_REFRESH: Duration = Duration::days(14);

/// When a record fetched at `now` should be fetched again.
#[must_use]
pub fn refresh_after(status: Option<MediaStatus>, now: OffsetDateTime) -> OffsetDateTime {
    let airing = matches!(
        status,
        Some(MediaStatus::Releasing | MediaStatus::NotYetReleased)
    );
    now + if airing {
        AIRING_REFRESH
    } else {
        FINISHED_REFRESH
    }
}
