//! The linking stage: every matched release's desired output entries.
//!
//! [`link_library`] reads the matched releases and their cached provider
//! payloads, scans each release from its source root, parses it, associates
//! its sidecars and asks the layout stage for the entries. Duplicate ranking
//! runs over the claims of all releases first, so only the release that wins a
//! slot contributes its episodes or its film (PLAN sections 5.4 and 5.7).
//!
//! The stage is offline. A release whose metadata is not cached is returned
//! as a [`SkippedRelease`] and its manifest rows are left alone; the daemon's
//! refresh makes it plannable later.

mod entries;
mod error;
mod item;
mod meta;
mod prepare;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use bakalibrary_layout::ReleaseFiles;
use bakalibrary_layout::fonts::{FontFolder, FontScan};
use bakalibrary_matcher::duplicates::{DuplicateReport, LibrarySlot, Ranking, ReleaseClaim};

use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_scan::Release;
use bakalibrary_schema::DesiredEntry;
use bakalibrary_sidecar::Association;
use bakalibrary_store::Store;
use bakalibrary_store::records::ReleaseRecord;
use bakalibrary_store::records::state::ReleaseState;

pub use error::LinkError;

use entries::{movie_entries, show_entries};
use item::{Built, Item};
use prepare::prepare as prepare_release;

/// One release's entries.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedRelease {
    /// The store id of the release.
    pub release_id: i64,
    /// The release path, relative to its source root.
    pub rel_path: String,
    /// What the release wants in the output tree.
    pub entries: Vec<DesiredEntry>,
}

/// A matched release that could not be planned, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedRelease {
    /// The store id of the release.
    pub release_id: i64,
    /// The release path, relative to its source root.
    pub rel_path: String,
    /// Missing metadata, a missing source root, a scan failure or an
    /// unsupported entry.
    pub reason: String,
}

/// Everything one library plan found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkedLibrary {
    /// The releases that link, including duplicate losers and releases in
    /// the empty state; their empty entry lists let sync remove stale rows.
    pub releases: Vec<PlannedRelease>,
    /// The global fallback-font folder.
    pub global: Vec<DesiredEntry>,
    /// Matched releases that could not be planned.
    pub skipped: Vec<SkippedRelease>,
    /// Font files linked into the fallback folder.
    pub fonts_linked: usize,
    /// Font files left out because no subtitle referenced them.
    pub fonts_skipped: usize,
    /// Font files that could not be read.
    pub font_issues: usize,
    /// Total bytes in the fallback folder.
    pub fonts_bytes: u64,
    /// Slots another release won.
    pub duplicate_count: usize,
    /// Every slot several releases claimed, with the winners and why the
    /// others lost. The Problems page lists the duplicates.
    pub duplicates: DuplicateReport,
}

/// The settings the linking stage reads.
pub struct LinkOptions<'a> {
    /// Title choices from `[naming]`.
    pub naming: bakalibrary_layout::Naming,
    /// Source preference for duplicate ranking, best first.
    pub release_rank: Vec<String>,
    /// Preferred subtitle languages for sidecar `default` flags.
    pub default_sub_langs: Vec<String>,
    /// Only link fonts a `.ass`/`.ssa` file references.
    pub fonts_only_referenced: bool,
    /// The anime-lists crosswalk, when the state folder has a copy.
    pub crosswalk: Option<&'a Crosswalk>,
}

