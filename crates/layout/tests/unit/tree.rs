//! The desired tree of a release: paths, symlinks, NFOs, artwork and extras.

use std::path::Path;

use bakalibrary_layout::{DesiredTree, Movie, ReleaseFiles, Show};
use bakalibrary_matcher::episode::EpisodeMap;
use bakalibrary_schema::{DesiredContent, EpisodeKey, FileRole};

use crate::support::{
    ROOT, anime, anime_ref, assignment, association, crosswalk, map, movie, naming, scanned,
    season_payload, show, show_ref, sidecar,
};

fn entries(tree: DesiredTree) -> Vec<(String, DesiredContent)> {
    tree.into_entries()
        .into_iter()
        .map(|entry| (entry.path, entry.content))
        .collect()
}

fn content<'a>(entries: &'a [(String, DesiredContent)], path: &str) -> &'a DesiredContent {
    entries.iter().find(|(entry, _)| entry == path).map_or_else(
        || panic!("{path} is missing from {entries:#?}"),
        |(_, content)| content,
    )
}

fn symlink<'a>(entries: &'a [(String, DesiredContent)], path: &str) -> &'a str {
    match content(entries, path) {
        DesiredContent::Symlink { target } => target,
        other => panic!("{path} is {other:?}, not a symlink"),
    }
}

fn image_url<'a>(entries: &'a [(String, DesiredContent)], path: &str) -> &'a str {
    match content(entries, path) {
        DesiredContent::Image { url } => url,
        other => panic!("{path} is {other:?}, not an image"),
    }
}

fn nfo(entries: &[(String, DesiredContent)], path: &str) -> String {
    match content(entries, path) {
        DesiredContent::Nfo { xml } => xml.clone(),
        other => panic!("{path} is {other:?}, not an NFO"),
    }
}

#[test]
fn a_film_release_links_the_video_its_sidecar_and_an_extra() {
    let film = Movie::from_tmdb(&movie(), naming()).expect("movie");
    assert_eq!(film.folder, "Movies/Tremors (1990) [tmdbid-9362]");

    let release = scanned(
        "Movies/Tremors (1990)",
        &[
            ("Movies/Tremors (1990)/Tremors.mkv", FileRole::Video),
            (
                "Movies/Tremors (1990)/Bonus/Featurette.mkv",
                FileRole::Extra,
            ),
        ],
    );
    let sidecars = association(vec![sidecar(
        "Movies/Tremors (1990)/Tremors.mkv",
        "Movies/Tremors (1990)/RUS Sound/Tremors.mka",
        Some("AVO Гаврилов"),
        "rus",
    )]);
    let files = ReleaseFiles {
        root: Path::new(ROOT),
        release: &release,
        sidecars: &sidecars,
    };

    let tree = entries(film.desired(&files));
    let paths: Vec<&str> = tree.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths.first(), Some(&"Movies"));
    assert!(tree.windows(2).all(|pair| pair[0].0 < pair[1].0));

    assert_eq!(
        symlink(
            &tree,
            "Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv"
        ),
        "/data/media/Movies/Tremors (1990)/Tremors.mkv"
    );
    assert_eq!(
        symlink(
            &tree,
            "Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).AVO Гаврилов.rus.mka"
        ),
        "/data/media/Movies/Tremors (1990)/RUS Sound/Tremors.mka"
    );
    assert_eq!(
        symlink(
            &tree,
            "Movies/Tremors (1990) [tmdbid-9362]/extras/Featurette.mkv"
        ),
        "/data/media/Movies/Tremors (1990)/Bonus/Featurette.mkv"
    );
    assert_eq!(
        image_url(&tree, "Movies/Tremors (1990) [tmdbid-9362]/poster.jpg"),
        "https://image.tmdb.org/t/p/w185/textless.jpg"
    );
    assert_eq!(
        image_url(&tree, "Movies/Tremors (1990) [tmdbid-9362]/fanart.jpg"),
        "https://image.tmdb.org/t/p/w185/backdrop.jpg"
    );
    let xml = nfo(&tree, "Movies/Tremors (1990) [tmdbid-9362]/movie.nfo");
    assert!(xml.contains("<title>Tremors</title>"));
    assert!(xml.contains("<uniqueid type=\"tmdb\">9362</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"imdb\">tt0100814</uniqueid>"));
    assert!(!xml.contains("<originaltitle"));
}

