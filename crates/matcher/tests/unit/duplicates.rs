//! Duplicate release ranking: the configured source order, resolution,
//! version, overrides and the problem list.

use bakalibrary_matcher::duplicates::{
    DuplicateReason, DuplicateReport, LibrarySlot, Ranking, ReleaseClaim, ReleaseQuality,
    canonical_source, resolution_height,
};
use bakalibrary_schema::{EpisodeKey, ProviderKind, ProviderRef};

fn ranking() -> Ranking {
    Ranking::new(["bdrip", "web-dl", "webrip", "hdtv", "dvdrip"].map(str::to_owned))
}

fn show(id: i64) -> ProviderRef {
    ProviderRef::new(ProviderKind::TmdbTv, id)
}

fn episode(show_id: i64, season: u32, episode: u32) -> LibrarySlot {
    LibrarySlot::Episode {
        show: show(show_id),
        key: EpisodeKey::new(season, episode),
    }
}

fn quality(source: Option<&str>, resolution: Option<&str>, version: Option<u32>) -> ReleaseQuality {
    ReleaseQuality {
        source: source.map(str::to_owned),
        resolution: resolution.map(str::to_owned),
        version,
    }
}

fn claim(
    release: &str,
    slot: LibrarySlot,
    source: Option<&str>,
    resolution: Option<&str>,
    version: Option<u32>,
) -> ReleaseClaim {
    ReleaseClaim::new(release, slot, quality(source, resolution, version))
}

fn select(claims: Vec<ReleaseClaim>) -> DuplicateReport {
    DuplicateReport::select(claims, &ranking())
}

fn winner(report: &DuplicateReport) -> &ReleaseClaim {
    &report.choices.first().expect("one slot").winner
}

fn duplicates(report: &DuplicateReport) -> Vec<&str> {
    report.choices[0]
        .duplicates
        .iter()
        .map(|duplicate| duplicate.claim.release.as_str())
        .collect()
}

#[test]
fn the_configured_source_order_picks_the_best_source() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.HDTV.1080p", slot, Some("HDTV"), Some("1080p"), None),
        claim(
            "Show.WEBRip.1080p",
            slot,
            Some("WEBRip"),
            Some("1080p"),
            None,
        ),
        claim(
            "Show.WEB-DL.1080p",
            slot,
            Some("WEB-DL"),
            Some("1080p"),
            None,
        ),
        claim("Show.BDRip.1080p", slot, Some("BDRip"), Some("1080p"), None),
    ]);

    assert_eq!(winner(&report).release, "Show.BDRip.1080p");
    assert_eq!(
        duplicates(&report),
        ["Show.WEB-DL.1080p", "Show.WEBRip.1080p", "Show.HDTV.1080p"]
    );
    assert!(
        report
            .problems()
            .all(|(_, duplicate)| duplicate.reason == DuplicateReason::Source)
    );
}

#[test]
fn another_spelling_of_a_listed_source_keeps_its_place() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim(
            "Show.WEB-DL.1080p",
            slot,
            Some("WEB-DL"),
            Some("1080p"),
            None,
        ),
        claim(
            "Show.BluRay.1080p",
            slot,
            Some("BluRay"),
            Some("1080p"),
            None,
        ),
    ]);

    assert_eq!(winner(&report).release, "Show.BluRay.1080p");
    assert_eq!(canonical_source("BluRay"), "bdrip");
    assert_eq!(canonical_source("WEB-DL"), "webdl");
}

#[test]
fn resolution_breaks_a_source_tie() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.BDRip.720p", slot, Some("BDRip"), Some("720p"), None),
        claim(
            "Show.BDRip.1920x1080",
            slot,
            Some("BDRip"),
            Some("1920x1080"),
            None,
        ),
        claim("Show.BDRip.2160p", slot, Some("BDRip"), Some("2160p"), None),
        claim("Show.BDRip.unknown", slot, Some("BDRip"), None, None),
    ]);

    assert_eq!(winner(&report).release, "Show.BDRip.2160p");
    assert_eq!(
        duplicates(&report),
        [
            "Show.BDRip.1920x1080",
            "Show.BDRip.720p",
            "Show.BDRip.unknown"
        ]
    );
    assert_eq!(resolution_height("1920x1080"), Some(1080));
    assert_eq!(resolution_height("1080i"), Some(1080));
    assert_eq!(resolution_height("720"), Some(720));
    assert_eq!(resolution_height("unknown"), None);
}

