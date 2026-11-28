//! Turn ranked assignments into one release's desired entries.

use std::collections::BTreeSet;

use bakalibrary_layout::ReleaseFiles;
use bakalibrary_layout::{Movie, Show};
use bakalibrary_matcher::duplicates::LibrarySlot;
use bakalibrary_matcher::episode::EpisodeMap;
use bakalibrary_schema::{DesiredEntry, ProviderRef};

use super::Built;

/// How the data model looks with no episodes: the layout still writes the
/// show and season documents.
fn empty_map(show: ProviderRef) -> EpisodeMap {
    EpisodeMap {
        show,
        episodes: Vec::new(),
    }
}

pub(super) fn movie_entries(
    movie: &Movie,
    release: &str,
    winners: &BTreeSet<(String, LibrarySlot)>,
    files: &ReleaseFiles<'_>,
) -> Vec<DesiredEntry> {
    let slot = LibrarySlot::Movie {
        provider: movie.reference,
    };
    if winners.contains(&(release.to_owned(), slot)) {
        movie.desired(files).into_entries()
    } else {
        Vec::new()
    }
}

pub(super) fn show_entries(
    show: &Show,
    built: &Built,
    release: &str,
    winners: &BTreeSet<(String, LibrarySlot)>,
    files: &ReleaseFiles<'_>,
) -> Result<Vec<DesiredEntry>, String> {
    let map = built
        .map
        .clone()
        .unwrap_or_else(|| empty_map(show.reference));
    let episodes: Vec<_> = map
        .episodes
        .into_iter()
        .filter(|assignment| {
            winners.contains(&(
                release.to_owned(),
                LibrarySlot::Episode {
                    show: assignment.show,
                    key: assignment.key,
                },
            ))
        })
        .collect();
    let filtered = EpisodeMap {
        show: map.show,
        episodes,
    };
    show.desired(files, &filtered)
        .map(bakalibrary_layout::DesiredTree::into_entries)
        .map_err(|error| error.to_string())
}
