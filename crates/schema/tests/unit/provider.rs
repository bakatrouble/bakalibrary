//! The provider ref text form, its serde shape and its rejections.

use std::str::FromStr;

use bakalibrary_schema::{MediaKind, ProviderKind, ProviderRef};

#[test]
fn refs_roundtrip_through_their_text_form() {
    for (text, provider, id) in [
        ("anilist:154587", ProviderKind::Anilist, 154_587),
        ("tmdb-tv:1396", ProviderKind::TmdbTv, 1396),
        ("tmdb-movie:603", ProviderKind::TmdbMovie, 603),
    ] {
        let reference = ProviderRef::from_str(text).expect("the ref parses");
        assert_eq!(reference.provider, provider);
        assert_eq!(reference.id, id);
        assert_eq!(reference.to_string(), text);
        assert_eq!(reference, ProviderRef::new(provider, id));
    }
}

#[test]
fn a_ref_knows_the_media_kind_it_names() {
    assert_eq!(
        ProviderRef::new(ProviderKind::Anilist, 1).kind(),
        MediaKind::Anime
    );
    assert_eq!(
        ProviderRef::new(ProviderKind::TmdbTv, 1).kind(),
        MediaKind::Show
    );
    assert_eq!(
        ProviderRef::new(ProviderKind::TmdbMovie, 1).kind(),
        MediaKind::Movie
    );
}

#[test]
fn malformed_refs_are_rejected() {
    for text in [
        "anilist",
        "anilist:",
        "anilist:0",
        "anilist:-3",
        "anilist:abc",
        "kitsu:1",
        "tmdb:1",
        "",
    ] {
        assert!(
            ProviderRef::from_str(text).is_err(),
            "{text:?} must not parse"
        );
    }
}

#[test]
fn a_ref_is_one_json_string() {
    let reference = ProviderRef::new(ProviderKind::TmdbTv, 65942);
    let json = serde_json::to_string(&reference).expect("the ref serialises");
    assert_eq!(json, "\"tmdb-tv:65942\"");
    let decoded: ProviderRef = serde_json::from_str(&json).expect("the ref decodes");
    assert_eq!(decoded, reference);
}

#[test]
fn a_bad_ref_in_json_names_the_value() {
    let error =
        serde_json::from_str::<ProviderRef>("\"anilist:0\"").expect_err("a zero id is not a ref");
    assert!(error.to_string().contains("anilist:0"), "{error}");
}
