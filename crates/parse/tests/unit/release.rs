//! Release-level candidates, season hints and kind hints.

use bakalibrary_parse::{EpisodeNumber, KindHint, TitleSource, parse_release};

fn kaguya_videos(suffix: &str) -> Vec<String> {
    (1..=12)
        .map(|episode| {
            format!("[VCB-Studio] Kaguya-sama wa Kokurasetai {suffix} - {episode:02}.mkv")
        })
        .collect()
}

#[test]
fn a_season_folder_gives_its_season_and_title() {
    let videos = kaguya_videos("S2");
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release(
        "Anime/[VCB-Studio] Kaguya-sama wa Kokurasetai S2 [BDRip 1080p x265 FLAC]",
        &refs,
    );
    assert_eq!(release.season, Some(2));
    assert_eq!(release.kind, Some(KindHint::Episode));
    assert_eq!(
        release.folder_title.as_deref(),
        Some("Kaguya-sama wa Kokurasetai")
    );
    assert_eq!(
        release.titles.first().map(|title| title.text.as_str()),
        Some("Kaguya-sama wa Kokurasetai")
    );
    let episodes = release.episodes.expect("episode range");
    assert_eq!(episodes.first, EpisodeNumber::new(1));
    assert_eq!(episodes.last, EpisodeNumber::new(12));
    assert_eq!(release.files.len(), 12);
}

#[test]
fn a_dash_title_gives_its_base() {
    let videos = kaguya_videos("- Ultra Romantic");
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release(
        "Anime/[ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic [BDRip]",
        &refs,
    );
    let texts: Vec<&str> = release.title_texts().collect();
    assert!(texts.contains(&"Kaguya-sama wa Kokurasetai - Ultra Romantic"));
    assert!(texts.contains(&"Kaguya-sama wa Kokurasetai"));
    assert_eq!(release.season, None);
    assert_eq!(release.kind, Some(KindHint::Episode));
}

#[test]
fn a_roman_numeral_season_is_read_from_the_folder() {
    let videos: Vec<String> = (1..=16)
        .map(|episode| {
            format!("Re Zero kara Hajimeru Isekai Seikatsu III - {episode:02} [BDRip].mkv")
        })
        .collect();
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release("Anime/Re Zero III", &refs);
    assert_eq!(release.season, Some(3));
    let texts: Vec<&str> = release.title_texts().collect();
    assert!(texts.contains(&"Re Zero kara Hajimeru Isekai Seikatsu"));
    assert!(texts.contains(&"Re Zero"));
}

#[test]
fn a_tv_number_is_a_season_and_its_number_is_stripped() {
    let videos: Vec<String> = (1..=12)
        .map(|episode| {
            format!("[Ohys-Raws] Gochuumon wa Usagi Desuka 2 - {episode:02} [HDTVRip].mp4")
        })
        .collect();
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release(
        "Anime/[Ohys-Raws] Gochuumon wa Usagi Desuka 2 [TV-2] [HDTVRip] [720p]",
        &refs,
    );
    assert_eq!(release.season, Some(2));
    let texts: Vec<&str> = release.title_texts().collect();
    assert!(texts.contains(&"Gochuumon wa Usagi Desuka"));
}

#[test]
fn a_russian_folder_keeps_both_titles() {
    let videos: Vec<String> = (1..=8)
        .map(|episode| format!("Westworld.s03e{episode:02}. Русское.mkv"))
        .collect();
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release(
        "Series/Мир Дикого Запада. 3 сезон. 2020. BDRip. 1080p",
        &refs,
    );
    assert_eq!(release.season, Some(3));
    assert_eq!(
        release.folder_title.as_deref(),
        Some("Мир Дикого Запада. 3 сезон.")
    );
    let texts: Vec<&str> = release.title_texts().collect();
    assert!(texts.contains(&"Westworld"));
    assert!(texts.contains(&"Мир Дикого Запада"));
}

#[test]
fn the_files_win_when_the_folder_season_is_wrong() {
    let videos = [
        "The.Walking.Dead.2019.S10E01.Lines.We.Cross.mkv".to_owned(),
        "The.Walking.Dead.2019.S10E02.We.Are.The.End.Of.The.World.mkv".to_owned(),
    ];
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release("Series/The_Walking_Dead_(s10)_1080p", &refs);
    assert_eq!(release.season, Some(10));
}

#[test]
fn mixed_seasons_give_no_hint() {
    let videos = [
        "Love.Death.and.Robots.S01E01.Sonnies.Edge.mkv".to_owned(),
        "Love.Death.and.Robots.S02E01.Automated.Customer.Service.mkv".to_owned(),
        "Love.Death.and.Robots.S03E01.WEBDL.mkv".to_owned(),
    ];
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release("Series/LDR", &refs);
    assert_eq!(release.season, None);
    assert_eq!(release.kind, Some(KindHint::Episode));
    assert_eq!(release.folder_title.as_deref(), Some("LDR"));
    assert_eq!(
        release.titles.first().map(|title| title.text.as_str()),
        Some("Love Death and Robots")
    );
}

