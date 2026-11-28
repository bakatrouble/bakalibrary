//! NFO documents: fields, escaping and the Jellyfin-only rules.

use bakalibrary_layout::nfo::{self, EpisodeInfo, Info, SeasonInfo, UniqueIds};
use bakalibrary_layout::titles::Titles;
use time::Month;

use crate::support::date;

fn info() -> Info {
    Info {
        titles: Titles {
            title: "Tremors".to_owned(),
            original: Some("Tremors".to_owned()),
            tags: vec!["Worm Food".to_owned()],
        },
        plot: Some("A small town fights & wins.".to_owned()),
        genres: vec!["Horror".to_owned(), "Comedy".to_owned()],
        tags: vec!["Worm Food".to_owned()],
        studios: vec!["Universal".to_owned()],
        year: Some(1990),
        premiered: Some(date(1990, Month::January, 19)),
        status: Some("Released".to_owned()),
        rating: Some(6.94),
    }
}

fn ids() -> UniqueIds {
    UniqueIds {
        tmdb: Some(9362),
        tvdb: Some(1),
        imdb: Some("tt0100814".to_owned()),
        anidb: Some(2),
        mal: Some(3),
        anilist: Some(4),
    }
}

#[test]
fn a_movie_nfo_carries_every_field() {
    let xml = nfo::movie(&info(), &ids()).expect("movie nfo");
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<movie>"));
    assert!(xml.contains("<title>Tremors</title>"));
    assert!(xml.contains("<sorttitle>Tremors</sorttitle>"));
    assert!(xml.contains("<plot>A small town fights &amp; wins.</plot>"));
    assert!(xml.contains("<genre>Horror</genre>"));
    assert!(xml.contains("<genre>Comedy</genre>"));
    // The title tag and the metadata tag are one tag.
    assert_eq!(xml.matches("<tag>Worm Food</tag>").count(), 1);
    assert!(xml.contains("<studio>Universal</studio>"));
    assert!(xml.contains("<year>1990</year>"));
    assert!(xml.contains("<premiered>1990-01-19</premiered>"));
    assert!(xml.contains("<status>Released</status>"));
    assert!(xml.contains("<rating>6.9</rating>"));
    assert!(!xml.contains("lockdata"), "a locked item stops rereading");
    assert!(xml.ends_with("</movie>\n"));
}

#[test]
fn a_movie_nfo_carries_every_known_id() {
    let xml = nfo::movie(&info(), &ids()).expect("movie nfo");
    assert!(xml.contains("<uniqueid type=\"tmdb\">9362</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"tvdb\">1</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"imdb\">tt0100814</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"AniDB\">2</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"MAL\">3</uniqueid>"));
    // Jellyfin stores the type string verbatim, so the casing matters.
    assert!(xml.contains("<uniqueid type=\"AniList\">4</uniqueid>"));
}

#[test]
fn an_alternative_title_that_repeats_the_display_title_is_left_out() {
    let mut info = info();
    info.titles.original = Some("Tremors".to_owned());
    let xml = nfo::movie(&info, &UniqueIds::default()).expect("movie nfo");
    assert!(!xml.contains("originaltitle"));
}

#[test]
fn an_alternative_title_and_markup_are_written_safely() {
    let mut info = info();
    info.titles.title = "A <B> & C".to_owned();
    info.titles.original = Some("Original \"Title\"".to_owned());
    let xml = nfo::movie(&info, &UniqueIds::default()).expect("movie nfo");
    assert!(xml.contains("<title>A &lt;B&gt; &amp; C</title>"));
    assert!(xml.contains("<originaltitle>Original \"Title\"</originaltitle>"));
}

#[test]
fn absent_fields_are_left_out_instead_of_written_empty() {
    let info = Info {
        titles: Titles {
            title: "Bare".to_owned(),
            ..Titles::default()
        },
        ..Info::default()
    };
    let xml = nfo::movie(&info, &UniqueIds::default()).expect("movie nfo");
    for absent in [
        "<originaltitle",
        "<plot",
        "<genre",
        "<tag",
        "<studio",
        "<year",
        "<premiered",
        "<status",
        "<rating",
        "<uniqueid",
    ] {
        assert!(!xml.contains(absent), "{absent} was written");
    }
}

#[test]
fn a_show_nfo_uses_the_tvshow_root() {
    let xml = nfo::show(&info(), &UniqueIds::default()).expect("show nfo");
    assert!(xml.contains("<tvshow>"));
    assert!(xml.contains("</tvshow>"));
    assert!(!xml.contains("<movie>"));
}

#[test]
fn a_season_nfo_carries_the_number_and_the_name() {
    let xml = nfo::season(&SeasonInfo {
        number: 2,
        name: Some("Season 2".to_owned()),
        plot: Some("More courses.".to_owned()),
        premiered: Some(date(2014, Month::February, 28)),
    })
    .expect("season nfo");
    assert!(xml.contains("<season>"));
    assert!(xml.contains("<seasonnumber>2</seasonnumber>"));
    assert!(xml.contains("<title>Season 2</title>"));
    assert!(xml.contains("<premiered>2014-02-28</premiered>"));
}

#[test]
fn an_episode_nfo_carries_aired_numbers_and_the_thumbnail() {
    let xml = nfo::episode(&EpisodeInfo {
        title: Some("Apéritif".to_owned()),
        plot: Some("The first meeting.".to_owned()),
        aired: Some(date(2013, Month::April, 4)),
        season: 1,
        episode: 1,
        thumb: Some("Hannibal S01E01-thumb.jpg".to_owned()),
    })
    .expect("episode nfo");
    assert!(xml.contains("<episodedetails>"));
    assert!(xml.contains("<aired>2013-04-04</aired>"));
    assert!(!xml.contains("<premiered"), "episodes use aired");
    assert!(xml.contains("<season>1</season>"));
    assert!(xml.contains("<episode>1</episode>"));
    assert!(xml.contains("<thumb>Hannibal S01E01-thumb.jpg</thumb>"));
}
