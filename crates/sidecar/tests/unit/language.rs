//! Language sniffing: subtitle dialogue, formats and reliability.

use bakalibrary_scan::FolderClass;
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::language::canonical_language;
use bakalibrary_sidecar::{Options, associate};

use crate::support::{Scratch, file, link, plain, release};

const RUSSIAN: &str =
    "Привет! Как дела? Я не знаю, что делать. Это был очень странный день, и мы ничего не поняли.";

const ENGLISH: &str =
    "This is a subtitle line from an English film. The quick brown fox jumps over the lazy dog.";

#[test]
fn subrip_dialogue_supplies_the_language() {
    let scratch = Scratch::new();
    scratch.write(
        "Movie/Movie.srt",
        &format!(
            "1\n00:00:01,000 --> 00:00:04,000\n{RUSSIAN}\n\n2\n00:00:05,000 --> 00:00:09,000\n{RUSSIAN}\n"
        ),
    );
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/Movie.srt", FileRole::Subtitle, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/Movie.srt");
    assert_eq!(link.language.as_deref(), Some("rus"));
    assert_eq!(link.name, "Movie.rus.srt");
}

#[test]
fn ass_dialogue_supplies_the_language() {
    let scratch = Scratch::new();
    scratch.write(
        "Movie/Movie.ass",
        &format!(
            "[Script Info]\nScriptType: v4.00+\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:04.00,Default,,0,0,0,,{ENGLISH}\n"
        ),
    );
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/Movie.ass", FileRole::Subtitle, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    let link = link(&association, "Movie/Movie.ass");
    assert_eq!(link.language.as_deref(), Some("eng"));
    assert_eq!(link.name, "Movie.eng.ass");
}

#[test]
fn a_name_language_wins_over_the_text() {
    let scratch = Scratch::new();
    scratch.write("Movie/Movie.eng.srt", RUSSIAN);
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/Movie.eng.srt", FileRole::Subtitle, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert_eq!(
        link(&association, "Movie/Movie.eng.srt")
            .language
            .as_deref(),
        Some("eng")
    );
}

#[test]
fn an_unreliable_text_leaves_the_language_out() {
    let scratch = Scratch::new();
    scratch.write("Movie/Movie.srt", "Привет\n");
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/Movie.srt", FileRole::Subtitle, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert_eq!(link(&association, "Movie/Movie.srt").language, None);
}

#[test]
fn bitmap_subtitles_are_not_sniffed() {
    let scratch = Scratch::new();
    scratch.write("Movie/Movie.sup", RUSSIAN);
    scratch.write("Movie/Movie.sub", RUSSIAN);
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/Movie.sup", FileRole::Subtitle, FolderClass::Main),
            file("Movie/Movie.sub", FileRole::Subtitle, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert_eq!(link(&association, "Movie/Movie.sup").language, None);
    assert_eq!(link(&association, "Movie/Movie.sub").language, None);
}

#[test]
fn an_audio_file_is_never_sniffed() {
    let scratch = Scratch::new();
    scratch.write("Movie/Movie.mka", RUSSIAN);
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/Movie.mka", FileRole::Audio, FolderClass::Main),
        ],
    );
    let association = associate(&scratch.path, &release, &plain());
    assert_eq!(link(&association, "Movie/Movie.mka").language, None);
}

#[test]
fn a_missing_file_does_not_fail_the_association() {
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file("Movie/Movie.srt", FileRole::Subtitle, FolderClass::Main),
        ],
    );
    let association = associate(std::path::Path::new("/nonexistent"), &release, &plain());
    assert_eq!(link(&association, "Movie/Movie.srt").language, None);
}

/// An ISO token, its alias and the macrolanguage code whatlang does not
/// recognize by itself all agree on the same ISO 639-2/B spelling.
#[test]
fn iso_tokens_and_aliases_agree_on_the_b_form() {
    for (iso, alias) in [
        ("ger", "German"),
        ("fre", "French"),
        ("dut", "Dutch"),
        ("cze", "чешский"),
    ] {
        assert_eq!(
            canonical_language(iso),
            canonical_language(alias),
            "{iso:?} and {alias:?} should both read as {iso:?}"
        );
        assert_eq!(canonical_language(iso).as_deref(), Some(iso));
    }
}

/// `zh`/`zho` and `fa`/`fas` are the general ISO 639-3 macrolanguage codes;
/// `whatlang` only knows the individual languages `cmn` and `pes`.
#[test]
fn macrolanguage_codes_resolve_through_the_individual_language() {
    for token in ["zh", "zho", "cmn"] {
        assert_eq!(canonical_language(token).as_deref(), Some("chi"));
    }
    for token in ["fa", "fas", "pes"] {
        assert_eq!(canonical_language(token).as_deref(), Some("per"));
    }
}

#[test]
fn a_b_form_config_language_selects_an_alias_named_subtitle() {
    let scratch = Scratch::new();
    scratch.write("Movie/Movie.German.srt", "placeholder");
    let release = release(
        "Movie",
        vec![
            file("Movie/Movie.mkv", FileRole::Video, FolderClass::Main),
            file(
                "Movie/Movie.German.srt",
                FileRole::Subtitle,
                FolderClass::Main,
            ),
        ],
    );
    let options = Options {
        default_sub_langs: vec!["ger".to_owned()],
    };
    let association = associate(&scratch.path, &release, &options);
    let link = link(&association, "Movie/Movie.German.srt");
    assert_eq!(link.language.as_deref(), Some("ger"));
    assert!(link.flags.default, "{link:?}");
}
