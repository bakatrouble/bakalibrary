//! The desired entries of one linked release: folders, media symlinks, NFO
//! documents and artwork.
//!
//! [`Movie::desired`] and [`Show::desired`] take the scanned release (its
//! videos and roles) and the sidecar association, plus the matcher's episode
//! map for a show. Paths are relative to the output root; symlink targets are
//! absolute paths into the source tree, as Jellyfin sees them (PLAN section
//! 5.6). The sync stage owns writing and hashing (section 5.7).
//!
//! A show release links only the assignments that are not superseded and that
//! point at this show. A video the episode map did not claim is not linked
//! unless it is an extra, which goes to `extras/` with its own name. A
//! sidecar follows its video: the layout re-roots its Jellyfin name onto the
//! video's library stem, so both stay beside each other.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use bakalibrary_matcher::episode::EpisodeMap;
use bakalibrary_scan::{ReleaseKind, ScannedFile};
use bakalibrary_schema::{DesiredContent, DesiredEntry, FileRole};

use crate::LayoutError;
use crate::item::{Movie, Show};
use crate::naming;
use crate::nfo::{self, SeasonInfo};

/// One release as the layout sees it: where it is, what was scanned and how
/// its sidecars were linked.
#[derive(Clone, Copy, Debug)]
pub struct ReleaseFiles<'a> {
    /// Absolute source root the relative paths start from.
    pub root: &'a Path,
    /// The scanned release; its file paths are relative to `root`.
    pub release: &'a bakalibrary_scan::Release,
    /// Sidecars already linked to their videos.
    pub sidecars: &'a bakalibrary_sidecar::Association,
}

impl ReleaseFiles<'_> {
    /// The absolute source path a root-relative path points at.
    #[must_use]
    pub fn target(&self, root_relative: &str) -> String {
        self.root.join(root_relative).to_string_lossy().into_owned()
    }

    /// A path relative to the release folder as one relative to the root.
    #[must_use]
    pub fn video_rel(&self, release_relative: &str) -> String {
        match self.release.kind {
            ReleaseKind::Directory => {
                if self.release.rel_path.is_empty() {
                    release_relative.to_owned()
                } else {
                    naming::join(&self.release.rel_path, release_relative)
                }
            }
            ReleaseKind::Loose => release_relative.to_owned(),
        }
    }
}

/// The entries of one release, keyed by output path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesiredTree {
    entries: BTreeMap<String, DesiredContent>,
}

impl DesiredTree {
    /// The entries, ordered by path.
    #[must_use]
    pub fn into_entries(self) -> Vec<DesiredEntry> {
        self.entries
            .into_iter()
            .map(|(path, content)| DesiredEntry { path, content })
            .collect()
    }

    fn directory(&mut self, path: &str) {
        self.entries
            .entry(path.to_owned())
            .or_insert(DesiredContent::Directory);
    }

    fn nfo(&mut self, path: String, xml: String) {
        self.entries.insert(path, DesiredContent::Nfo { xml });
    }

    fn image(&mut self, path: String, url: String) {
        self.entries.insert(path, DesiredContent::Image { url });
    }

    fn symlink(&mut self, path: String, target: String) {
        self.entries
            .insert(path, DesiredContent::Symlink { target });
    }

    fn artwork(&mut self, folder: &str, artwork: &crate::artwork::Artwork) {
        for (name, url) in [
            ("poster.jpg", &artwork.poster),
            ("fanart.jpg", &artwork.fanart),
            ("banner.jpg", &artwork.banner),
        ] {
            if let Some(url) = url {
                self.image(naming::join(folder, name), url.clone());
            }
        }
    }
}

impl Movie {
    /// The desired tree of this film's release.
    #[must_use]
    pub fn desired(&self, files: &ReleaseFiles<'_>) -> DesiredTree {
        let mut tree = DesiredTree::default();
        tree.directory(self.library.folder());
        tree.directory(&self.folder);
        tree.nfo(naming::join(&self.folder, "movie.nfo"), self.nfo.clone());
        tree.artwork(&self.folder, &self.artwork);

        let videos: Vec<&ScannedFile> = files.release.main_videos().collect();
        let mut stems: HashMap<String, String> = HashMap::new();
        for (index, video) in videos.iter().enumerate() {
            let stem = if videos.len() == 1 {
                self.stem.clone()
            } else {
                format!("{} - part{}", self.stem, index + 1)
            };
            tree.symlink(
                naming::join(&self.folder, &file_name(&stem, &video.rel_path)),
                files.target(&video.rel_path),
            );
            stems.insert(video.rel_path.clone(), stem);
        }
        for link in &files.sidecars.links {
            if let Some(stem) = stems.get(&link.video) {
                tree.symlink(
                    naming::join(&self.folder, &link.name_for_stem(stem)),
                    files.target(&link.sidecar),
                );
            }
        }
        extras(&mut tree, files, &self.folder);
        tree
    }
}

