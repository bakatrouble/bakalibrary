//! Turn matched sidecars into final names: default flags and collisions.

use std::collections::BTreeMap;
use std::path::Path;

use bakalibrary_scan::ScannedFile;
use bakalibrary_schema::FileRole;

use crate::associate::{Options, Rule, SidecarLink};
use crate::language;
use crate::name::{self, TitleScope};

/// A link while names are still being made unique.
pub(crate) struct Planned {
    link: SidecarLink,
    dropped: Vec<String>,
    stem: String,
    extension: String,
}

impl Planned {
    /// Record the video path the link points at.
    pub(crate) fn set_video(&mut self, video: &str) {
        video.clone_into(&mut self.link.video);
    }
}

/// Describe and name one linked sidecar.
pub(crate) fn plan(
    root: &Path,
    file: &ScannedFile,
    video_stem: &str,
    rule: Rule,
    suffix: &str,
    scope: TitleScope,
    folders: &[String],
) -> Planned {
    let name = Path::new(&file.rel_path)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    let mut description = name::describe(suffix, name, folders, None, scope);
    if description.language.is_none() {
        let sniffed = language::sniff_subtitle(root, &file.rel_path, file.role);
        if sniffed.is_some() {
            description = name::describe(suffix, name, folders, sniffed, scope);
        }
    }
    let extension = Path::new(&file.rel_path)
        .extension()
        .and_then(|value| value.to_str())
        .map_or_default(str::to_ascii_lowercase);
    let title = description.titles.first().cloned();
    let link = SidecarLink {
        sidecar: file.rel_path.clone(),
        video: String::new(),
        rule,
        role: file.role,
        language: description.language.clone(),
        title: title.clone(),
        flags: description.flags,
        name: name::jellyfin_name(
            video_stem,
            title.as_deref(),
            description.language.as_deref(),
            description.flags,
            &extension,
        ),
    };
    Planned {
        link,
        dropped: description.dropped,
        stem: video_stem.to_owned(),
        extension,
    }
}

/// Apply defaults, make names unique and return the links.
pub(crate) fn finish(mut planned: Vec<Planned>, options: &Options) -> Vec<SidecarLink> {
    mark_defaults(&mut planned, options);
    resolve_collisions(&mut planned);
    planned.into_iter().map(|entry| entry.link).collect()
}

/// Pick exactly one `default` subtitle per video.
///
/// The configured language order chooses the language. Within it, a `default`
/// word from the source name wins, then a non-forced, non-SDH, full track.
/// Without a configured language that has a track, an explicit `default` word
/// still applies; every other `default` flag is removed.
fn mark_defaults(planned: &mut [Planned], options: &Options) {
    let mut by_video: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, entry) in planned.iter().enumerate() {
        if entry.link.role == FileRole::Subtitle {
            by_video
                .entry(entry.link.video.clone())
                .or_default()
                .push(index);
        }
    }
    for indices in by_video.values() {
        let explicit: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|index| planned[*index].link.flags.default)
            .collect();
        let chosen = configured_subtitle(planned, indices, options).or_else(|| {
            explicit
                .iter()
                .copied()
                .min_by_key(|index| preference(planned, *index))
        });
        for &index in indices {
            let wanted = chosen == Some(index);
            if planned[index].link.flags.default != wanted {
                planned[index].link.flags.default = wanted;
                planned[index].link.name = rebuild(&planned[index]);
            }
        }
    }
}

/// The configured-order pick, if the video has a track in one of the languages.
fn configured_subtitle(planned: &[Planned], indices: &[usize], options: &Options) -> Option<usize> {
    for code in options
        .default_sub_langs
        .iter()
        .filter_map(|code| language::canonical_language(code))
    {
        let chosen = indices
            .iter()
            .copied()
            .filter(|index| planned[*index].link.language.as_deref() == Some(code.as_str()))
            .min_by_key(|index| preference(planned, *index));
        if chosen.is_some() {
            return chosen;
        }
    }
    None
}

/// Order candidates: explicit default, then non-forced, non-SDH, full, path.
fn preference(planned: &[Planned], index: usize) -> (u8, u8, u8, u8, String) {
    let link = &planned[index].link;
    (
        u8::from(!link.flags.default),
        u8::from(link.flags.forced),
        u8::from(link.flags.sdh),
        u8::from(!name::is_full_subtitle(link.title.as_deref())),
        link.sidecar.clone(),
    )
}

/// Make names unique per video: extend the title, then append `#2`, `#3`, ...
fn resolve_collisions(planned: &mut [Planned]) {
    let mut used: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    for entry in planned.iter_mut() {
        let key = (entry.link.video.clone(), entry.link.name.to_lowercase());
        if used.insert(key) {
            continue;
        }
        let extended = name::extend_title(entry.link.title.as_deref(), &entry.dropped);
        let mut attempt = extended.clone();
        let mut number = 2;
        loop {
            let candidate = name::jellyfin_name(
                &entry.stem,
                attempt.as_deref(),
                entry.link.language.as_deref(),
                entry.link.flags,
                &entry.extension,
            );
            let key = (entry.link.video.clone(), candidate.to_lowercase());
            if used.insert(key) {
                entry.link.title = attempt;
                entry.link.name = candidate;
                break;
            }
            attempt = Some(match extended.as_deref() {
                Some(base) => format!("{base} #{number}"),
                None => format!("#{number}"),
            });
            number += 1;
        }
    }
}

fn rebuild(entry: &Planned) -> String {
    name::jellyfin_name(
        &entry.stem,
        entry.link.title.as_deref(),
        entry.link.language.as_deref(),
        entry.link.flags,
        &entry.extension,
    )
}
