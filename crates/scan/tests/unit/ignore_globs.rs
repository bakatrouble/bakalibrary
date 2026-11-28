//! Ignore globs against a scratch tree.

use bakalibrary_scan::{DEFAULT_IGNORE_GLOBS, IgnoreGlobs, ScanError};
use bakalibrary_schema::FileRole;

use crate::support::scratch;

fn only_release<'a>(
    scan: &'a bakalibrary_scan::SourceScan,
    rel_path: &str,
) -> &'a bakalibrary_scan::Release {
    scan.releases
        .iter()
        .find(|release| release.rel_path == rel_path)
        .unwrap_or_else(|| panic!("release {rel_path}"))
}

#[test]
fn defaults_are_the_planned_globs() {
    assert_eq!(
        DEFAULT_IGNORE_GLOBS,
        &[
            "**/.unwanted/**",
            "**/.*",
            "**/*.parts",
            "**/*.!qB",
            "**/BD menu/**",
            "**/Scan/**",
            "**/*sample*",
        ]
    );
    assert_eq!(IgnoreGlobs::default().patterns().len(), 7);
}

#[test]
fn every_default_glob_ignores_its_files() {
    let scratch = scratch();
    scratch.touch("Show/.unwanted/ignored.mka");
    scratch.touch("Show/.hidden.srt");
    scratch.touch("Show/episode.mkv.parts");
    scratch.touch("Show/episode.mkv.!qB");
    scratch.touch("Show/BD menu/menu.png");
    scratch.touch("Show/Scan/box.png");
    scratch.touch("Show/Show.sample.mkv");
    scratch.touch("Show/episode.mkv");

    let scan = scratch.scan();
    let release = only_release(&scan, "Show");
    assert_eq!(release.files.len(), 8);
    for file in &release.files {
        let expected = if file.rel_path.ends_with("episode.mkv") {
            FileRole::Video
        } else {
            FileRole::Ignored
        };
        assert_eq!(file.role, expected, "{}", file.rel_path);
    }
}

#[test]
fn an_ignored_folder_ignores_everything_below_it() {
    let scratch = scratch();
    scratch.touch(".unwanted/deep/nested/audio.mka");
    scratch.touch("Show/RUS sound/[AniDub]/.unwanted/[Ohys] Show - 01.mka");
    scratch.touch("Show/episode.mkv");

    let scan = scratch.scan();
    let release = only_release(&scan, "Show");
    let ignored = release
        .files
        .iter()
        .find(|file| file.rel_path.contains(".unwanted"))
        .expect("the .unwanted file is recorded");
    assert_eq!(ignored.role, FileRole::Ignored);
    assert!(
        release
            .files
            .iter()
            .all(|file| !file.rel_path.contains("deep/nested")),
        "a root-level ignored folder is not descended into"
    );
}

#[test]
fn matching_is_case_insensitive() {
    let scratch = scratch();
    scratch.touch("Show/EPISODE.MKV.PARTS");
    scratch.touch("Show/SCAN/page.png");
    scratch.touch("Show/.UNWANTED/x.mka");
    scratch.touch("Show/episode.mkv");
    let scan = scratch.scan();
    let release = only_release(&scan, "Show");
    let ignored = release
        .files
        .iter()
        .filter(|file| file.role == FileRole::Ignored)
        .count();
    assert_eq!(ignored, 3);
}

#[test]
fn a_matched_root_folder_is_skipped_entirely() {
    let scratch = scratch();
    scratch.folder("Movie sample pack");
    scratch.touch("Movie sample pack/movie.mkv");
    scratch.touch("Elsewhere/movie.mkv");
    let scan = scratch.scan();
    assert!(
        scan.releases
            .iter()
            .all(|release| release.rel_path != "Movie sample pack")
    );
    assert_eq!(scan.releases.len(), 1);
}

#[test]
fn custom_globs_replace_the_defaults() {
    let scratch = scratch();
    scratch.touch("Show/.unwanted/kept.mka");
    scratch.touch("Show/ignored.mkv");
    scratch.touch("Show/kept.srt");
    let scan = scratch.scan_with_ignore(IgnoreGlobs::new(["**/*.mkv"]));
    let release = only_release(&scan, "Show");
    let roles: Vec<(&str, FileRole)> = release
        .files
        .iter()
        .map(|file| (file.rel_path.as_str(), file.role))
        .collect();
    assert_eq!(
        roles,
        vec![
            ("Show/.unwanted/kept.mka", FileRole::Audio),
            ("Show/ignored.mkv", FileRole::Ignored),
            ("Show/kept.srt", FileRole::Subtitle),
        ]
    );
}

#[test]
fn an_invalid_glob_fails_the_scan() {
    let scratch = scratch();
    scratch.touch("Show/episode.mkv");
    let error = bakalibrary_scan::Scanner::new(&scratch.path)
        .with_ignore(IgnoreGlobs::new(["**["]))
        .scan()
        .expect_err("an invalid glob fails the scan");
    match error {
        ScanError::Glob { pattern, .. } => assert_eq!(pattern, "**["),
        other => panic!("expected a glob error, got {other:?}"),
    }
}
