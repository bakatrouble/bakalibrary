//! Golden tests over the media host corpus: release grouping and file roles.

use bakalibrary_scan::{FolderClass, ReleaseKind, SourceScan};
use bakalibrary_schema::FileRole;

use crate::support::{corpus, has_extension};

const ROOTS: [&str; 3] = ["Anime", "Movies", "Series"];

fn files_with(scan: &SourceScan, role: FileRole) -> usize {
    scan.releases
        .iter()
        .flat_map(|release| &release.files)
        .chain(scan.loose.iter())
        .filter(|file| file.role == role)
        .count()
}

#[test]
fn the_fixture_rebuilds_the_corpus() {
    let corpus = corpus();
    assert_eq!(corpus.entries, 2479, "143 folders and 2336 files");
    assert_eq!(corpus.files, 2336);
}

#[test]
fn every_file_gets_the_planned_role() {
    let corpus = corpus();
    let roles = [
        FileRole::Video,
        FileRole::Subtitle,
        FileRole::Audio,
        FileRole::Font,
        FileRole::Extra,
        FileRole::Image,
        FileRole::Ignored,
    ];
    let mut counts = [0_usize; 7];
    for root in ROOTS {
        let scan = corpus.scan(root);
        for (index, role) in roles.iter().enumerate() {
            counts[index] += files_with(&scan, *role);
        }
    }
    assert_eq!(
        counts,
        [685, 814, 264, 50, 19, 296, 208],
        "video, subtitle, audio, font, extra, image, ignored"
    );
    assert_eq!(counts.iter().sum::<usize>(), corpus.files);
}

#[test]
fn the_roles_cover_every_video_extension_in_the_corpus() {
    let corpus = corpus();
    let mut videos = 0;
    for root in ROOTS {
        let scan = corpus.scan(root);
        videos += files_with(&scan, FileRole::Video) + files_with(&scan, FileRole::Extra);
    }
    assert_eq!(videos, 704, "660 mkv, 28 mp4 and 16 ts, none ignored");
}

#[test]
fn releases_are_folders_and_loose_videos() {
    let corpus = corpus();
    let anime = corpus.scan("Anime");
    assert_eq!(anime.releases.len(), 37, "30 folders and 7 loose videos");
    assert_eq!(anime.loose.len(), 1, "the .parts download");

    let movies = corpus.scan("Movies");
    assert_eq!(movies.releases.len(), 16, "4 folders and 12 loose videos");
    assert_eq!(movies.loose.len(), 2, "cert.pem and key.pem");

    let series = corpus.scan("Series");
    assert_eq!(series.releases.len(), 26);
    assert!(series.loose.is_empty());
    assert!(
        series
            .releases
            .iter()
            .all(|release| release.kind == ReleaseKind::Directory)
    );
}

#[test]
fn loose_videos_become_releases_with_their_sidecars() {
    let corpus = corpus();
    let anime = corpus.scan("Anime");
    let boy = anime
        .releases
        .iter()
        .find(|release| release.rel_path == "The.Boy.and.the.Heron.2023.1080p.WEB-DL.Leviafilm.mkv")
        .expect("the loose movie");
    assert_eq!(boy.kind, ReleaseKind::Loose);
    assert_eq!(boy.files.len(), 2, "the video and its subtitle");
    assert_eq!(
        boy.file("The.Boy.and.the.Heron.2023.1080p.WEB-DL.Leviafilm.srt")
            .map(|file| file.role),
        Some(FileRole::Subtitle)
    );

    let parts = anime
        .loose
        .iter()
        .find(|file| has_extension(&file.rel_path, "parts"))
        .expect("the incomplete download");
    assert_eq!(parts.role, FileRole::Ignored);
}

#[test]
fn movie_keys_stay_loose_and_ignored() {
    let corpus = corpus();
    let movies = corpus.scan("Movies");
    let names: Vec<&str> = movies
        .loose
        .iter()
        .map(|file| file.rel_path.as_str())
        .collect();
    assert_eq!(names, ["cert.pem", "key.pem"]);
    assert!(
        movies
            .loose
            .iter()
            .all(|file| file.role == FileRole::Ignored)
    );
}

