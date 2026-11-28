//! Artwork selection: AniList images and the TMDB payload's own choices.

use bakalibrary_layout::artwork;

use crate::support::{anime, images, movie, season_payload, show};

#[test]
fn an_anilist_entry_gives_a_poster_and_a_banner_but_no_fanart() {
    let media = anime();
    let art = artwork::anime(&media);
    assert_eq!(
        art.poster.as_deref(),
        Some(
            "https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx16498-buvcRTBx4NSm.jpg"
        )
    );
    assert_eq!(
        art.banner.as_deref(),
        Some("https://s4.anilist.co/file/anilistcdn/media/anime/banner/16498-8jpFCOcDmneX.jpg")
    );
    assert_eq!(art.fanart, None);
}

#[test]
fn a_tmdb_movie_and_show_prefer_the_textless_poster_and_backdrop() {
    for art in [artwork::movie(&movie()), artwork::show(&show())] {
        assert_eq!(
            art.poster.as_deref(),
            Some("https://image.tmdb.org/t/p/w185/textless.jpg"),
            "a textless poster wins even with fewer votes"
        );
        assert_eq!(
            art.fanart.as_deref(),
            Some("https://image.tmdb.org/t/p/w185/backdrop.jpg")
        );
        assert_eq!(art.banner, None);
    }
}

#[test]
fn a_tmdb_entry_without_images_has_no_artwork() {
    let mut movie = movie();
    movie.images = images();
    movie.images.posters.clear();
    movie.images.backdrops.clear();
    assert!(artwork::movie(&movie).is_empty());
}

#[test]
fn a_season_and_an_episode_take_their_own_images() {
    let season = season_payload();
    assert_eq!(
        artwork::season(&season).as_deref(),
        Some("https://image.tmdb.org/t/p/w185/season.jpg")
    );
    let episode = &season.episodes[0];
    assert_eq!(
        artwork::episode(episode).as_deref(),
        Some("https://image.tmdb.org/t/p/w185/still-1.jpg")
    );
}

#[test]
fn a_fallback_fills_only_the_missing_fields() {
    let art = artwork::Artwork {
        poster: Some("anilist.jpg".to_owned()),
        ..artwork::Artwork::default()
    }
    .fill_from(artwork::Artwork {
        poster: Some("tmdb.jpg".to_owned()),
        fanart: Some("tmdb-fanart.jpg".to_owned()),
        banner: None,
    });
    assert_eq!(art.poster.as_deref(), Some("anilist.jpg"));
    assert_eq!(art.fanart.as_deref(), Some("tmdb-fanart.jpg"));
}
