//! Text rendering of the offline release report.
//!
//! The format is line based and stable enough to diff: one header line for
//! the source root, then one block per release with the parse summary, the
//! title candidates, every file with its role and parsed episode key, and the
//! sidecar links and orphans. A totals line ends the report.

use std::fmt::Write as _;

use bakalibrary_parse::{EpisodeRange, ParsedRelease, TitleSource};
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{Flags, OrphanReason, Rule};

use super::{ReleaseReport, Report, episode_key, kind_name, role_name};

impl Report {
    /// Render the whole report as text, with a trailing newline.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "root {}", self.root.display());
        for release in &self.releases {
            let _ = writeln!(out);
            render_release(&mut out, release);
        }
        if !self.loose.is_empty() {
            let _ = writeln!(out);
            for file in &self.loose {
                let _ = writeln!(
                    out,
                    "loose {:?} role={}",
                    file.rel_path,
                    role_name(file.role)
                );
            }
        }
        let counts = self.counts();
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "totals releases={} files={} videos={} subtitles={} audio={} fonts={} extras={} \
             images={} ignored={} links={} orphans={}",
            counts.releases,
            counts.files,
            counts.videos,
            counts.subtitles,
            counts.audio,
            counts.fonts,
            counts.extras,
            counts.images,
            counts.ignored,
            counts.links,
            counts.orphans,
        );
        out
    }
}

fn render_release(out: &mut String, report: &ReleaseReport) {
    let release = &report.release;
    let kind = match release.kind {
        bakalibrary_scan::ReleaseKind::Directory => "directory",
        bakalibrary_scan::ReleaseKind::Loose => "loose",
    };
    let _ = writeln!(out, "release {:?} {kind}", release.rel_path);
    let _ = writeln!(out, "  parsed {}", parsed_summary(&report.parsed));
    for title in &report.parsed.titles {
        let _ = writeln!(
            out,
            "  title {:?} {}",
            title.text,
            title_source(title.source)
        );
    }
    for file in &release.files {
        let fallback = if file.role == FileRole::Video {
            report.parsed.season
        } else {
            None
        };
        let key = report
            .keys
            .get(&file.rel_path)
            .and_then(|parsed| episode_key(parsed, fallback))
            .map_or_default(|key| format!(" key={key}"));
        let _ = writeln!(
            out,
            "  file {} {:?}{key}",
            role_name(file.role),
            file.rel_path
        );
    }
    for link in &report.association.links {
        let _ = writeln!(
            out,
            "  link {:?} -> {:?} rule={} role={} lang={} flags={} title={} name={:?}",
            link.sidecar,
            link.video,
            rule_name(link.rule),
            role_name(link.role),
            link.language.as_deref().unwrap_or("-"),
            flags_text(link.flags),
            link.title
                .as_deref()
                .map_or_else(|| "-".to_owned(), |title| format!("{title:?}")),
            link.name,
        );
    }
    for orphan in &report.association.orphans {
        let _ = writeln!(
            out,
            "  orphan {:?} role={} reason={}",
            orphan.sidecar,
            role_name(orphan.role),
            orphan_reason(orphan.reason),
        );
    }
}

fn parsed_summary(parsed: &ParsedRelease) -> String {
    let kind = parsed.kind.map_or("-", kind_name);
    let season = parsed
        .season
        .map_or_else(|| "-".to_owned(), |season| season.to_string());
    let episodes = parsed.episodes.map_or_else(|| "-".to_owned(), episode_span);
    let year = parsed
        .year
        .map_or_else(|| "-".to_owned(), |year| year.to_string());
    let folder_title = parsed
        .folder_title
        .as_deref()
        .map_or_else(|| "-".to_owned(), |title| format!("{title:?}"));
    format!(
        "kind={kind} season={season} episodes={episodes} year={year} \
         folder_title={folder_title}"
    )
}

fn episode_span(range: EpisodeRange) -> String {
    if range.first == range.last {
        range.first.to_string()
    } else {
        format!("{}-{}", range.first, range.last)
    }
}

fn title_source(source: TitleSource) -> &'static str {
    match source {
        TitleSource::Invariant => "invariant",
        TitleSource::Folder => "folder",
        TitleSource::InvariantWithoutSeason => "invariant_without_season",
        TitleSource::FolderWithoutSeason => "folder_without_season",
        TitleSource::InvariantBase => "invariant_base",
        TitleSource::FolderBase => "folder_base",
    }
}

fn rule_name(rule: Rule) -> &'static str {
    match rule {
        Rule::StemPrefix => "stem_prefix",
        Rule::SameStem => "same_stem",
        Rule::EpisodeKey => "episode_key",
        Rule::SingleVideo => "single_video",
    }
}

fn orphan_reason(reason: OrphanReason) -> &'static str {
    match reason {
        OrphanReason::NoVideo => "no_video",
        OrphanReason::ExtraFolder => "extra_folder",
        OrphanReason::Unmatched => "unmatched",
    }
}

fn flags_text(flags: Flags) -> String {
    let set = [
        (flags.default, "default"),
        (flags.forced, "forced"),
        (flags.sdh, "sdh"),
    ];
    let text = set
        .iter()
        .filter(|(set, _)| *set)
        .map(|(_, name)| *name)
        .collect::<Vec<_>>()
        .join(",");
    if text.is_empty() {
        "-".to_owned()
    } else {
        text
    }
}