#[test]
fn a_tmdb_show_release_links_episodes_their_nfos_and_the_season_metadata() {
    let show = Show::from_tmdb(&show(), &[season_payload()], naming()).expect("show");
    assert_eq!(show.folder, "Shows/Hannibal (2013) [tmdbid-40008]");

    let release = scanned(
        "Series/Hannibal.S01",
        &[
            ("Series/Hannibal.S01/Hannibal.S01E01.mkv", FileRole::Video),
            ("Series/Hannibal.S01/Hannibal.S01E02.mkv", FileRole::Video),
            ("Series/Hannibal.S01/Hannibal.S01E02v2.mkv", FileRole::Video),
            ("Series/Hannibal.S01/NC/OP1.mkv", FileRole::Extra),
        ],
    );
    let map: EpisodeMap = map(
        show_ref(),
        vec![
            assignment("Hannibal.S01E01.mkv", show_ref(), EpisodeKey::new(1, 1)),
            assignment("Hannibal.S01E02.mkv", show_ref(), EpisodeKey::new(1, 2)),
            superseded("Hannibal.S01E02v2.mkv", show_ref(), EpisodeKey::new(1, 2)),
        ],
    );
    let sidecars = association(vec![
        sidecar(
            "Series/Hannibal.S01/Hannibal.S01E01.mkv",
            "Series/Hannibal.S01/RUS Subs/Hannibal.S01E01.rus.srt",
            None,
            "rus",
        ),
        sidecar(
            "Series/Hannibal.S01/Hannibal.S01E02v2.mkv",
            "Series/Hannibal.S01/RUS Subs/Hannibal.S01E02v2.rus.srt",
            None,
            "rus",
        ),
    ]);
    let files = ReleaseFiles {
        root: Path::new(ROOT),
        release: &release,
        sidecars: &sidecars,
    };

    let tree = entries(show.desired(&files, &map).expect("tree"));
    let folder = "Shows/Hannibal (2013) [tmdbid-40008]";
    assert_eq!(
        symlink(&tree, &format!("{folder}/Season 01/Hannibal S01E01.mkv")),
        "/data/media/Series/Hannibal.S01/Hannibal.S01E01.mkv"
    );
    assert_eq!(
        symlink(
            &tree,
            &format!("{folder}/Season 01/Hannibal S01E01.rus.srt")
        ),
        "/data/media/Series/Hannibal.S01/RUS Subs/Hannibal.S01E01.rus.srt"
    );
    // The superseded version and its sidecar are not linked.
    assert!(
        !tree
            .iter()
            .any(|(path, _)| path.contains("S01E02v2") || path.contains("E02.rus"))
    );
    assert!(
        !tree
            .iter()
            .any(|(path, _)| path.contains("Hannibal S01E02.rus")),
        "the second episode has no sidecar of its own"
    );
    assert!(
        nfo(&tree, &format!("{folder}/Season 01/Hannibal S01E01.nfo"))
            .contains("<aired>2013-04-04</aired>")
    );
    assert_eq!(
        image_url(
            &tree,
            &format!("{folder}/Season 01/Hannibal S01E01-thumb.jpg")
        ),
        "https://image.tmdb.org/t/p/w185/still-1.jpg"
    );
    assert!(
        nfo(&tree, &format!("{folder}/Season 01/season.nfo"))
            .contains("<seasonnumber>1</seasonnumber>")
    );
    assert_eq!(
        image_url(&tree, &format!("{folder}/Season 01/poster.jpg")),
        "https://image.tmdb.org/t/p/w185/season.jpg"
    );
    assert_eq!(
        symlink(&tree, &format!("{folder}/extras/OP1.mkv")),
        "/data/media/Series/Hannibal.S01/NC/OP1.mkv"
    );
    assert!(nfo(&tree, &format!("{folder}/tvshow.nfo")).contains("<tvshow>"));
}

#[test]
fn an_anime_without_a_tmdb_show_is_its_own_anilist_show() {
    let show = Show::from_anilist(&anime(), None, naming()).expect("show");
    assert_eq!(
        show.folder,
        "Anime (bakalibrary)/Shingeki no Kyojin (2013) [anilistid-16498]"
    );

    let release = scanned(
        "Anime/[VCB-Studio] Shingeki no Kyojin",
        &[("[VCB-Studio] Shingeki no Kyojin - 01.mkv", FileRole::Video)],
    );
    let map = map(
        anime_ref(),
        vec![assignment(
            "[VCB-Studio] Shingeki no Kyojin - 01.mkv",
            anime_ref(),
            EpisodeKey::new(1, 1),
        )],
    );
    let sidecars = association(Vec::new());
    let files = ReleaseFiles {
        root: Path::new(ROOT),
        release: &release,
        sidecars: &sidecars,
    };

    let tree = entries(show.desired(&files, &map).expect("tree"));
    let folder = "Anime (bakalibrary)/Shingeki no Kyojin (2013) [anilistid-16498]";
    assert_eq!(
        symlink(
            &tree,
            &format!("{folder}/Season 01/Shingeki no Kyojin S01E01.mkv")
        ),
        "/data/media/Anime/[VCB-Studio] Shingeki no Kyojin/[VCB-Studio] Shingeki no Kyojin - 01.mkv"
    );
    // No TMDB episode data: only the minimal season NFO is written.
    assert!(
        nfo(&tree, &format!("{folder}/Season 01/season.nfo"))
            .contains("<seasonnumber>1</seasonnumber>")
    );
    assert!(!tree.iter().any(|(path, _)| path.ends_with("S01E01.nfo")));
    assert!(
        !tree
            .iter()
            .any(|(path, _)| path.contains("S01E01-thumb.jpg"))
    );
    let xml = nfo(&tree, &format!("{folder}/tvshow.nfo"));
    assert!(xml.contains("<uniqueid type=\"AniList\">16498</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"MAL\">16498</uniqueid>"));
    assert!(xml.contains("<originaltitle>Attack on Titan</originaltitle>"));
    assert!(xml.contains("<tag>進撃の巨人</tag>"));
}

