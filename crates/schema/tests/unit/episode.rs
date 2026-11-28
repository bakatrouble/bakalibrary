//! The episode key text form and its specials season.

use bakalibrary_schema::EpisodeKey;

#[test]
fn keys_print_in_the_stored_text_form() {
    assert_eq!(EpisodeKey::new(1, 2).to_string(), "s01e02");
    assert_eq!(EpisodeKey::new(12, 25).to_string(), "s12e25");
    assert_eq!(EpisodeKey::new(100, 100).to_string(), "s100e100");
    assert_eq!(EpisodeKey::special(1).to_string(), "s00e01");
}

#[test]
fn the_specials_season_is_zero() {
    assert!(EpisodeKey::special(3).is_special());
    assert!(!EpisodeKey::new(1, 3).is_special());
}

#[test]
fn keys_sort_by_season_then_episode() {
    let mut keys = vec![
        EpisodeKey::new(2, 1),
        EpisodeKey::special(2),
        EpisodeKey::new(1, 3),
        EpisodeKey::special(1),
    ];
    keys.sort();
    assert_eq!(
        keys,
        vec![
            EpisodeKey::special(1),
            EpisodeKey::special(2),
            EpisodeKey::new(1, 3),
            EpisodeKey::new(2, 1),
        ]
    );
}

#[test]
fn a_key_serialises_as_its_two_parts() {
    let key = EpisodeKey::new(3, 7);
    let json = serde_json::to_value(key).expect("the key serialises");
    assert_eq!(json, serde_json::json!({ "season": 3, "episode": 7 }));
    let decoded: EpisodeKey = serde_json::from_value(json).expect("the key decodes");
    assert_eq!(decoded, key);
}
