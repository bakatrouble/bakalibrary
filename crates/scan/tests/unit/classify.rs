//! Roles and folder classes.

use std::path::Path;

use bakalibrary_scan::FolderClass;
use bakalibrary_scan::classify::{folder_class, role};
use bakalibrary_schema::FileRole;

fn main_role(name: &str) -> FileRole {
    role(Path::new(name), FolderClass::Main, false)
}

#[test]
fn video_extensions_are_videos() {
    for name in [
        "a.mkv", "a.mp4", "a.m4v", "a.avi", "a.ts", "a.m2ts", "a.webm", "A.MKV",
    ] {
        assert_eq!(main_role(name), FileRole::Video, "{name}");
    }
}

#[test]
fn subtitle_extensions_are_subtitles() {
    for name in ["a.ass", "a.ssa", "a.srt", "a.vtt", "a.sup", "A.SRT"] {
        assert_eq!(main_role(name), FileRole::Subtitle, "{name}");
    }
}

#[test]
fn sub_needs_an_idx_companion() {
    assert_eq!(main_role("a.sub"), FileRole::Ignored);
    assert_eq!(
        role(Path::new("a.sub"), FolderClass::Main, true),
        FileRole::Subtitle
    );
}

#[test]
fn audio_extensions_are_audio() {
    for name in [
        "a.mka", "a.ac3", "a.eac3", "a.dts", "a.thd", "a.flac", "a.aac", "a.mp3", "a.opus",
    ] {
        assert_eq!(main_role(name), FileRole::Audio, "{name}");
    }
}

#[test]
fn fonts_images_and_text() {
    for name in ["a.ttf", "a.otf", "a.ttc", "A.TTF"] {
        assert_eq!(main_role(name), FileRole::Font, "{name}");
    }
    for name in ["a.jpg", "a.jpeg", "a.png", "a.webp", "a.gif"] {
        assert_eq!(main_role(name), FileRole::Image, "{name}");
    }
    for name in ["a.nfo", "a.txt", "a.pem", "a.parts", "README", ".parts"] {
        assert_eq!(main_role(name), FileRole::Ignored, "{name}");
    }
}

#[test]
fn a_video_in_an_extra_folder_is_an_extra() {
    let path = Path::new("NC/[Group] Show - OP.mkv");
    assert_eq!(
        role(path, FolderClass::Extra, false),
        FileRole::Extra,
        "the folder class is supplied by the walker"
    );
    assert_eq!(
        role(Path::new("a.mkv"), FolderClass::Extra, false),
        FileRole::Extra
    );
    assert_eq!(
        role(Path::new("a.srt"), FolderClass::Extra, false),
        FileRole::Subtitle,
        "only videos change role in an extra folder"
    );
    assert_eq!(
        role(Path::new("a.mkv"), FolderClass::Special, false),
        FileRole::Video,
        "a special is still a main video"
    );
}

#[test]
fn extra_and_special_folder_names() {
    for name in ["NC", "Bonus", "Extras", "Creditless", "Menu", "BD menu"] {
        assert_eq!(folder_class(Path::new(name)), FolderClass::Extra, "{name}");
    }
    for name in ["Special", "Specials", "SP", "OVA"] {
        assert_eq!(
            folder_class(Path::new(name)),
            FolderClass::Special,
            "{name}"
        );
    }
    assert_eq!(
        folder_class(Path::new("NC/Subs")),
        FolderClass::Extra,
        "extra wins over sidecar"
    );
    assert_eq!(
        folder_class(Path::new("Bonus/Special")),
        FolderClass::Extra,
        "extra wins over special"
    );
    assert_eq!(
        folder_class(Path::new("Special/RUS Sound")),
        FolderClass::Special,
        "special wins over sidecar"
    );
}

#[test]
fn sidecar_folder_names() {
    for name in [
        "RUS Sound",
        "ENG Subs",
        "Rus subs/[Wakaba-chan]",
        "Subtitles",
        "Audio",
        "Audio Commentary",
        "Audio 5.1",
        "ENG Sound",
        "JPN Subs",
        "UKR Subs",
        "надписи",
        "signs",
        "RUS Subs [Анимевод]",
        "[вспомогательные]",
        "Rus sound/[Animegroup]",
        "rus",
        "eng",
        "jpn",
        "Russian",
    ] {
        assert_eq!(
            folder_class(Path::new(name)),
            FolderClass::Sidecar,
            "{name}"
        );
    }
}

#[test]
fn ordinary_folders_stay_main() {
    for name in [
        "s01",
        "Season 2",
        "Fonts",
        "fonts",
        "720p",
        "Extraordinary",
        "Rust",
        "Soundbar",
        "Substance",
        "",
    ] {
        assert_eq!(folder_class(Path::new(name)), FolderClass::Main, "{name}");
    }
}

#[test]
fn folder_names_match_whole_tokens_only() {
    assert_eq!(folder_class(Path::new("NC")), FolderClass::Extra);
    assert_eq!(folder_class(Path::new("NC-17")), FolderClass::Extra);
    assert_eq!(folder_class(Path::new("NCIS")), FolderClass::Main);
    assert_eq!(folder_class(Path::new("Englishman")), FolderClass::Main);
}

#[test]
fn nested_folders_are_walked_to_their_common_class() {
    assert_eq!(
        folder_class(Path::new("Rus subs/[Wakaba-chan]")),
        FolderClass::Sidecar
    );
    assert_eq!(
        folder_class(Path::new("Season 2/RUS Sound")),
        FolderClass::Sidecar
    );
}
