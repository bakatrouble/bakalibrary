//! The two similarity measures and the pair score built from them.

use bakalibrary_matcher::similarity::{title_similarity, token_set_jaro_winkler};

#[test]
fn identical_titles_score_one() {
    assert!(
        (title_similarity("kaguya sama wa kokurasetai", "kaguya sama wa kokurasetai") - 1.0).abs()
            < 1e-12
    );
}

#[test]
fn an_empty_side_scores_zero() {
    assert!((title_similarity("", "paprika")).abs() < 1e-12);
    assert!((title_similarity("paprika", "")).abs() < 1e-12);
    assert!((title_similarity("", "")).abs() < 1e-12);
}

#[test]
fn the_token_set_ignores_word_order() {
    let left = "kaguya sama wa kokurasetai ultra romantic";
    let right = "ultra romantic kaguya sama wa kokurasetai";
    assert!((token_set_jaro_winkler(left, right) - 1.0).abs() < 1e-12);
}

#[test]
fn an_extra_subtitle_costs_little() {
    let full = "kaguya sama wa kokurasetai ultra romantic";
    let base = "kaguya sama wa kokurasetai";
    let score = token_set_jaro_winkler(base, full);
    assert!(score > 0.9, "the shared base keeps the score high: {score}");
}

#[test]
fn the_part_before_a_subtitle_is_not_a_different_work() {
    let release = "gekijouban danmachi orion no ya";
    let entry = "gekijouban danmachi";
    assert!(title_similarity(release, entry) > 0.9);
}

#[test]
fn unrelated_titles_stay_low() {
    assert!(title_similarity("paprika", "hannibal") < 0.7);
    assert!(title_similarity("westworld", "the mentalist") < 0.6);
}

#[test]
fn the_better_of_the_two_measures_wins() {
    // A misspelling that Jaro-Winkler's prefix bonus would over-credit.
    for (left, right) in [
        ("frieren", "frierun"),
        ("shingeki no kyojin", "shingeki no kyoujin"),
        ("sousou no frieren", "sousou no frieiren"),
    ] {
        let score = title_similarity(left, right);
        let jaro = token_set_jaro_winkler(left, right);
        let levenshtein = strsim_value(left, right);
        assert!(
            (score - jaro.max(levenshtein)).abs() < 1e-12,
            "{left} / {right}: {score} is not the better of {jaro} and {levenshtein}"
        );
    }
}

#[test]
fn similarity_is_symmetric_and_bounded() {
    let pairs = [
        ("bishounen tanteidan", "pretty boy detective club"),
        ("kaguya sama", "kaguya sama wa kokurasetai"),
        ("your forma", "your forma mini"),
    ];
    for (left, right) in pairs {
        let forward = title_similarity(left, right);
        let backward = title_similarity(right, left);
        assert!((forward - backward).abs() < 1e-12, "{left} / {right}");
        assert!((0.0..=1.0).contains(&forward), "{forward} out of range");
    }
}

/// The Levenshtein half, for the cross-check above.
fn strsim_value(left: &str, right: &str) -> f64 {
    strsim::normalized_levenshtein(left, right)
}