#[test]
fn a_film_has_no_season_even_with_a_roman_numeral() {
    let release = parse_release(
        "Movies/Rocky.III.1982.BDRip.mkv",
        &["Rocky.III.1982.BDRip.mkv"],
    );
    assert_eq!(release.season, None);
    assert_eq!(release.kind, Some(KindHint::Movie));
    assert_eq!(release.episodes, None);
}

#[test]
fn a_majority_title_wins_over_outliers() {
    let mut videos: Vec<String> = (1..=20)
        .map(|episode| format!("The_Mentalist_-_{episode:02}_x265_720p.mkv"))
        .collect();
    videos.push("The_Mentalist_S03E23E24_x265_720p.mkv".to_owned());
    videos.push("The_Mentalist_S07E12E13_x265_720p.mkv".to_owned());
    let refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let release = parse_release("Series/720p", &refs);
    assert_eq!(
        release.titles.first().map(|title| title.text.as_str()),
        Some("The Mentalist")
    );
    assert_eq!(release.folder_title, None);
    assert_eq!(release.season, None);
}

#[test]
fn a_loose_video_uses_its_stem() {
    let file = "Snatch.2000.1080p.BDRip.x264.DD.DTS.SRT.-MaLLIeHbKa.mkv";
    let release = parse_release(&format!("Movies/{file}"), &[file]);
    assert_eq!(release.folder_title.as_deref(), Some("Snatch"));
    assert_eq!(release.kind, Some(KindHint::Movie));
    assert_eq!(release.year, Some(2000));
    assert_eq!(release.season, None);
    assert_eq!(release.files[0].name.year, Some(2000));
}

#[test]
fn a_fractional_episode_is_the_range() {
    let file =
        "Tensei Shitara Slime Datta Ken 3rd Season Kanwa - Diablo Nikki - 00 (48.5) [WEB-DL].mkv";
    let release = parse_release(
        "Anime/Tensei Shitara Slime Datta Ken 3rd Season Kanwa - Diablo Nikki [WEB-DL]",
        &[file],
    );
    assert_eq!(release.season, Some(3));
    let episodes = release.episodes.expect("episode range");
    assert_eq!(episodes.first, episodes.last);
    assert_eq!(episodes.first.to_string(), "48.5");
}

#[test]
fn an_extra_only_release_is_an_extra() {
    let release = parse_release(
        "Anime/Show [BDRip]",
        &[
            "NC/Show - Creditless Opening.mkv",
            "NC/Show - Creditless Ending.mkv",
        ],
    );
    assert_eq!(release.kind, Some(KindHint::Extra));
    assert_eq!(release.episodes, None);
}

#[test]
fn candidate_sources_record_where_the_title_came_from() {
    let release = parse_release(
        "Anime/[ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic [BDRip]",
        &["Kaguya-sama wa Kokurasetai - Ultra Romantic - 01.mkv"],
    );
    let base = release
        .titles
        .iter()
        .find(|title| title.source == TitleSource::InvariantBase)
        .expect("base candidate");
    assert_eq!(base.text, "Kaguya-sama wa Kokurasetai");
    assert_eq!(base.normalized, "kaguya sama wa kokurasetai");
}

#[test]
fn the_release_takes_its_source_and_resolution_from_the_folder() {
    let release = parse_release(
        "Anime/[VCB-Studio] Kaguya-sama wa Kokurasetai S2 [BDRip 1080p x265 FLAC]",
        &["[VCB-Studio] Kaguya-sama wa Kokurasetai S2 - 01.mkv"],
    );
    assert_eq!(release.source.as_deref(), Some("BDRip"));
    assert_eq!(release.resolution.as_deref(), Some("1080p"));
}

#[test]
fn a_folder_without_a_source_uses_the_files() {
    let release = parse_release(
        "Shows/Hannibal.S03",
        &[
            "Hannibal.S03E01.720p.WEB-DL.mkv",
            "Hannibal.S03E02.720p.WEB-DL.mkv",
            "Hannibal.S03E03.1080p.HDTV.mkv",
        ],
    );
    assert_eq!(release.source.as_deref(), Some("WEB-DL"));
    assert_eq!(release.resolution.as_deref(), Some("720p"));
}

#[test]
fn a_per_file_source_does_not_override_the_folder() {
    let release = parse_release(
        "Shows/Show.S01.1080p.BluRay",
        &["Show.S01E01.1080p.BluRay.mkv", "Show.S01E02.720p.HDTV.mkv"],
    );
    assert_eq!(release.source.as_deref(), Some("BluRay"));
    assert_eq!(release.resolution.as_deref(), Some("1080p"));
}

#[test]
fn a_file_majority_outranks_the_folder_source() {
    let release = parse_release(
        "Shows/Show.S01.1080p.BluRay",
        &[
            "Show.S01E01.1080p.BluRay.mkv",
            "Show.S01E02.720p.HDTV.mkv",
            "Show.S01E03.720p.HDTV.mkv",
        ],
    );
    assert_eq!(release.source.as_deref(), Some("HDTV"));
    assert_eq!(release.resolution.as_deref(), Some("720p"));
}
