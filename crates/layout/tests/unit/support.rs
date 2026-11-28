//! Shared test data: provider payloads, an AniList entry, releases and maps.
//!
//! Everything is built in memory. The layout stage reads no file, so there is
//! no temporary tree to make except the paths a symlink target names.

use bakalibrary_layout::titles::Naming;
use bakalibrary_matcher::episode::{EpisodeAssignment, EpisodeMap, EpisodeOrigin};
use bakalibrary_providers::anilist::Media;
use bakalibrary_providers::crosswalk::CrosswalkEntry;
use bakalibrary_providers::tmdb::{
    Artwork as TmdbArtwork, EpisodePayload, Images, MoviePayload, SeasonPayload, ShowPayload,
};
use bakalibrary_scan::{FolderClass, Release, ReleaseKind, ScannedFile, Snapshot};
use bakalibrary_schema::{EpisodeKey, FileRole, ProviderKind, ProviderRef};
use bakalibrary_sidecar::{Association, Flags, Rule, SidecarLink};
use time::{Date, Month, OffsetDateTime};

pub const ROOT: &str = "/data/media";

pub fn date(year: i32, month: Month, day: u8) -> Date {
    Date::from_calendar_date(year, month, day).expect("a real date")
}

pub fn naming() -> Naming {
    Naming::default()
}

pub fn anime() -> Media {
    serde_json::from_str(include_str!("../fixtures/anilist-media.json")).expect("AniList JSON")
}

pub fn crosswalk() -> CrosswalkEntry {
    CrosswalkEntry {
        anilist_id: 16498,
        tmdb_tv: Some(1429),
        tmdb_movies: Vec::new(),
        tmdb_season: Some(1),
        tvdb_id: Some(267_440),
        anidb_id: Some(9541),
        mal_id: Some(16498),
        imdb_ids: vec!["tt2560140".to_owned()],
    }
}

pub fn tmdb_artwork(path: &str, language: Option<&str>, votes: u32) -> TmdbArtwork {
    TmdbArtwork {
        path: path.to_owned(),
        url: format!("https://image.tmdb.org/t/p/w185{path}"),
        language: language.map(str::to_owned),
        width: 185,
        height: 278,
        vote_average: 7.0,
        vote_count: votes,
    }
}

pub fn images() -> Images {
    Images {
        posters: vec![
            tmdb_artwork("/localised.jpg", Some("ru"), 9),
            tmdb_artwork("/textless.jpg", None, 4),
        ],
        backdrops: vec![tmdb_artwork("/backdrop.jpg", None, 3)],
    }
}

pub fn movie() -> MoviePayload {
    MoviePayload {
        id: 9362,
        title: "Tremors".to_owned(),
        original_title: "Tremors".to_owned(),
        overview: "A small town fights underground monsters.".to_owned(),
        tagline: "The monster movie that breaks new ground.".to_owned(),
        release_date: Some(date(1990, Month::January, 19)),
        status: "Released".to_owned(),
        runtime: Some(96),
        original_language: Some("en".to_owned()),
        vote_average: 6.9,
        vote_count: 1234,
        genres: vec!["Horror".to_owned(), "Comedy".to_owned()],
        imdb_id: Some("tt0100814".to_owned()),
        website: String::new(),
        images: images(),
    }
}

pub fn show() -> ShowPayload {
    ShowPayload {
        id: 40_008,
        name: "Hannibal".to_owned(),
        original_name: "Hannibal".to_owned(),
        overview: "A forensic psychiatrist helps the FBI.".to_owned(),
        tagline: "Meet the devil.".to_owned(),
        first_air_date: Some(date(2013, Month::April, 4)),
        last_air_date: Some(date(2015, Month::August, 29)),
        status: "Ended".to_owned(),
        in_production: false,
        number_of_seasons: 3,
        number_of_episodes: 39,
        original_language: Some("en".to_owned()),
        vote_average: 8.5,
        vote_count: 2_000,
        genres: vec!["Drama".to_owned(), "Crime".to_owned()],
        imdb_id: Some("tt2243973".to_owned()),
        tvdb_id: Some(259_063),
        website: String::new(),
        seasons: Vec::new(),
        images: images(),
    }
}

pub fn season_payload() -> SeasonPayload {
    SeasonPayload {
        id: 1,
        season_number: 1,
        name: "Season 1".to_owned(),
        overview: "The first course.".to_owned(),
        air_date: Some(date(2013, Month::April, 4)),
        images: Images {
            posters: vec![tmdb_artwork("/season.jpg", None, 5)],
            backdrops: Vec::new(),
        },
        episodes: vec![
            episode_payload(1, "Apéritif", "The first meeting.", Month::April, 4),
            episode_payload(2, "Amuse-Bouche", "A second course.", Month::April, 11),
        ],
    }
}

pub fn episode_payload(
    number: u32,
    name: &str,
    overview: &str,
    month: Month,
    day: u8,
) -> EpisodePayload {
    EpisodePayload {
        id: 100 + u64::from(number),
        name: name.to_owned(),
        overview: overview.to_owned(),
        episode_number: number,
        season_number: 1,
        runtime: Some(42),
        still: Some(tmdb_artwork(&format!("/still-{number}.jpg"), None, 1)),
        air_date: Some(date(2013, month, day)),
        vote_average: 7.5,
        vote_count: 10,
    }
}

pub fn scanned(rel_path: &str, files: &[(&str, FileRole)]) -> Release {
    Release {
        rel_path: rel_path.to_owned(),
        kind: ReleaseKind::Directory,
        files: files
            .iter()
            .map(|(path, role)| ScannedFile {
                rel_path: (*path).to_owned(),
                role: *role,
                folder: FolderClass::Main,
                snapshot: Snapshot {
                    size: 1,
                    mtime: OffsetDateTime::UNIX_EPOCH,
                    inode: 1,
                },
            })
            .collect(),
    }
}

pub fn sidecar(video: &str, sidecar: &str, title: Option<&str>, language: &str) -> SidecarLink {
    SidecarLink {
        sidecar: sidecar.to_owned(),
        video: video.to_owned(),
        rule: Rule::StemPrefix,
        role: FileRole::Subtitle,
        language: Some(language.to_owned()),
        title: title.map(str::to_owned),
        flags: Flags::default(),
        name: String::new(),
    }
}

pub fn association(links: Vec<SidecarLink>) -> Association {
    Association {
        links,
        orphans: Vec::new(),
    }
}

pub fn show_ref() -> ProviderRef {
    ProviderRef::new(ProviderKind::TmdbTv, 40008)
}

pub fn anime_ref() -> ProviderRef {
    ProviderRef::new(ProviderKind::Anilist, 16498)
}

pub fn assignment(rel_path: &str, show: ProviderRef, key: EpisodeKey) -> EpisodeAssignment {
    EpisodeAssignment {
        rel_path: rel_path.to_owned(),
        show,
        key,
        origin: EpisodeOrigin::Entry,
        version: None,
        superseded: false,
    }
}

pub fn map(show: ProviderRef, episodes: Vec<EpisodeAssignment>) -> EpisodeMap {
    EpisodeMap { show, episodes }
}
