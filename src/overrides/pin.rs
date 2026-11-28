//! `bakalibrary pin`: point a release at a provider ref.

use std::fmt::Write as _;

use bakalibrary_schema::{ProviderKind, ProviderRef};
use bakalibrary_store::Store;
use bakalibrary_store::records::{MatchMethod, MatchRecord, OverridePayload, ReleaseState};
use time::OffsetDateTime;

use super::{OverridesError, plural};

/// What a pin wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinOutcome {
    /// The provider entry the release now links to.
    pub reference: ProviderRef,
    /// How many releases carry the pinned path.
    pub releases: usize,
}

impl PinOutcome {
    /// Render the result as one line, with a trailing newline.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "pinned to {} ({} {})",
            self.reference,
            self.releases,
            plural(self.releases, "release", "releases"),
        );
        out
    }
}

/// Pin every release whose path is `release` to `reference`.
///
/// The override key is the release path itself (`release.rel_path`), so a
/// folder name that appears under two source roots pins both releases; that
/// is the same scope the stored rule has. The match row and the release state
/// are written with the override in one transaction, so the review queue is
/// up to date before the next rescan.
///
/// # Errors
///
/// [`OverridesError::ProviderRef`] for a ref that is not `anilist:<id>`,
/// `tmdb-tv:<id>` or `tmdb-movie:<id>`; [`OverridesError::UnknownRelease`]
/// when no release has the path; a store failure otherwise.
pub async fn pin(
    store: &Store,
    release: &str,
    reference: &str,
    decided_at: OffsetDateTime,
) -> Result<PinOutcome, OverridesError> {
    let reference: ProviderRef = reference.parse()?;
    let targets = store.releases.find_by_rel_path(release).await?;
    if targets.is_empty() {
        return Err(OverridesError::UnknownRelease {
            release: release.to_owned(),
        });
    }
    let payload = OverridePayload {
        reference: Some(reference),
        kind: Some(reference.kind()),
        ..OverridePayload::default()
    };
    let decisions: Vec<(MatchRecord, ReleaseState)> = targets
        .iter()
        .map(|target| {
            let record = MatchRecord {
                release_id: target.id,
                provider: provider_name(reference).to_owned(),
                provider_id: reference.id.to_string(),
                kind: reference.kind(),
                season: None,
                episode_offset: 0,
                score: None,
                method: MatchMethod::Override,
                candidates: serde_json::json!([]),
                decided_at,
            };
            (record, ReleaseState::Matched)
        })
        .collect();
    store
        .overrides
        .apply(release, &payload, &decisions, decided_at)
        .await?;
    Ok(PinOutcome {
        reference,
        releases: targets.len(),
    })
}

/// The `match.provider` name: the prefix without the TMDB kind, which the
/// `match.kind` column already carries.
fn provider_name(reference: ProviderRef) -> &'static str {
    match reference.provider {
        ProviderKind::Anilist => "anilist",
        ProviderKind::TmdbTv | ProviderKind::TmdbMovie => "tmdb",
    }
}
