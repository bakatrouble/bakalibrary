//! Track descriptions, flags, languages and Jellyfin names.

use bakalibrary_scan::FolderClass;
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{Flags, associate};

use crate::support::{Scratch, file, link, options, plain, release};

fn subtitle(rel_path: &str) -> bakalibrary_scan::ScannedFile {
    file(rel_path, FileRole::Subtitle, FolderClass::Main)
}

#[test]
fn a_folder_group_names_an_audio_track() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Movie/RUS Sound [Eladiel]/Movie.mka",
                FileRole::Audio,
                FolderClass::Sidecar,
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/RUS Sound [Eladiel]/Movie.mka");
    assert_eq!(link.title.as_deref(), Some("Eladiel"));
    assert_eq!(link.language.as_deref(), Some("rus"));
    assert_eq!(link.name, "Movie.Eladiel.rus.mka");
}

#[test]
fn a_group_in_the_suffix_and_in_the_folder_is_not_repeated() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle(
                "Movie/RUS Subs/Stan WarHammer & Nesitach/Movie.(RUS) Stan WarHammer & Nesitach.ass",
            ),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(
        &association,
        "Movie/RUS Subs/Stan WarHammer & Nesitach/Movie.(RUS) Stan WarHammer & Nesitach.ass",
    );
    assert_eq!(link.title.as_deref(), Some("Stan WarHammer & Nesitach"));
    assert_eq!(link.language.as_deref(), Some("rus"));
    assert_eq!(link.name, "Movie.Stan WarHammer & Nesitach.rus.ass");
}

#[test]
fn a_link_is_renamed_onto_the_library_stem() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/RUS Subs/Show - 01.rus.forced.ass"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Show/RUS Subs/Show - 01.rus.forced.ass");
    assert_eq!(link.name, "Show - 01.rus.forced.ass");
    assert_eq!(
        link.name_for_stem("Show S01E01"),
        "Show S01E01.rus.forced.ass"
    );
}

#[test]
fn signs_are_rewritten_to_forced() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show - 02.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show - 03.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show - 04.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.signs.rus.ass"),
            subtitle("Show/Show - 02.надписи.rus.ass"),
            subtitle("Show/Show - 03.songs.rus.ass"),
            subtitle("Show/Show - 04.foreign.rus.ass"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    for (episode, word) in [(1, "signs"), (2, "надписи"), (3, "songs"), (4, "foreign")] {
        let link = link(
            &association,
            &format!("Show/Show - 0{episode}.{word}.rus.ass"),
        )
        .clone();
        assert_eq!(link.title, None, "{word} stayed in the title");
        assert!(link.flags.forced, "{word} did not set forced");
        assert_eq!(link.name, format!("Show - 0{episode}.rus.forced.ass"));
    }
}

#[test]
fn a_default_word_sets_the_default_flag() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Movie.default.eng.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/Movie.default.eng.srt");
    assert!(link.flags.default);
    assert_eq!(link.title, None);
    assert_eq!(link.name, "Movie.eng.default.srt");
}

#[test]
fn sdh_words_set_the_hearing_impaired_flag() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Movie.sdh.eng.srt"),
            subtitle("Movie/Movie.cc.jpn.srt"),
            subtitle("Movie/Movie.hi.rus.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    for (flag, language) in [("sdh", "eng"), ("cc", "jpn"), ("hi", "rus")] {
        let name = format!("Movie/Movie.{flag}.{language}.srt");
        let link = link(&association, &name).clone();
        assert!(link.flags.sdh, "{flag} does not set sdh");
        assert_eq!(link.title, None, "{flag} stayed in the title");
        assert_eq!(link.name, format!("Movie.{language}.sdh.srt"));
    }
}

#[test]
fn the_default_subtitle_follows_the_language_order() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.forced.rus.ass"),
            subtitle("Show/Show - 01.полные.rus.srt"),
            subtitle("Show/Show - 01.full.eng.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &options());
    let full = link(&association, "Show/Show - 01.полные.rus.srt").clone();
    let forced = link(&association, "Show/Show - 01.forced.rus.ass").clone();
    let english = link(&association, "Show/Show - 01.full.eng.srt").clone();
    assert!(full.flags.default);
    assert!(!forced.flags.default);
    assert!(!english.flags.default);
    assert_eq!(full.name, "Show - 01.полные.rus.default.srt");
}

#[test]
fn the_default_falls_back_to_the_next_language() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.full.eng.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &options());
    let link = link(&association, "Show/Show - 01.full.eng.srt");
    assert!(link.flags.default);
    assert_eq!(link.name, "Show - 01.full.eng.default.srt");
}

