//! Release grouping and file roles over a scratch tree.

use bakalibrary_scan::{FolderClass, Release, ReleaseKind, SourceScan};
use bakalibrary_schema::FileRole;

use crate::support::{has_extension, scratch};

fn release<'a>(scan: &'a SourceScan, rel_path: &str) -> &'a Release {
    scan.releases
        .iter()
        .find(|release| release.rel_path == rel_path)
        .unwrap_or_else(|| panic!("release {rel_path}"))
}

fn roles(release: &Release) -> Vec<(&str, FileRole)> {
    release
        .files
        .iter()
        .map(|file| (file.rel_path.as_str(), file.role))
        .collect()
}

#[test]
fn top_level_folders_are_releases_even_when_empty() {
    let scratch = scratch();
    scratch.folder("Empty");
    scratch.touch("Full/episode.mkv");
    let scan = scratch.scan();
    assert_eq!(
        scan.releases
            .iter()
            .map(|release| release.rel_path.as_str())
            .collect::<Vec<_>>(),
        ["Empty", "Full"]
    );
    let empty = release(&scan, "Empty");
    assert_eq!(empty.kind, ReleaseKind::Directory);
    assert!(empty.files.is_empty());
    assert!(!empty.has_video());
    assert!(release(&scan, "Full").has_video());
}

#[test]
fn a_loose_video_takes_the_loose_sidecars_with_it() {
    let scratch = scratch();
    scratch.touch("The.Movie.2023.1080p.mkv");
    scratch.touch("The.Movie.2023.1080p.rus.srt");
    scratch.touch("The.Movie.2023.1080p.nfo");
    scratch.touch("Other.Movie.mkv");
    let scan = scratch.scan();
    assert_eq!(scan.releases.len(), 2);
    let movie = release(&scan, "The.Movie.2023.1080p.mkv");
    assert_eq!(movie.kind, ReleaseKind::Loose);
    assert_eq!(
        roles(movie),
        [
            ("The.Movie.2023.1080p.mkv", FileRole::Video),
            ("The.Movie.2023.1080p.nfo", FileRole::Ignored),
            ("The.Movie.2023.1080p.rus.srt", FileRole::Subtitle),
        ]
    );
    assert!(scan.loose.is_empty());
}

#[test]
fn a_loose_sidecar_without_a_video_stays_loose() {
    let scratch = scratch();
    scratch.touch("Orphan.srt");
    scratch.touch("cert.pem");
    let scan = scratch.scan();
    assert!(scan.releases.is_empty());
    assert_eq!(
        scan.loose
            .iter()
            .map(|file| (file.rel_path.as_str(), file.role))
            .collect::<Vec<_>>(),
        [
            ("Orphan.srt", FileRole::Subtitle),
            ("cert.pem", FileRole::Ignored)
        ]
    );
}

#[test]
fn a_loose_prefix_must_end_at_a_word_boundary() {
    let scratch = scratch();
    scratch.touch("Movie.mkv");
    scratch.touch("MovieNight.srt");
    scratch.touch("Movie - Extra.srt");
    scratch.touch("Movie_2.srt");
    let scan = scratch.scan();
    let movie = release(&scan, "Movie.mkv");
    assert_eq!(
        roles(movie),
        [
            ("Movie - Extra.srt", FileRole::Subtitle),
            ("Movie.mkv", FileRole::Video),
            ("Movie_2.srt", FileRole::Subtitle),
        ]
    );
    assert_eq!(
        scan.loose
            .iter()
            .map(|file| file.rel_path.as_str())
            .collect::<Vec<_>>(),
        ["MovieNight.srt"]
    );
}

#[test]
fn the_longest_video_stem_owns_the_sidecar() {
    let scratch = scratch();
    scratch.touch("Show.mkv");
    scratch.touch("Show Special.mkv");
    scratch.touch("Show Special.rus.srt");
    let scan = scratch.scan();
    assert_eq!(
        roles(release(&scan, "Show Special.mkv")),
        [
            ("Show Special.mkv", FileRole::Video),
            ("Show Special.rus.srt", FileRole::Subtitle),
        ]
    );
    assert_eq!(
        roles(release(&scan, "Show.mkv")),
        [("Show.mkv", FileRole::Video)]
    );
}

