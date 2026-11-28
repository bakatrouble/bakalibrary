//! Family, style and hash from the font bytes.

use bakalibrary_layout::fonts::FontFace;

use super::support::{CENTURY, COLLECTION, LUCIDA};

#[test]
fn a_ttf_gives_its_family_style_and_blake3_hash() {
    let face = FontFace::parse(CENTURY).expect("the fixture font");
    assert_eq!(face.family, "Century Gothic");
    assert_eq!(face.style, "Regular");
    assert_eq!(face.hash, blake3::hash(CENTURY).to_hex().to_string());
    assert_eq!(face.hash8(), &face.hash[..8]);

    let name = face.link_name("TTF");
    assert_eq!(name, format!("Century Gothic-Regular-{}.ttf", face.hash8()));
}

#[test]
fn different_fonts_with_one_family_get_different_names() {
    let first = FontFace::parse(CENTURY).expect("the fixture font");
    let second = FontFace::parse(LUCIDA).expect("the fixture font");
    assert_ne!(first.hash8(), second.hash8());
    assert_ne!(first.link_name("ttf"), second.link_name("ttf"));
}

#[test]
fn a_collection_is_named_after_its_first_face() {
    let face = FontFace::parse(COLLECTION).expect("the fixture collection");
    assert_eq!(face.family, "Collection First");
    assert_eq!(face.style, "Regular");
    let name = face.link_name("ttc");
    assert_eq!(
        std::path::Path::new(&name)
            .extension()
            .and_then(|value| value.to_str()),
        Some("ttc")
    );
}

#[test]
fn bytes_that_are_not_a_font_are_an_error() {
    assert!(FontFace::parse(b"this is not a font").is_err());
}