#[test]
fn a_source_default_does_not_add_a_second_default() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.default.eng.srt"),
            subtitle("Show/Show - 01.rus.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &options());
    let defaults: Vec<&str> = association
        .links
        .iter()
        .filter(|link| link.flags.default)
        .map(|link| link.sidecar.as_str())
        .collect();
    assert_eq!(defaults, ["Show/Show - 01.rus.srt"]);
    assert_eq!(
        link(&association, "Show/Show - 01.default.eng.srt").name,
        "Show - 01.eng.srt"
    );
}

#[test]
fn an_explicit_default_survives_without_a_configured_language() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.default.eng.srt"),
            subtitle("Show/Show - 01.rus.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert!(
        link(&association, "Show/Show - 01.default.eng.srt")
            .flags
            .default
    );
    assert!(!link(&association, "Show/Show - 01.rus.srt").flags.default);
}

#[test]
fn an_audio_track_never_becomes_the_default_subtitle() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show - 01.rus.mka", FileRole::Audio, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert!(!link(&association, "Show/Show - 01.rus.mka").flags.default);
}

#[test]
fn iso_codes_are_written_as_639_2_b() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Movie.deu.A.srt"),
            subtitle("Movie/Movie.de.B.srt"),
            subtitle("Movie/Movie.uk.C.srt"),
            subtitle("Movie/Movie.jpn.D.ass"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert_eq!(
        link(&association, "Movie/Movie.deu.A.srt")
            .language
            .as_deref(),
        Some("ger")
    );
    assert_eq!(
        link(&association, "Movie/Movie.de.B.srt")
            .language
            .as_deref(),
        Some("ger")
    );
    assert_eq!(
        link(&association, "Movie/Movie.uk.C.srt")
            .language
            .as_deref(),
        Some("ukr")
    );
    assert_eq!(
        link(&association, "Movie/Movie.jpn.D.ass")
            .language
            .as_deref(),
        Some("jpn")
    );
    assert_eq!(
        link(&association, "Movie/Movie.de.B.srt").name,
        "Movie.B.ger.srt"
    );
}

#[test]
fn aliases_are_read_when_no_iso_token_matches() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Movie.jap.srt"),
            subtitle("Movie/Русские/Movie.ass"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert_eq!(
        link(&association, "Movie/Movie.jap.srt")
            .language
            .as_deref(),
        Some("jpn")
    );
    assert_eq!(
        link(&association, "Movie/Русские/Movie.ass")
            .language
            .as_deref(),
        Some("rus")
    );
}

#[test]
fn words_that_are_not_languages_stay_in_the_title() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Movie.and.the.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/Movie.and.the.srt");
    assert_eq!(link.language, None);
    assert_eq!(link.title.as_deref(), Some("and the"));
}

#[test]
fn colliding_names_extend_the_title_and_then_number() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.надписи.rus.ass"),
            subtitle("Show/Show - 01.signs.rus.ass"),
            subtitle("Show/Show - 01.songs.rus.ass"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let names: Vec<&str> = association
        .links
        .iter()
        .map(|link| link.name.as_str())
        .collect();
    assert_eq!(names.len(), 3);
    assert_eq!(names[0], "Show - 01.rus.forced.ass");
    assert_eq!(names[1], "Show - 01.rus.rus.forced.ass");
    assert_eq!(names[2], "Show - 01.rus #2.rus.forced.ass");
    assert_eq!(
        link(&association, "Show/Show - 01.надписи.rus.ass").title,
        None
    );
    assert_eq!(
        link(&association, "Show/Show - 01.signs.rus.ass")
            .title
            .as_deref(),
        Some("rus")
    );
    assert_eq!(
        link(&association, "Show/Show - 01.songs.rus.ass")
            .title
            .as_deref(),
        Some("rus #2")
    );
}

#[test]
fn different_videos_may_share_a_sidecar_name() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show - 02.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.rus.srt"),
            subtitle("Show/Show - 02.rus.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &options());
    assert_eq!(
        link(&association, "Show/Show - 01.rus.srt").name,
        "Show - 01.rus.default.srt"
    );
    assert_eq!(
        link(&association, "Show/Show - 02.rus.srt").name,
        "Show - 02.rus.default.srt"
    );
    for link in &association.links {
        assert_eq!(
            link.flags,
            Flags {
                default: true,
                ..Flags::default()
            }
        );
    }
}