/// Build the desired library from the store and the source tree.
///
/// # Errors
///
/// A database failure, an unreadable cached payload that still decodes to
/// nothing usable, or a matcher failure inside the season resolver. Problems
/// with one release become a [`SkippedRelease`].
pub async fn link_library(
    store: &Store,
    options: &LinkOptions<'_>,
) -> Result<LinkedLibrary, LinkError> {
    let roots: BTreeMap<i64, PathBuf> = store
        .sources
        .list()
        .await?
        .into_iter()
        .map(|root| (root.id, PathBuf::from(root.path)))
        .collect();
    let releases = store.releases.list(ReleaseState::Matched).await?;
    let empty = store.releases.list(ReleaseState::Empty).await?;
    let collected = collect(store, releases, &roots, options).await?;
    let (winners, duplicates) = rank(&collected.built, options);
    let duplicate_count = duplicates.duplicate_count();
    let (mut linked, mut skipped) = link(collected.built, &winners);
    skipped.extend(collected.skipped);
    // A release that lost its last video keeps no output: its empty entry
    // list tells sync to remove every row it owns (PLAN section 5.7).
    linked.extend(empty.into_iter().map(|release| PlannedRelease {
        release_id: release.id,
        rel_path: release.rel_path,
        entries: Vec::new(),
    }));
    Ok(LinkedLibrary {
        releases: linked,
        global: collected.fonts.desired(),
        skipped,
        fonts_linked: collected.font_summary.linked,
        fonts_skipped: collected.font_summary.skipped,
        font_issues: collected.font_summary.issues.len(),
        fonts_bytes: collected.fonts.total_bytes(),
        duplicate_count,
        duplicates,
    })
}

/// The phase-A result: every release that can be linked, the ones that
/// cannot, and the fallback-font folder they contributed to.
struct Collected {
    built: Vec<BuiltRelease>,
    skipped: Vec<SkippedRelease>,
    fonts: FontFolder,
    font_summary: FontScan,
}

async fn collect(
    store: &Store,
    releases: Vec<ReleaseRecord>,
    roots: &BTreeMap<i64, PathBuf>,
    options: &LinkOptions<'_>,
) -> Result<Collected, LinkError> {
    let mut fonts = FontFolder::new(options.fonts_only_referenced);
    let mut font_summary = FontScan::default();
    let mut built = Vec::new();
    let mut skipped = Vec::new();
    for release in releases {
        match prepare_release(
            store,
            &release,
            roots,
            options,
            &mut fonts,
            &mut font_summary,
        )
        .await?
        {
            Prepared::Ready(ready) => built.push(*ready),
            Prepared::Skip(reason) => skipped.push(SkippedRelease {
                release_id: release.id,
                rel_path: release.rel_path,
                reason,
            }),
        }
    }
    for issue in &font_summary.issues {
        tracing::warn!(%issue, "font left out of the fallback folder");
    }
    Ok(Collected {
        built,
        skipped,
        fonts,
        font_summary,
    })
}

/// The slots the ranked winners link, and every slot several releases claimed.
fn rank(
    built: &[BuiltRelease],
    options: &LinkOptions<'_>,
) -> (BTreeSet<(String, LibrarySlot)>, DuplicateReport) {
    let claims: Vec<ReleaseClaim> = built
        .iter()
        .flat_map(|release| release.built.claims.iter().cloned())
        .collect();
    let report = DuplicateReport::select(claims, &Ranking::new(options.release_rank.clone()));
    let winners = report
        .winners()
        .map(|claim| (claim.release.clone(), claim.slot))
        .collect();
    (winners, report)
}

/// The phase-B result: entries for every planned release, and the releases
/// whose layout failed.
fn link(
    built: Vec<BuiltRelease>,
    winners: &BTreeSet<(String, LibrarySlot)>,
) -> (Vec<PlannedRelease>, Vec<SkippedRelease>) {
    let mut linked = Vec::with_capacity(built.len());
    let mut skipped = Vec::new();
    for release in built {
        let rel_path = release.rel_path.clone();
        let files = ReleaseFiles {
            root: &release.root,
            release: &release.scanned,
            sidecars: &release.association,
        };
        let entries = match &release.built.item {
            Item::Movie(movie) => movie_entries(movie, &rel_path, winners, &files),
            Item::Show(show) => {
                match show_entries(show, &release.built, &rel_path, winners, &files) {
                    Ok(entries) => entries,
                    Err(reason) => {
                        skipped.push(SkippedRelease {
                            release_id: release.release_id,
                            rel_path,
                            reason,
                        });
                        continue;
                    }
                }
            }
        };
        linked.push(PlannedRelease {
            release_id: release.release_id,
            rel_path,
            entries,
        });
    }
    (linked, skipped)
}

/// A release re-read from disk and matched.
struct BuiltRelease {
    release_id: i64,
    rel_path: String,
    root: PathBuf,
    scanned: Release,
    association: Association,
    built: Built,
}

enum Prepared {
    Ready(Box<BuiltRelease>),
    Skip(String),
}