#[test]
fn a_four_k_token_ranks_above_a_numeric_resolution() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.BDRip.720p", slot, Some("BDRip"), Some("720p"), None),
        claim("Show.BDRip.4K", slot, Some("BDRip"), Some("4K"), None),
    ]);

    assert_eq!(winner(&report).release, "Show.BDRip.4K");
    assert_eq!(resolution_height("4K"), Some(2160));
}

#[test]
fn a_streaming_service_release_ranks_by_its_rip_format() {
    // Real corpus shape (Baby Reindeer S01, Walking Dead S01): the service
    // tag (NF, AMZN) sits next to WEB-DL in the name, and must not hide it
    // from the configured bdrip > web-dl > webrip > hdtv > dvdrip order.
    let slot = episode(1396, 1, 1);
    let web_dl = bakalibrary_parse::parse_release(
        "Show.S01.1080p.NF.WEB-DL.H.264",
        &["Show.S01E01.1080p.NF.WEB-DL.H.264.mkv"],
    );
    let hdtv =
        bakalibrary_parse::parse_release("Show.S01.720p.HDTV", &["Show.S01E01.720p.HDTV.mkv"]);
    let dvdrip =
        bakalibrary_parse::parse_release("Show.S01.480p.DVDRip", &["Show.S01E01.480p.DVDRip.mkv"]);
    let web_dl_quality = ReleaseQuality::from_parsed(&web_dl);
    assert_eq!(web_dl_quality.source.as_deref(), Some("WEB-DL"));

    let report = select(vec![
        claim(
            "Show.S01.1080p.NF.WEB-DL.H.264",
            slot,
            web_dl_quality.source.as_deref(),
            web_dl_quality.resolution.as_deref(),
            None,
        ),
        claim(
            "Show.S01.720p.HDTV",
            slot,
            ReleaseQuality::from_parsed(&hdtv).source.as_deref(),
            ReleaseQuality::from_parsed(&hdtv).resolution.as_deref(),
            None,
        ),
        claim(
            "Show.S01.480p.DVDRip",
            slot,
            ReleaseQuality::from_parsed(&dvdrip).source.as_deref(),
            ReleaseQuality::from_parsed(&dvdrip).resolution.as_deref(),
            None,
        ),
    ]);

    assert_eq!(winner(&report).release, "Show.S01.1080p.NF.WEB-DL.H.264");
}

#[test]
fn version_breaks_a_resolution_tie() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.BDRip.1080p", slot, Some("BDRip"), Some("1080p"), None),
        claim(
            "Show.BDRip.1080p.v1",
            slot,
            Some("BDRip"),
            Some("1080p"),
            Some(1),
        ),
        claim(
            "Show.BDRip.1080p.v2",
            slot,
            Some("BDRip"),
            Some("1080p"),
            Some(2),
        ),
    ]);

    assert_eq!(winner(&report).release, "Show.BDRip.1080p.v2");
    assert_eq!(
        report.choices[0].duplicates[0].reason,
        DuplicateReason::Version
    );
}

#[test]
fn a_release_without_a_version_counts_as_v1() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim(
            "Show.BDRip.1080p.v1",
            slot,
            Some("BDRip"),
            Some("1080p"),
            Some(1),
        ),
        claim("Show.BDRip.1080p", slot, Some("BDRip"), Some("1080p"), None),
    ]);

    assert_eq!(winner(&report).release, "Show.BDRip.1080p.v1");
    assert_eq!(
        report.choices[0].duplicates[0].reason,
        DuplicateReason::Version
    );
}

#[test]
fn an_unlisted_source_ranks_after_every_listed_one() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.LSD.2160p", slot, Some("LSD"), Some("2160p"), None),
        claim("Show.DVDRip.480p", slot, Some("DVDRip"), Some("480p"), None),
    ]);
    assert_eq!(winner(&report).release, "Show.DVDRip.480p");

    let report = select(vec![
        claim("Show.unknown", slot, None, Some("2160p"), None),
        claim("Show.LSD.480p", slot, Some("LSD"), Some("480p"), None),
    ]);
    assert_eq!(winner(&report).release, "Show.LSD.480p");
    assert_eq!(
        report.choices[0].duplicates[0].reason,
        DuplicateReason::Source
    );
}

