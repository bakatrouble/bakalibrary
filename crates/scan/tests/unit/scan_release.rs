//! Rescanning one release for the dirty-release queue.

use std::path::Path;

use bakalibrary_scan::{ReleaseKind, ScanError, Scanner};
use bakalibrary_schema::FileRole;

use crate::support::scratch;

#[test]
fn scans_a_folder_release() {
    let scratch = scratch();
    scratch.touch("Show/Show - 01.mkv");
    scratch.touch("Other/Other - 01.mkv");
    let release = Scanner::new(&scratch.path)
        .scan_release(Path::new("Show"))
        .expect("folder release");
    assert_eq!(release.rel_path, "Show");
    assert_eq!(release.kind, ReleaseKind::Directory);
    assert_eq!(release.files.len(), 1);
    assert_eq!(release.files[0].rel_path, "Show/Show - 01.mkv");
}

#[test]
fn scans_a_loose_video_with_its_sidecars() {
    let scratch = scratch();
    scratch.touch("Movie.mkv");
    scratch.touch("Movie.rus.srt");
    let release = Scanner::new(&scratch.path)
        .scan_release(Path::new("Movie.mkv"))
        .expect("loose release");
    assert_eq!(release.kind, ReleaseKind::Loose);
    assert_eq!(release.rel_path, "Movie.mkv");
    assert_eq!(release.files.len(), 2);
}

#[test]
fn a_loose_sidecar_returns_the_release_it_belongs_to() {
    let scratch = scratch();
    scratch.touch("Movie.mkv");
    scratch.touch("Movie.rus.srt");
    let release = Scanner::new(&scratch.path)
        .scan_release(Path::new("Movie.rus.srt"))
        .expect("sidecar resolves its release");
    assert_eq!(release.rel_path, "Movie.mkv");
    assert!(release.file("Movie.rus.srt").is_some());
}

#[test]
fn refuses_parent_paths() {
    let scratch = scratch();
    scratch.touch("Show/episode.mkv");
    let error = Scanner::new(&scratch.path)
        .scan_release(Path::new("../Show"))
        .expect_err("parent path");
    assert!(matches!(error, ScanError::InvalidReleasePath(_)));
}

#[test]
fn refuses_absolute_paths() {
    let scratch = scratch();
    scratch.touch("Show/episode.mkv");
    let error = Scanner::new(&scratch.path)
        .scan_release(Path::new("/etc"))
        .expect_err("absolute path");
    assert!(matches!(error, ScanError::InvalidReleasePath(_)));
}

#[test]
fn refuses_a_missing_release() {
    let scratch = scratch();
    let error = Scanner::new(&scratch.path)
        .scan_release(Path::new("Nope"))
        .expect_err("missing release");
    assert!(matches!(error, ScanError::NotARelease(path) if path == "Nope"));
}

#[test]
fn refuses_a_folder_inside_a_release() {
    let scratch = scratch();
    scratch.touch("Show/Season 1/Show - 01.mkv");
    let error = Scanner::new(&scratch.path)
        .scan_release(Path::new("Show/Season 1"))
        .expect_err("nested folder");
    assert!(matches!(error, ScanError::NotARelease(_)));
}

#[test]
fn refuses_a_loose_file_that_belongs_to_no_video() {
    let scratch = scratch();
    scratch.touch("Orphan.srt");
    let error = Scanner::new(&scratch.path)
        .scan_release(Path::new("Orphan.srt"))
        .expect_err("orphan sidecar");
    assert!(matches!(error, ScanError::NotARelease(_)));
}

#[test]
fn refuses_an_ignored_root_folder() {
    let scratch = scratch();
    scratch.touch("Movie sample pack/movie.mkv");
    let error = Scanner::new(&scratch.path)
        .scan_release(Path::new("Movie sample pack"))
        .expect_err("ignored folder");
    assert!(matches!(error, ScanError::NotARelease(_)));
}

#[test]
fn a_missing_root_is_an_error() {
    let scratch = scratch();
    let error = Scanner::new(scratch.path.join("absent"))
        .scan()
        .expect_err("missing root");
    assert!(matches!(error, ScanError::NotADirectory(_)));
}

#[test]
fn a_root_that_is_a_file_is_an_error() {
    let scratch = scratch();
    scratch.touch("file.mkv");
    let error = Scanner::new(scratch.path.join("file.mkv"))
        .scan()
        .expect_err("file root");
    assert!(matches!(error, ScanError::NotADirectory(_)));
}

#[test]
fn symlinks_at_the_root_are_recorded_and_not_followed() {
    let scratch = scratch();
    scratch.folder("Outside");
    scratch.touch("Outside/secret.mkv");
    let link = scratch.path.join("link.mkv");
    std::os::unix::fs::symlink(scratch.path.join("Outside/secret.mkv"), &link).expect("symlink");
    let scan = scratch.scan();
    let file = scan
        .loose
        .iter()
        .find(|file| file.rel_path == "link.mkv")
        .expect("symlink recorded");
    assert_eq!(file.role, FileRole::Ignored);
    assert!(
        scan.releases
            .iter()
            .all(|release| release.rel_path != "Outside/secret.mkv")
    );
}
