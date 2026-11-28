//! The desired output tree entries: constructors and their JSON form.

use bakalibrary_schema::{DesiredContent, DesiredEntry};

#[test]
fn each_kind_carries_what_the_sync_stage_needs() {
    let directory = DesiredEntry::directory("Movies/Tremors (1990) [tmdbid-9362]");
    assert_eq!(directory.content, DesiredContent::Directory);

    let symlink = DesiredEntry::symlink(
        "Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv",
        "/data/media/Movies/Tremors (1990)/Tremors.mkv",
    );
    assert_eq!(
        symlink.content,
        DesiredContent::Symlink {
            target: "/data/media/Movies/Tremors (1990)/Tremors.mkv".to_owned()
        }
    );

    let nfo = DesiredEntry::nfo("Movies/Tremors (1990) [tmdbid-9362]/movie.nfo", "<movie/>");
    assert!(matches!(nfo.content, DesiredContent::Nfo { .. }));

    let image = DesiredEntry::image(
        "Movies/Tremors (1990) [tmdbid-9362]/poster.jpg",
        "https://image.tmdb.org/t/p/w185/poster.jpg",
    );
    assert_eq!(
        image.content,
        DesiredContent::Image {
            url: "https://image.tmdb.org/t/p/w185/poster.jpg".to_owned()
        }
    );
}

#[test]
fn an_entry_round_trips_through_json() {
    let entry = DesiredEntry::image("poster.jpg", "https://example.invalid/poster.jpg");
    let json = serde_json::to_value(&entry).expect("serialise");
    assert_eq!(json["content"]["kind"], "image");
    assert_eq!(json["path"], "poster.jpg");
    let back: DesiredEntry = serde_json::from_value(json).expect("deserialise");
    assert_eq!(back, entry);
}