#[test]
fn nc_videos_are_extras() {
    let corpus = corpus();
    let release = corpus.scan_release("Anime", "Yosuga no Sora [BDRip 1080p x264 FLAC]");
    let nc = release
        .files
        .iter()
        .filter(|file| file.rel_path.contains("/NC/"))
        .collect::<Vec<_>>();
    assert_eq!(nc.len(), 2);
    assert!(nc.iter().all(|file| file.role == FileRole::Extra));
    let bonus = release
        .files
        .iter()
        .filter(|file| file.rel_path.contains("/Bonus/"))
        .collect::<Vec<_>>();
    assert_eq!(bonus.len(), 11, "digests, previews and creditless clips");
    assert!(bonus.iter().all(|file| file.role == FileRole::Extra));
    assert!(release.has_video());
    let videos = release
        .files
        .iter()
        .filter(|file| matches!(file.role, FileRole::Video | FileRole::Extra))
        .count();
    assert_eq!(release.main_videos().count(), videos - 13);
    assert!(
        release
            .files
            .iter()
            .filter(|file| file.role == FileRole::Extra)
            .all(|file| file.folder == FolderClass::Extra)
    );
}

#[test]
fn a_special_folder_holds_main_videos_for_season_zero() {
    let corpus = corpus();
    let release = corpus.scan_release(
        "Anime",
        "[VCB-Studio] Shoujo Kageki Revue Starlight [BDRip 1080p x265 FLAC]",
    );
    let special: Vec<_> = release
        .files
        .iter()
        .filter(|file| file.folder == FolderClass::Special)
        .collect();
    assert_eq!(special.len(), 3);
    assert!(special.iter().all(|file| file.role == FileRole::Video));
}

#[test]
fn sidecar_folders_hold_audio_and_subtitles() {
    let corpus = corpus();
    let release = corpus.scan_release("Anime", "Blame! (Movie) [BDRip 1920x804 x264 FLAC]");
    let audio = release
        .files
        .iter()
        .filter(|file| file.role == FileRole::Audio)
        .collect::<Vec<_>>();
    assert_eq!(audio.len(), 4);
    assert_eq!(
        audio
            .iter()
            .filter(|file| file.folder == FolderClass::Sidecar)
            .count(),
        3,
        "Audio Commentary and Audio are sidecar folders"
    );
    assert_eq!(
        audio
            .iter()
            .filter(|file| file.folder == FolderClass::Main)
            .count(),
        1,
        "the commentary track beside the video"
    );
    let nested_subs = release
        .files
        .iter()
        .filter(|file| file.rel_path.contains("RUS Subs/") && has_extension(&file.rel_path, "ass"))
        .count();
    assert!(nested_subs > 0);
    assert!(
        release
            .files
            .iter()
            .filter(|file| file.rel_path.contains("RUS Subs/"))
            .all(|file| file.folder == FolderClass::Sidecar)
    );
    assert!(
        release
            .files
            .iter()
            .filter(|file| file.rel_path.contains("/fonts/"))
            .all(|file| file.role == FileRole::Font)
    );
}

#[test]
fn ignore_globs_hide_disc_menus_scans_and_partial_downloads() {
    let corpus = corpus();
    let blame = corpus.scan_release("Anime", "Blame! (Movie) [BDRip 1920x804 x264 FLAC]");
    let hidden = blame
        .files
        .iter()
        .filter(|file| file.rel_path.contains("/BD menu/") || file.rel_path.contains("/Scan/"))
        .collect::<Vec<_>>();
    assert_eq!(hidden.len(), 13, "2 menu images and 11 scans");
    assert!(hidden.iter().all(|file| file.role == FileRole::Ignored));

    let gallery = blame
        .files
        .iter()
        .filter(|file| file.rel_path.contains("/Bonus/"))
        .collect::<Vec<_>>();
    assert_eq!(gallery.len(), 296);
    assert!(
        gallery
            .iter()
            .all(|file| file.role == FileRole::Image && file.folder == FolderClass::Extra)
    );

    let gochuumon = corpus.scan_release(
        "Anime",
        "[Ohys-Raws] Gochuumon wa Usagi Desuka 2 [TV-2] [HDTVRip] [720p]",
    );
    let ignored = gochuumon
        .files
        .iter()
        .filter(|file| file.role == FileRole::Ignored)
        .collect::<Vec<_>>();
    assert_eq!(ignored.len(), 2, "the two .unwanted audio files");
    assert!(
        ignored
            .iter()
            .all(|file| file.rel_path.contains(".unwanted"))
    );
}

