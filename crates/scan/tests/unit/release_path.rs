//! Mapping a root-relative path to its release, for the watcher.

use std::fs;
use std::path::Path;

use bakalibrary_scan::Scanner;

use crate::support::scratch;

fn release_of(root: &Path, rel: &str) -> Option<String> {
    Scanner::new(root)
        .release_path(Path::new(rel))
        .expect("release path")
}

#[test]
fn a_path_inside_a_release_folder_maps_to_its_first_component() {
    let scratch = scratch();
    scratch.folder("Show");
    scratch.touch("Show/Season 1/Episode 1.mkv");
    assert_eq!(
        release_of(&scratch.path, "Show/Season 1/Episode 1.mkv").as_deref(),
        Some("Show")
    );
    assert_eq!(release_of(&scratch.path, "Show").as_deref(), Some("Show"));
}

#[test]
fn a_loose_sidecar_maps_to_the_video_with_its_stem() {
    let scratch = scratch();
    scratch.touch("Film.mkv");
    scratch.touch("Film.rus.srt");
    assert_eq!(
        release_of(&scratch.path, "Film.rus.srt").as_deref(),
        Some("Film.mkv")
    );
    assert_eq!(
        release_of(&scratch.path, "Film.mkv").as_deref(),
        Some("Film.mkv")
    );
}

#[test]
fn a_removed_loose_sidecar_still_maps_to_the_surviving_video() {
    let scratch = scratch();
    scratch.touch("Film.mkv");
    let gone = scratch.path.join("Film.rus.srt");
    fs::write(&gone, b"subs").unwrap();
    fs::remove_file(&gone).unwrap();
    assert_eq!(
        release_of(&scratch.path, "Film.rus.srt").as_deref(),
        Some("Film.mkv")
    );
}

#[test]
fn a_removed_release_folder_still_maps_by_its_name() {
    let scratch = scratch();
    assert_eq!(
        release_of(&scratch.path, "The.Boy.and.the.Heron.2023.1080p").as_deref(),
        Some("The.Boy.and.the.Heron.2023.1080p")
    );
}

#[test]
fn a_stray_sidecar_without_a_video_maps_to_nothing() {
    let scratch = scratch();
    scratch.touch("stray.rus.srt");
    assert_eq!(release_of(&scratch.path, "stray.rus.srt"), None);
}

#[test]
fn hidden_entries_are_ignored() {
    let scratch = scratch();
    scratch.folder(".library");
    scratch.touch(".library/Movies/Film.mkv");
    assert_eq!(release_of(&scratch.path, ".library/Movies/Film.mkv"), None);
    assert_eq!(release_of(&scratch.path, ".library"), None);
}
