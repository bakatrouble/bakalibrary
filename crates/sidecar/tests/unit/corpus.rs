//! Golden tests over the media host corpus.

use std::collections::HashSet;
use std::path::Path;

use bakalibrary_scan::Scanner;
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{OrphanReason, Rule, associate};

use crate::support::{Corpus, link, options};

fn episode(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split(" - ")
        .nth(1)
        .and_then(|rest| rest.get(..2))
        .unwrap_or(name)
}

#[test]
fn your_forma_audio_tracks_are_linked_to_their_episodes() {
    let corpus = Corpus::new();
    let release = corpus.release("Anime", "Your Forma [WEB-DL AMZN 1080p AVC AAC]");
    let association = associate(&corpus.root("Anime"), &release, &options());
    let audio: Vec<_> = association
        .links
        .iter()
        .filter(|link| link.role == FileRole::Audio)
        .collect();
    assert_eq!(audio.len(), 52, "four copies of each episode's two tracks");
    for link in audio {
        assert_eq!(link.rule, Rule::StemPrefix, "{}", link.sidecar);
        assert_eq!(
            episode(&link.sidecar),
            episode(&link.video),
            "{}",
            link.sidecar
        );
        let upper = link.sidecar.to_uppercase();
        let expected = if upper.contains("RUS SOUND") {
            "rus"
        } else if upper.contains("ENG SOUND") {
            "eng"
        } else {
            panic!("no language folder in {}", link.sidecar);
        };
        assert_eq!(link.language.as_deref(), Some(expected), "{}", link.sidecar);
    }
    let amediateka = association
        .links
        .iter()
        .filter(|link| link.sidecar.contains("Amediateka"))
        .count();
    assert_eq!(amediateka, 26);
}

#[test]
fn the_mentalist_subs_are_linked_by_episode_key() {
    let corpus = Corpus::new();
    let release = corpus.release("Series", "720p");
    let association = associate(&corpus.root("Series"), &release, &options());
    let pilot = link(
        &association,
        "720p/s01/The Mentalist.2009.1x01 - Pilot.(44.27).23,976 fps.HDTVRip.srt",
    );
    assert_eq!(pilot.rule, Rule::EpisodeKey);
    assert!(
        pilot
            .video
            .ends_with("The_Mentalist_S01E01_x265_720p_BluRay_30NAMA.mkv")
    );
    assert_eq!(pilot.title, None);
    let red_rum = link(
        &association,
        "720p/s01/The Mentalist.2009.1x12 - Red Rum.(41.46).srt",
    );
    assert_eq!(red_rum.rule, Rule::EpisodeKey);
    assert_eq!(
        red_rum.language, None,
        "Red Rum is the episode title, not a Romanian tag"
    );
    assert!(!red_rum.name.contains(".rum."), "got {}", red_rum.name);
    let keyed = association
        .links
        .iter()
        .filter(|link| link.rule == Rule::EpisodeKey)
        .count();
    assert_eq!(keyed, 23, "the s01 subtitles named by episode key");
}

#[test]
fn every_tremors_track_goes_to_the_one_movie() {
    let corpus = Corpus::new();
    let release = corpus.release("Movies", "Tremors (1990) BDRip 1080p");
    let association = associate(&corpus.root("Movies"), &release, &options());
    assert_eq!(association.links.len(), 16);
    assert!(association.orphans.is_empty());
    let video = "Tremors (1990) BDRip 1080p/Tremors (1990) BDRip 1080p.mkv";
    for link in &association.links {
        assert_eq!(link.video, video);
        assert_eq!(link.role, FileRole::Audio);
        assert_eq!(link.language, None, "the names carry no language");
        assert!(link.title.as_deref().is_some_and(|title| {
            ["AVO", "DVO", "MVO", "VO"]
                .iter()
                .any(|prefix| title.starts_with(prefix))
        }));
    }
}

#[test]
fn the_bishounen_subs_are_orphans() {
    let corpus = Corpus::new();
    let release = corpus.release("Anime", "Bishounen Tanteidan");
    let association = associate(&corpus.root("Anime"), &release, &options());
    assert!(association.links.is_empty());
    assert_eq!(association.orphans.len(), 24);
    assert!(
        association
            .orphans
            .iter()
            .all(|orphan| orphan.reason == OrphanReason::NoVideo)
    );
}

#[test]
fn every_link_obeys_the_jellyfin_name_rule() {
    let corpus = Corpus::new();
    let mut seen = HashSet::new();
    let mut links = 0;
    for root in ["Anime", "Movies", "Series"] {
        let scan = Scanner::new(corpus.root(root)).scan().expect("scan root");
        for release in &scan.releases {
            let association = associate(&corpus.root(root), release, &options());
            for link in &association.links {
                let video = Path::new(&link.video)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .expect("video stem");
                assert!(
                    link.name == video || link.name.starts_with(&format!("{video}.")),
                    "{} does not start with {video}",
                    link.name
                );
                assert!(
                    seen.insert((link.video.clone(), link.name.to_lowercase())),
                    "duplicate name {} for {}",
                    link.name,
                    link.video
                );
                links += 1;
            }
        }
    }
    assert!(links > 900, "only {links} links over the corpus");
}
