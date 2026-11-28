//! What a parsed release contributes to the ranking: its quality and the
//! claims its episode map makes.

use bakalibrary_matcher::duplicates::{LibrarySlot, ReleaseClaim, ReleaseQuality};
use bakalibrary_parse::parse_release;
use bakalibrary_schema::{EpisodeKey, ProviderKind, ProviderRef};

fn show(id: i64) -> ProviderRef {
    ProviderRef::new(ProviderKind::TmdbTv, id)
}

#[test]
fn quality_comes_from_the_parsed_release() {
    let folder = "Show.S01.BDRip.1080p";
    let files = ["Show.S01E01.BDRip.1080p.v2.mkv"];
    let parsed = parse_release(folder, &files);
    let quality = ReleaseQuality::from_parsed(&parsed);

    assert_eq!(quality.source.as_deref(), Some("BDRip"));
    assert_eq!(quality.resolution.as_deref(), Some("1080p"));
    assert_eq!(quality.version, Some(2));
}

#[test]
fn a_parsed_release_uses_its_files_when_the_folder_names_no_source() {
    let parsed = parse_release(
        "[Group] Show",
        &["[Group] Show - 01 [WEB-DL 1920x1080].mkv"],
    );
    let quality = ReleaseQuality::from_parsed(&parsed);

    assert_eq!(quality.source.as_deref(), Some("WEB-DL"));
    assert_eq!(quality.resolution.as_deref(), Some("1920x1080"));
}

#[test]
fn claims_come_from_the_episode_map() {
    let folder = "Shows/Hannibal.S01.1080p.BluRay";
    let files = [
        "Hannibal.S01E01.1080p.BluRay.mkv",
        "Hannibal.S01E02.1080p.BluRay.mkv",
    ];
    let parsed = parse_release(folder, &files);
    let show = show(40008);
    let map = bakalibrary_matcher::episode::map_show(&parsed, show);

    let claims = ReleaseClaim::from_episode_map(folder, &parsed, &map);

    assert_eq!(claims.len(), 2);
    assert_eq!(
        claims[0].slot,
        LibrarySlot::Episode {
            show,
            key: EpisodeKey::new(1, 1)
        }
    );
    assert_eq!(
        claims[1].slot,
        LibrarySlot::Episode {
            show,
            key: EpisodeKey::new(1, 2)
        }
    );
    assert!(
        claims
            .iter()
            .all(|claim| claim.quality.source.as_deref() == Some("BluRay"))
    );
}

#[test]
fn a_superseded_version_makes_no_claim() {
    let folder = "Shows/Show.S01.1080p.BluRay";
    let files = [
        "Show.S01E01.1080p.BluRay.mkv",
        "Show.S01E01v2.1080p.BluRay.mkv",
    ];
    let parsed = parse_release(folder, &files);
    let map = bakalibrary_matcher::episode::map_show(&parsed, show(40008));

    let claims = ReleaseClaim::from_episode_map(folder, &parsed, &map);

    assert_eq!(claims.len(), 1);
    assert_eq!(claims[0].quality.version, Some(2));
}

#[test]
fn a_film_release_makes_a_movie_claim() {
    let folder = "Movies/Tremors (1990) [BDRip 1080p]";
    let parsed = parse_release(folder, &["Tremors (1990).mkv"]);
    let provider = ProviderRef::new(ProviderKind::TmdbMovie, 9362);

    let claim = ReleaseClaim::for_movie(folder, provider, &parsed);

    assert_eq!(claim.slot, LibrarySlot::Movie { provider });
    assert_eq!(claim.quality.source.as_deref(), Some("BDRip"));
    assert!(!claim.preferred);
}
