//! Golden tests over every video in the media host corpus.
//!
//! `parse-videos.txt` records what every video parses to, and
//! `parse-releases.txt` the release-level season, kind and title candidates.
//! Both are compared as a whole, so one changed parse shows up as a diff.
//!
//! Regenerate after a deliberate parser change with
//! `BAKALIBRARY_UPDATE_GOLDEN=1 cargo test -p bakalibrary-parse`, then read the
//! diff before committing it.

use std::fs;

use bakalibrary_parse::{KindHint, ParsedRelease, parse_name, parse_release};
use bakalibrary_scan::ReleaseKind;

use crate::support::{CorpusRelease, corpus, fixture};

fn video_golden() -> String {
    let mut lines = Vec::new();
    for release in &corpus().releases {
        let refs: Vec<&str> = release.videos.iter().map(String::as_str).collect();
        let parsed = parse_release(&release.rel_path, &refs);
        for file in &parsed.files {
            lines.push(video_line(&full_path(release, &file.rel_path), &file.name));
        }
        for extra in &release.extras {
            let name = parse_name(extra);
            lines.push(video_line(&full_path(release, extra), &name));
        }
    }
    lines.sort();
    lines.join("\n") + "\n"
}

fn video_line(path: &str, name: &bakalibrary_parse::ParsedName) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}",
        path,
        name.title.as_deref().unwrap_or("-"),
        name.season
            .map_or_else(|| "-".to_owned(), |season| season.to_string()),
        name.episode
            .map_or_else(|| "-".to_owned(), |episode| episode.to_string()),
        kind_label(name.kind)
    )
}

fn release_golden() -> String {
    let mut lines = Vec::new();
    for release in &corpus().releases {
        let refs: Vec<&str> = release.videos.iter().map(String::as_str).collect();
        let parsed = parse_release(&release.rel_path, &refs);
        lines.push(release_line(release, &parsed));
    }
    lines.sort();
    lines.join("\n") + "\n"
}

fn release_line(release: &CorpusRelease, parsed: &ParsedRelease) -> String {
    let titles: Vec<&str> = parsed
        .titles
        .iter()
        .map(|title| title.normalized.as_str())
        .collect();
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}",
        release.rel_path,
        parsed
            .season
            .map_or_else(|| "-".to_owned(), |season| season.to_string()),
        parsed
            .year
            .map_or_else(|| "-".to_owned(), |year| year.to_string()),
        kind_label(parsed.kind),
        parsed.folder_title.as_deref().unwrap_or("-"),
        titles.join(" | ")
    )
}

fn full_path(release: &CorpusRelease, name: &str) -> String {
    match release.kind {
        ReleaseKind::Directory => format!("{}/{}", release.rel_path, name),
        ReleaseKind::Loose => release.rel_path.clone(),
    }
}

fn kind_label(kind: Option<KindHint>) -> &'static str {
    match kind {
        Some(KindHint::Movie) => "movie",
        Some(KindHint::Episode) => "episode",
        Some(KindHint::Extra) => "extra",
        None => "-",
    }
}

fn check(name: &str, actual: String) {
    let path = fixture(name);
    if std::env::var_os("BAKALIBRARY_UPDATE_GOLDEN").is_some() {
        fs::write(&path, actual).expect("write golden file");
        return;
    }
    let expected = fs::read_to_string(&path).expect("read golden file");
    assert_eq!(actual, expected, "golden file {name} changed");
}

#[test]
fn every_video_matches_the_golden_file() {
    check("parse-videos.txt", video_golden());
}

#[test]
fn every_release_matches_the_golden_file() {
    check("parse-releases.txt", release_golden());
}

#[test]
fn every_video_has_a_title() {
    let mut missing = Vec::new();
    for release in &corpus().releases {
        let refs: Vec<&str> = release.videos.iter().map(String::as_str).collect();
        for file in parse_release(&release.rel_path, &refs).files {
            if file.name.title.is_none() {
                missing.push(format!("{}/{}", release.rel_path, file.rel_path));
            }
        }
    }
    assert!(missing.is_empty(), "videos without a title: {missing:#?}");
}

#[test]
fn the_sample_seasons_are_read() {
    let expected = [
        (
            "Anime/[VCB-Studio] Kaguya-sama wa Kokurasetai S2 [BDRip 1080p x265 FLAC]",
            Some(2),
        ),
        ("Anime/Re Zero III", Some(3)),
        (
            "Anime/[Ohys-Raws] Gochuumon wa Usagi Desuka 2 [TV-2] [HDTVRip] [720p]",
            Some(2),
        ),
        (
            "Series/Мир Дикого Запада. 3 сезон. 2020. BDRip. 1080p",
            Some(3),
        ),
        ("Series/The_Walking_Dead_(s10)_1080p", Some(10)),
        ("Series/LDR", None),
        ("Movies/Tremors (1990) BDRip 1080p", None),
    ];
    for (rel_path, season) in expected {
        let release = corpus()
            .releases
            .iter()
            .find(|release| release.rel_path == rel_path)
            .unwrap_or_else(|| panic!("release {rel_path} is in the corpus"));
        let refs: Vec<&str> = release.videos.iter().map(String::as_str).collect();
        let parsed = parse_release(&release.rel_path, &refs);
        assert_eq!(parsed.season, season, "{rel_path}");
    }
}

#[test]
fn the_sample_years_are_read() {
    let expected = [
        ("Anime/Chou Kaguya-hime [WEB-DL 1080p]", Some(2026)),
        ("Movies/Tremors (1990) BDRip 1080p", Some(1990)),
        (
            "Series/Taxi.Driver.2021.S01.KOREAN.1080p.WEB-DL.AAC2.0.x264",
            Some(2021),
        ),
        ("Series/LDR", None),
    ];
    for (rel_path, year) in expected {
        let release = corpus()
            .releases
            .iter()
            .find(|release| release.rel_path == rel_path)
            .unwrap_or_else(|| panic!("release {rel_path} is in the corpus"));
        let refs: Vec<&str> = release.videos.iter().map(String::as_str).collect();
        assert_eq!(
            parse_release(&release.rel_path, &refs).year,
            year,
            "{rel_path}"
        );
    }
}

#[test]
fn the_source_root_does_not_decide_the_kind() {
    let helluva = corpus()
        .releases
        .iter()
        .find(|release| release.rel_path == "Movies/Helluva.Boss.S01.WEBRip.1080p.NewStation")
        .expect("Helluva Boss is in the Movie root");
    let refs: Vec<&str> = helluva.videos.iter().map(String::as_str).collect();
    assert_eq!(
        parse_release(&helluva.rel_path, &refs).kind,
        Some(KindHint::Episode)
    );
}

#[test]
fn the_corpus_still_holds_every_video() {
    let videos: usize = corpus()
        .releases
        .iter()
        .map(|release| release.videos.len() + release.extras.len())
        .sum();
    assert_eq!(videos, 704, "685 main videos and 19 extras");
}