#[test]
fn a_preferred_release_wins_over_a_better_one() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.BDRip.2160p", slot, Some("BDRip"), Some("2160p"), None),
        claim("Show.DVDRip.480p", slot, Some("DVDRip"), Some("480p"), None).preferred(),
    ]);

    assert_eq!(winner(&report).release, "Show.DVDRip.480p");
    assert_eq!(
        report.choices[0].duplicates[0].reason,
        DuplicateReason::Override
    );
}

#[test]
fn an_exact_tie_keeps_the_release_that_is_already_linked() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.Alpha", slot, Some("BDRip"), Some("1080p"), None),
        claim("Show.Beta", slot, Some("BDRip"), Some("1080p"), None).current(),
    ]);

    assert_eq!(winner(&report).release, "Show.Beta");
    assert_eq!(report.choices[0].duplicates[0].reason, DuplicateReason::Tie);
}

#[test]
fn a_full_tie_is_broken_by_the_release_path() {
    let slot = episode(1396, 1, 1);
    let report = select(vec![
        claim("Show.Zeta", slot, Some("BDRip"), Some("1080p"), None),
        claim("Show.Alpha", slot, Some("BDRip"), Some("1080p"), None),
    ]);

    assert_eq!(winner(&report).release, "Show.Alpha");
}

#[test]
fn input_order_does_not_change_the_winner() {
    let slot = episode(1396, 1, 1);
    let forward = select(vec![
        claim("Show.BDRip.1080p", slot, Some("BDRip"), Some("1080p"), None),
        claim(
            "Show.WEBRip.2160p",
            slot,
            Some("WEBRip"),
            Some("2160p"),
            None,
        ),
    ]);
    let backward = select(vec![
        claim(
            "Show.WEBRip.2160p",
            slot,
            Some("WEBRip"),
            Some("2160p"),
            None,
        ),
        claim("Show.BDRip.1080p", slot, Some("BDRip"), Some("1080p"), None),
    ]);

    assert_eq!(winner(&forward).release, "Show.BDRip.1080p");
    assert_eq!(winner(&backward).release, "Show.BDRip.1080p");
}

#[test]
fn every_slot_gets_its_own_winner() {
    let slot = LibrarySlot::Movie {
        provider: ProviderRef::new(ProviderKind::TmdbMovie, 603),
    };
    let report = select(vec![
        claim("Film.BDRip", slot, Some("BDRip"), Some("1080p"), None),
        claim("Film.WEBRip", slot, Some("WEBRip"), Some("1080p"), None),
        claim(
            "Show.E01.BDRip",
            episode(1396, 1, 1),
            Some("BDRip"),
            Some("1080p"),
            None,
        ),
        claim(
            "Show.E01.WEBRip",
            episode(1396, 1, 1),
            Some("WEBRip"),
            Some("1080p"),
            None,
        ),
        claim(
            "Show.E02.BDRip",
            episode(1396, 1, 2),
            Some("BDRip"),
            Some("1080p"),
            None,
        ),
    ]);

    assert_eq!(report.choices.len(), 3);
    let winners: Vec<&str> = report
        .winners()
        .map(|claim| claim.release.as_str())
        .collect();
    assert_eq!(winners, ["Film.BDRip", "Show.E01.BDRip", "Show.E02.BDRip"]);
    assert_eq!(report.duplicate_count(), 2);
}

#[test]
fn the_same_episode_of_two_shows_is_not_a_duplicate() {
    let report = select(vec![
        claim(
            "Show.A.E01",
            episode(100, 1, 1),
            Some("BDRip"),
            Some("1080p"),
            None,
        ),
        claim(
            "Show.B.E01",
            episode(200, 1, 1),
            Some("BDRip"),
            Some("1080p"),
            None,
        ),
    ]);

    assert_eq!(report.choices.len(), 2);
    assert_eq!(report.duplicate_count(), 0);
}