#[test]
fn loose_releases_are_sorted_by_path() {
    let scratch = scratch();
    scratch.touch("b.mkv");
    scratch.touch("A.mkv");
    scratch.touch("Folder/episode.mkv");
    let scan = scratch.scan();
    assert_eq!(
        scan.releases
            .iter()
            .map(|release| release.rel_path.as_str())
            .collect::<Vec<_>>(),
        ["A.mkv", "Folder", "b.mkv"]
    );
}

#[test]
fn roles_and_folder_classes_inside_a_release() {
    let scratch = scratch();
    scratch.touch("Show/Show - 01.mkv");
    scratch.touch("Show/Show - 01.ass");
    scratch.touch("Show/RUS Sound/Show - 01.Amediateka.mka");
    scratch.touch("Show/Rus subs/[Wakaba-chan]/Show - 01.ass");
    scratch.touch("Show/NC/Show - NCOP.mkv");
    scratch.touch("Show/Special/Show - 13.mkv");
    scratch.touch("Show/Fonts/font.ttf");
    scratch.touch("Show/poster.png");
    scratch.touch("Show/notes.txt");
    let scan = scratch.scan();
    let show = release(&scan, "Show");
    let files: Vec<(&str, FileRole, FolderClass)> = show
        .files
        .iter()
        .map(|file| (file.rel_path.as_str(), file.role, file.folder))
        .collect();
    assert_eq!(
        files,
        [
            ("Show/Fonts/font.ttf", FileRole::Font, FolderClass::Main),
            (
                "Show/NC/Show - NCOP.mkv",
                FileRole::Extra,
                FolderClass::Extra
            ),
            (
                "Show/RUS Sound/Show - 01.Amediateka.mka",
                FileRole::Audio,
                FolderClass::Sidecar
            ),
            (
                "Show/Rus subs/[Wakaba-chan]/Show - 01.ass",
                FileRole::Subtitle,
                FolderClass::Sidecar
            ),
            ("Show/Show - 01.ass", FileRole::Subtitle, FolderClass::Main),
            ("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            (
                "Show/Special/Show - 13.mkv",
                FileRole::Video,
                FolderClass::Special
            ),
            ("Show/notes.txt", FileRole::Ignored, FolderClass::Main),
            ("Show/poster.png", FileRole::Image, FolderClass::Main),
        ]
    );
    assert_eq!(show.main_videos().count(), 2);
    assert!(show.has_video());
}

#[test]
fn an_extra_counts_as_a_video_but_not_as_a_main_video() {
    let scratch = scratch();
    scratch.touch("Show/NC/Show - NCOP.mkv");
    scratch.touch("Show/NC/Show - NCED.mkv");
    let scan = scratch.scan();
    let show = release(&scan, "Show");
    assert!(show.has_video());
    assert_eq!(show.main_videos().count(), 0);
}

#[test]
fn sub_files_pair_with_their_idx() {
    let scratch = scratch();
    scratch.touch("Movie/paired.sub");
    scratch.touch("Movie/paired.idx");
    scratch.touch("Movie/lonely.sub");
    let scan = scratch.scan();
    let movie = release(&scan, "Movie");
    assert_eq!(
        roles(movie),
        [
            ("Movie/lonely.sub", FileRole::Ignored),
            ("Movie/paired.idx", FileRole::Ignored),
            ("Movie/paired.sub", FileRole::Subtitle),
        ]
    );
}

#[test]
fn ignored_files_are_recorded_with_their_role() {
    let scratch = scratch();
    scratch.touch("Show/.unwanted/Show - 01.mka");
    scratch.touch("Show/Show - 01.mkv");
    let scan = scratch.scan();
    let show = release(&scan, "Show");
    let ignored = show
        .files
        .iter()
        .find(|file| has_extension(&file.rel_path, "mka"))
        .expect("ignored file recorded");
    assert_eq!(ignored.role, FileRole::Ignored);
}

#[test]
fn release_file_lookup_uses_the_root_relative_path() {
    let scratch = scratch();
    scratch.touch("Show/Show - 01.mkv");
    let scan = scratch.scan();
    let show = release(&scan, "Show");
    assert!(show.file("Show/Show - 01.mkv").is_some());
    assert!(show.file("Show - 01.mkv").is_none());
}
