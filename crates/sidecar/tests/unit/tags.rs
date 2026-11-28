//! Descriptions for the rules without a shared stem: single video and
//! episode key.

use bakalibrary_scan::FolderClass;
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{Rule, associate};

use crate::support::{Scratch, file, link, plain, release};

const ENGLISH: &str =
    "This is a subtitle line from an English film. The quick brown fox jumps over the lazy dog.";

fn subtitle(rel_path: &str) -> bakalibrary_scan::ScannedFile {
    file(rel_path, FileRole::Subtitle, FolderClass::Main)
}

#[test]
fn a_single_video_reads_flags_from_the_whole_name() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Subs/English SDH.srt"),
            subtitle("Movie/Subs/English Signs.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let hearing = link(&association, "Movie/Subs/English SDH.srt");
    assert!(hearing.flags.sdh, "SDH did not set sdh");
    assert!(!hearing.flags.forced);
    assert_eq!(hearing.language.as_deref(), Some("eng"));
    assert_eq!(hearing.name, "Movie.eng.sdh.srt");
    let signs = link(&association, "Movie/Subs/English Signs.srt");
    assert!(signs.flags.forced, "Signs did not set forced");
    assert!(!signs.flags.sdh);
    assert_eq!(signs.name, "Movie.eng.forced.srt");
}

#[test]
fn a_single_video_reads_the_language_from_its_name() {
    let scratch = Scratch::new();
    scratch.write(
        "Movie/Track.rus.srt",
        &format!("1\n00:00:01,000 --> 00:00:04,000\n{ENGLISH}\n"),
    );
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Track.rus.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/Track.rus.srt");
    assert_eq!(
        link.language.as_deref(),
        Some("rus"),
        "the name token wins over the sniffer"
    );
    assert_eq!(link.name, "Movie.Track.rus.srt");
}

#[test]
fn an_episode_key_reads_the_language_from_its_name() {
    let scratch = Scratch::new();
    scratch.write(
        "Show/Show 1x02.rus.srt",
        &format!("1\n00:00:01,000 --> 00:00:04,000\n{ENGLISH}\n"),
    );
    let release = release(
        "Show",
        vec![
            file("Show/Show S01E01.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show S01E02.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show 1x02.rus.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Show/Show 1x02.rus.srt");
    assert_eq!(link.rule, Rule::EpisodeKey);
    assert_eq!(
        link.language.as_deref(),
        Some("rus"),
        "the name token wins over the sniffer"
    );
    assert_eq!(link.name, "Show S01E02.rus.srt");
}

#[test]
fn an_episode_key_does_not_read_its_free_text_as_a_language() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show S01E01.mkv", FileRole::Video, FolderClass::Main),
            file("Show/Show S01E02.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show 1x02 - Red Rum.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Show/Show 1x02 - Red Rum.srt");
    assert_eq!(link.rule, Rule::EpisodeKey);
    assert_eq!(
        link.language, None,
        "the episode title is not a Romanian tag"
    );
    assert_eq!(link.name, "Show S01E02.srt");
}

#[test]
fn multi_word_season_markers_stay_out_of_a_title() {
    let scratch = Scratch::new();
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Movie/Season 1/Movie.rus.srt"),
            subtitle("Movie/Сезон 2/Movie.eng.srt"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    for (path, language) in [
        ("Movie/Season 1/Movie.rus.srt", "rus"),
        ("Movie/Сезон 2/Movie.eng.srt", "eng"),
    ] {
        let link = link(&association, path).clone();
        assert_eq!(link.title, None, "the season folder became a title");
        assert_eq!(link.language.as_deref(), Some(language));
        assert_eq!(link.name, format!("Movie.{language}.srt"));
    }
}

#[test]
fn a_collision_extends_only_with_language_words() {
    let scratch = Scratch::new();
    let release = release(
        "Show",
        vec![
            file("Show/Show - 01.mkv", FileRole::Video, FolderClass::Main),
            subtitle("Show/Show - 01.rus.ass"),
            subtitle("Show/Show - 01.sub.rus.ass"),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let plain_rus = link(&association, "Show/Show - 01.rus.ass").clone();
    assert_eq!(plain_rus.name, "Show - 01.rus.ass");
    let role = link(&association, "Show/Show - 01.sub.rus.ass").clone();
    assert_eq!(role.title.as_deref(), Some("rus"), "a role word was used");
    assert_eq!(role.name, "Show - 01.rus.rus.ass");
}