#[test]
fn a_movie_release_owns_all_of_its_external_audio() {
    let corpus = corpus();
    let tremors = corpus.scan_release("Movies", "Tremors (1990) BDRip 1080p");
    assert_eq!(
        tremors
            .files
            .iter()
            .filter(|file| file.role == FileRole::Video)
            .count(),
        1
    );
    assert_eq!(
        tremors
            .files
            .iter()
            .filter(|file| file.role == FileRole::Audio)
            .count(),
        16
    );
    assert!(
        tremors
            .files
            .iter()
            .all(|file| file.folder == FolderClass::Main)
    );
}

#[test]
fn subtitle_only_releases_have_no_video() {
    let corpus = corpus();
    for (root, rel) in [
        ("Anime", "Bishounen Tanteidan"),
        ("Anime", "[VCB-Studio] Paprika"),
        ("Anime", "Welcome to the NHK [DVDRip 1280x720 x264 FLAC]"),
        (
            "Series",
            "How.to.Sell.Drugs.Online.Fast.S03.1080p.WEB-DL.Rus.Eng",
        ),
    ] {
        let release = corpus.scan_release(root, rel);
        assert!(!release.has_video(), "{rel}");
        assert!(
            release
                .files
                .iter()
                .all(|file| matches!(file.role, FileRole::Subtitle | FileRole::Ignored)),
            "{rel}"
        );
    }
    assert_eq!(
        corpus
            .scan_release("Anime", "Bishounen Tanteidan")
            .files
            .len(),
        24
    );
}

#[test]
fn an_empty_release_is_listed() {
    let corpus = corpus();
    let release = corpus.scan_release("Series", "Westworld (Season 1) 1080p WEBRip");
    assert!(release.files.is_empty());
    assert!(!release.has_video());
}

#[test]
fn a_series_subtitles_folder_is_a_sidecar_folder() {
    let corpus = corpus();
    let hannibal = corpus.scan_release("Series", "Hannibal.S03.1080p.HDTV.Rus.Eng.CasStudio");
    let nested: Vec<_> = hannibal
        .files
        .iter()
        .filter(|file| file.rel_path.contains("/Subtitles/"))
        .collect();
    assert_eq!(nested.len(), 22);
    assert!(
        nested
            .iter()
            .all(|file| file.role == FileRole::Subtitle && file.folder == FolderClass::Sidecar)
    );
    let top_level = hannibal
        .files
        .iter()
        .filter(|file| {
            !file.rel_path.contains("/Subtitles/") && has_extension(&file.rel_path, "srt")
        })
        .collect::<Vec<_>>();
    assert_eq!(top_level.len(), 22);
    assert!(
        top_level
            .iter()
            .all(|file| file.folder == FolderClass::Main)
    );
}

#[test]
fn one_series_folder_holds_every_season() {
    let corpus = corpus();
    let mentalist = corpus.scan_release("Series", "720p");
    assert_eq!(mentalist.kind, ReleaseKind::Directory);
    for season in 1..=7 {
        assert!(
            mentalist
                .files
                .iter()
                .any(|file| file.rel_path.starts_with(&format!("720p/s0{season}/"))),
            "season {season}"
        );
    }
    assert!(
        mentalist
            .files
            .iter()
            .filter(|file| file.role == FileRole::Ignored)
            .all(|file| has_extension(&file.rel_path, "nfo"))
    );
}

#[test]
fn the_scan_and_a_single_release_scan_agree() {
    let corpus = corpus();
    let scan = corpus.scan("Series");
    for release in &scan.releases {
        let single = corpus.scan_release("Series", &release.rel_path);
        assert_eq!(&single, release, "{}", release.rel_path);
    }
}