#[test]
fn a_grouped_anime_show_takes_the_tmdb_folder_and_keeps_anilist_artwork() {
    let show = Show::from_grouped_anime(
        &anime(),
        &crosswalk(),
        &show(),
        &[season_payload()],
        naming(),
    )
    .expect("show");
    assert_eq!(
        show.folder,
        "Anime (bakalibrary)/Hannibal (2013) [tmdbid-40008]"
    );
    let release = scanned("Anime/Hannibal", &[]);
    let files = ReleaseFiles {
        root: Path::new(ROOT),
        release: &release,
        sidecars: &association(Vec::new()),
    };
    let tree = entries(
        show.desired(&files, &map(show_ref(), Vec::new()))
            .expect("tree"),
    );
    let folder = "Anime (bakalibrary)/Hannibal (2013) [tmdbid-40008]";
    assert_eq!(
        image_url(&tree, &format!("{folder}/poster.jpg")),
        "https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx16498-buvcRTBx4NSm.jpg"
    );
    assert_eq!(
        image_url(&tree, &format!("{folder}/banner.jpg")),
        "https://s4.anilist.co/file/anilistcdn/media/anime/banner/16498-8jpFCOcDmneX.jpg"
    );
    assert_eq!(
        image_url(&tree, &format!("{folder}/fanart.jpg")),
        "https://image.tmdb.org/t/p/w185/backdrop.jpg"
    );
    let xml = nfo(&tree, &format!("{folder}/tvshow.nfo"));
    assert!(xml.contains("<uniqueid type=\"tmdb\">40008</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"AniList\">16498</uniqueid>"));
    assert!(xml.contains("<uniqueid type=\"AniDB\">9541</uniqueid>"));
    assert!(xml.contains("<tag>Shingeki no Kyojin</tag>"));
    assert!(xml.contains("<tag>Attack on Titan</tag>"));
}

#[test]
fn an_anime_film_carries_the_anilist_id_in_the_nfo() {
    let film = Movie::from_anilist(&anime(), None, None, naming()).expect("movie");
    assert_eq!(
        film.folder,
        "Anime Movies/Shingeki no Kyojin (2013) [anilistid-16498]"
    );
    assert!(
        film.nfo
            .contains("<uniqueid type=\"AniList\">16498</uniqueid>")
    );
    assert!(film.nfo.contains("<plot>Several hundred years ago"));
    assert!(
        film.nfo
            .contains("Eren vows that he will murder every single titan &amp; take revenge.")
    );
}

#[test]
fn an_anilist_movie_takes_the_tmdb_fanart_but_keeps_the_anilist_poster() {
    let mut tmdb = movie();
    tmdb.images.posters.clear();
    let film = Movie::from_anilist(
        &anime(),
        Some(&bakalibrary_providers::crosswalk::CrosswalkEntry {
            tmdb_tv: None,
            tmdb_movies: vec![9362],
            ..crosswalk()
        }),
        Some(&tmdb),
        naming(),
    )
    .expect("movie");
    assert_eq!(
        film.artwork.poster.as_deref(),
        Some(
            "https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx16498-buvcRTBx4NSm.jpg"
        )
    );
    assert_eq!(
        film.artwork.fanart.as_deref(),
        Some("https://image.tmdb.org/t/p/w185/backdrop.jpg")
    );
    assert!(film.nfo.contains("<uniqueid type=\"tmdb\">9362</uniqueid>"));
}

fn superseded(
    rel_path: &str,
    show: bakalibrary_schema::ProviderRef,
    key: EpisodeKey,
) -> bakalibrary_matcher::episode::EpisodeAssignment {
    let mut assignment = assignment(rel_path, show, key);
    assignment.superseded = true;
    assignment
}

#[test]
fn a_grouped_anime_tag_never_repeats_the_original_title() {
    // TMDB's original name equals the entry's romaji, and the English title is
    // the display name. The romaji is already `<originaltitle>`, so it must
    // not also become a `<tag>`; only the remaining native title may.
    let mut payload = show();
    payload.name = "Attack on Titan: The Show".to_owned();
    payload.original_name = "Shingeki no Kyojin".to_owned();
    let naming = bakalibrary_layout::titles::Naming {
        tmdb_title: bakalibrary_layout::titles::TmdbTitle::English,
        ..naming()
    };
    let show =
        Show::from_grouped_anime(&anime(), &crosswalk(), &payload, &[], naming).expect("show");
    assert!(
        show.nfo
            .contains("<originaltitle>Shingeki no Kyojin</originaltitle>")
    );
    assert!(
        !show.nfo.contains("<tag>Shingeki no Kyojin</tag>"),
        "the alternative title is not a tag as well"
    );
    assert!(show.nfo.contains("<tag>Attack on Titan</tag>"));
    assert!(show.nfo.contains("<tag>進撃の巨人</tag>"));
}