impl Show {
    /// The desired tree of this show's release.
    ///
    /// # Errors
    ///
    /// A season without TMDB metadata needs a minimal `season.nfo`, which can
    /// fail to serialise.
    pub fn desired(
        &self,
        files: &ReleaseFiles<'_>,
        map: &EpisodeMap,
    ) -> Result<DesiredTree, LayoutError> {
        let mut tree = DesiredTree::default();
        tree.directory(self.library.folder());
        tree.directory(&self.folder);
        tree.nfo(naming::join(&self.folder, "tvshow.nfo"), self.nfo.clone());
        tree.artwork(&self.folder, &self.artwork);

        let mut season_folders: BTreeMap<u32, String> = BTreeMap::new();
        let mut videos: HashMap<String, (String, String)> = HashMap::new();
        for assignment in map
            .episodes
            .iter()
            .filter(|assignment| !assignment.superseded && assignment.show == self.reference)
        {
            let season = assignment.key.season;
            let folder = season_folders
                .entry(season)
                .or_insert_with(|| naming::join(&self.folder, &naming::season_folder(season)))
                .clone();
            let stem = naming::episode_stem(&self.title, assignment.key);
            let video = files.video_rel(&assignment.rel_path);
            tree.symlink(
                naming::join(&folder, &file_name(&stem, &assignment.rel_path)),
                files.target(&video),
            );
            if let Some(episode) = self
                .seasons
                .get(&season)
                .and_then(|season| season.episodes.get(&assignment.key.episode))
            {
                if let Some(xml) = &episode.nfo {
                    tree.nfo(naming::join(&folder, &format!("{stem}.nfo")), xml.clone());
                }
                if let Some(url) = &episode.still {
                    tree.image(
                        naming::join(&folder, &format!("{stem}-thumb.jpg")),
                        url.clone(),
                    );
                }
            }
            videos.insert(video, (folder, stem));
        }

        for (season, folder) in &season_folders {
            tree.directory(folder);
            let (xml, poster) = match self.seasons.get(season) {
                Some(metadata) => (metadata.nfo.clone(), metadata.poster.clone()),
                None => (
                    nfo::season(&SeasonInfo {
                        number: *season,
                        ..SeasonInfo::default()
                    })?,
                    None,
                ),
            };
            tree.nfo(naming::join(folder, "season.nfo"), xml);
            if let Some(url) = poster {
                tree.image(naming::join(folder, "poster.jpg"), url);
            }
        }

        for link in &files.sidecars.links {
            if let Some((folder, stem)) = videos.get(&link.video) {
                tree.symlink(
                    naming::join(folder, &link.name_for_stem(stem)),
                    files.target(&link.sidecar),
                );
            }
        }
        extras(&mut tree, files, &self.folder);
        Ok(tree)
    }
}

/// Link every extra-role file under `<item>/extras/`.
fn extras(tree: &mut DesiredTree, files: &ReleaseFiles<'_>, folder: &str) {
    let extras = files
        .release
        .files
        .iter()
        .filter(|file| file.role == FileRole::Extra);
    for file in extras {
        tree.directory(&naming::join(folder, "extras"));
        let stem = Path::new(&file.rel_path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("extra");
        let extension = extension(&file.rel_path).unwrap_or_else(|| "mkv".to_owned());
        tree.symlink(
            naming::join(
                &naming::join(folder, "extras"),
                &naming::extra_name(stem, &extension),
            ),
            files.target(&file.rel_path),
        );
    }
}

/// `<stem>.<extension>` in the library.
fn file_name(stem: &str, rel_path: &str) -> String {
    format!(
        "{stem}.{}",
        extension(rel_path).unwrap_or_else(|| "mkv".to_owned())
    )
}

fn extension(rel_path: &str) -> Option<String> {
    Path::new(rel_path)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|value| !value.is_empty())
}
