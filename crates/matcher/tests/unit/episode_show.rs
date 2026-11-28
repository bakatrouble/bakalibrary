//! The TMDB show episode key: parsed numbers with the release season fallback.

use bakalibrary_matcher::episode::map_show;
use bakalibrary_parse::parse_release;
use bakalibrary_schema::EpisodeKey;

use crate::episode::tmdb;

#[test]
fn a_show_release_uses_the_parsed_season_and_the_folder_season() {
    let parsed = parse_release(
        "Series/Hannibal.S03",
        &[
            "Hannibal.S03E01.mkv",
            "Hannibal.S03E02.mkv",
            "Hannibal - 03.mkv",
            "Hannibal.S03E04.mkv",
            "Hannibal.S03E04v2.mkv",
        ],
    );
    let map = map_show(&parsed, tmdb(40008));
    assert_eq!(map.show, tmdb(40008));
    let keys: Vec<String> = map
        .episodes
        .iter()
        .filter(|episode| !episode.superseded)
        .map(|episode| format!("{} {}", episode.key, episode.rel_path))
        .collect();
    assert_eq!(
        keys,
        vec![
            "s03e01 Hannibal.S03E01.mkv",
            "s03e02 Hannibal.S03E02.mkv",
            "s03e03 Hannibal - 03.mkv",
            "s03e04 Hannibal.S03E04v2.mkv",
        ]
    );
    let versions: Vec<_> = map
        .episodes
        .iter()
        .filter(|episode| episode.key == EpisodeKey::new(3, 4))
        .collect();
    assert_eq!(versions.len(), 2, "both versions are kept");
    assert_ne!(versions[0].superseded, versions[1].superseded);
}
