//! The offline release report: roles, parsed keys, links and the corpus runs.
//!
//! Every test builds a tree in a temporary folder, so nothing outside the
//! process is read. The corpus test rebuilds the media host path list from the scan
//! crate's fixture, the same one the scan and sidecar golden tests use.

use std::path::Path;

use bakalibrary::inspect::{InspectError, Report};
use bakalibrary_scan::ReleaseKind;
use bakalibrary_schema::FileRole;

use crate::support::{Scratch, corpus, scratch};

fn show_tree() -> Scratch {
    let scratch = scratch();
    for file in [
        "Show S01/Show - 01.mkv",
        "Show S01/Show - 02.mkv",
        "Show S01/Show - 01.rus.srt",
        "Show S01/RUS Subs/Show - 02.ass",
        "Show S01/RUS Sound/Show - 01.mka",
        "Show S01/NC/Show - NCOP.mkv",
        "Show S01/fonts/Show.ttf",
        "Show S01/cover.png",
        "Show S01/notes.txt",
    ] {
        scratch.touch(file);
    }
    scratch
}

#[test]
fn the_report_covers_roles_keys_and_links() {
    let scratch = show_tree();
    let report = Report::load(&scratch.path, None).expect("report");
    assert_roles(&report);
    assert_release(&report);
    assert_rendered(&report.render());
}

fn assert_roles(report: &Report) {
    let counts = report.counts();
    assert_eq!(counts.releases, 1);
    assert_eq!(counts.files, 9);
    assert_eq!(counts.videos, 2);
    assert_eq!(counts.subtitles, 2);
    assert_eq!(counts.audio, 1);
    assert_eq!(counts.fonts, 1);
    assert_eq!(counts.extras, 1);
    assert_eq!(counts.images, 1);
    assert_eq!(counts.ignored, 1);
    assert_eq!(counts.links, 3);
    assert_eq!(counts.orphans, 0);
}

fn assert_release(report: &Report) {
    let release = &report.releases[0];
    assert_eq!(release.release.rel_path, "Show S01");
    assert_eq!(release.release.kind, ReleaseKind::Directory);
    assert_eq!(release.parsed.season, Some(1));
    assert_eq!(
        release.association.links.first().map(|link| link.rule),
        Some(bakalibrary_sidecar::Rule::StemPrefix)
    );
}

fn assert_rendered(text: &str) {
    for line in [
        "  file video \"Show S01/Show - 01.mkv\" key=s01e01",
        "  file subtitle \"Show S01/Show - 01.rus.srt\"",
        "  file extra \"Show S01/NC/Show - NCOP.mkv\"",
        "  file ignored \"Show S01/notes.txt\"",
        "  link \"Show S01/RUS Sound/Show - 01.mka\" -> \"Show S01/Show - 01.mkv\" \
         rule=stem_prefix role=audio lang=rus flags=- title=- name=\"Show - 01.rus.mka\"",
        "totals releases=1 files=9 videos=2 subtitles=2 audio=1 fonts=1 extras=1 images=1 \
         ignored=1 links=3 orphans=0",
    ] {
        assert!(
            text.lines().any(|actual| actual == line),
            "missing {line:?}: {text}"
        );
    }
    assert!(text.starts_with("root "), "root header: {text}");
}

#[test]
fn one_release_is_reported_through_its_root() {
    let scratch = show_tree();
    scratch.touch("Other Show/Other - 01.mkv");

    let relative = Report::load(Path::new("Show S01"), Some(&scratch.path)).expect("relative");
    assert_eq!(relative.root, scratch.path);
    assert_eq!(relative.releases.len(), 1);
    assert_eq!(relative.releases[0].release.rel_path, "Show S01");
    assert!(relative.loose.is_empty());

    let absolute = scratch.path.join("Show S01");
    let by_path = Report::load(&absolute, Some(&scratch.path)).expect("absolute path");
    assert_eq!(by_path.releases.len(), 1);
    assert_eq!(by_path.releases[0], relative.releases[0]);
}

#[test]
fn the_root_itself_can_be_named_with_root() {
    let scratch = show_tree();
    let report = Report::load(Path::new("."), Some(&scratch.path)).expect("root");
    assert_eq!(report.releases.len(), 1);
}

#[test]
fn a_loose_file_names_its_release() {
    let scratch = scratch();
    scratch.touch("Loose.Movie.2020.mkv");
    scratch.touch("Loose.Movie.2020.rus.srt");

    let file = scratch.path.join("Loose.Movie.2020.mkv");
    let report = Report::load(&file, None).expect("loose report");
    assert_eq!(report.releases.len(), 1);
    assert_eq!(report.releases[0].release.kind, ReleaseKind::Loose);
    assert_eq!(report.counts().links, 1);
    assert!(
        report
            .render()
            .contains("release \"Loose.Movie.2020.mkv\" loose")
    );
}

#[test]
fn an_empty_root_reports_zero_totals() {
    let scratch = scratch();
    let report = Report::load(&scratch.path, None).expect("empty root");
    assert!(report.releases.is_empty());
    assert_eq!(report.counts().files, 0);
    assert!(report.render().ends_with(
        "totals releases=0 files=0 videos=0 subtitles=0 audio=0 fonts=0 extras=0 images=0 \
         ignored=0 links=0 orphans=0\n"
    ));
}

#[test]
fn an_absolute_path_outside_the_root_is_refused() {
    let error = Report::load(Path::new("/tmp/elsewhere"), Some(Path::new("/tmp/root")))
        .expect_err("outside root");
    assert!(matches!(error, InspectError::OutsideRoot { .. }));
}

#[test]
fn the_corpus_totals_match_the_scan_golden_counts() {
    let corpus = corpus();
    let mut totals = bakalibrary::inspect::Counts::default();
    for root in ["Anime", "Movies", "Series"] {
        let report = Report::load(&corpus.path.join(root), None).expect("corpus root");
        let counts = report.counts();
        check_release_invariants(&report);
        totals.releases += counts.releases;
        totals.files += counts.files;
        totals.videos += counts.videos;
        totals.subtitles += counts.subtitles;
        totals.audio += counts.audio;
        totals.fonts += counts.fonts;
        totals.extras += counts.extras;
        totals.images += counts.images;
        totals.ignored += counts.ignored;
        totals.links += counts.links;
        totals.orphans += counts.orphans;
    }
    assert_eq!(totals.releases, 79, "37 anime, 16 movies, 26 series");
    assert_eq!(totals.files, 2336);
    assert_eq!(totals.videos, 685);
    assert_eq!(totals.subtitles, 814);
    assert_eq!(totals.audio, 264);
    assert_eq!(totals.fonts, 50);
    assert_eq!(totals.extras, 19);
    assert_eq!(totals.images, 296);
    assert_eq!(totals.ignored, 208);
    assert_eq!(totals.links, 984);
    assert_eq!(totals.orphans, 94);
    assert_eq!(
        totals.files,
        totals.videos
            + totals.subtitles
            + totals.audio
            + totals.fonts
            + totals.extras
            + totals.images
            + totals.ignored
    );
}

/// Every link points at a file of its release, and every video has a key.
fn check_release_invariants(report: &Report) {
    for entry in &report.releases {
        for link in &entry.association.links {
            assert!(
                entry.release.file(&link.sidecar).is_some(),
                "link sidecar {} is not in {}",
                link.sidecar,
                entry.release.rel_path
            );
            assert!(
                entry
                    .release
                    .file(&link.video)
                    .is_some_and(|file| file.role == FileRole::Video),
                "link video {} is not a main video of {}",
                link.video,
                entry.release.rel_path
            );
        }
        for orphan in &entry.association.orphans {
            assert!(entry.release.file(&orphan.sidecar).is_some());
        }
        let videos = entry
            .release
            .files
            .iter()
            .filter(|file| matches!(file.role, FileRole::Video | FileRole::Extra))
            .count();
        let main = entry
            .release
            .files
            .iter()
            .filter(|file| file.role == FileRole::Video)
            .count();
        assert_eq!(entry.keys.len(), videos, "{}", entry.release.rel_path);
        assert_eq!(entry.parsed.files.len(), main, "{}", entry.release.rel_path);
    }
}
