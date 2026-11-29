//! The `explain` ranking and its rendered table, over candidates built in
//! place of a provider search.

use bakalibrary::explain::{self, ExplainError};
use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_schema::MediaKind;

fn anilist(
    id: &str,
    titles: &[&str],
    format: Format,
    episodes: Option<u32>,
    year: Option<i32>,
) -> Candidate {
    Candidate {
        provider: Provider::Anilist,
        provider_id: id.to_owned(),
        kind: MediaKind::Anime,
        format,
        titles: titles.iter().map(|title| (*title).to_owned()).collect(),
        episodes,
        year,
        airing: false,
        season: None,
    }
}

fn ultra_romantic() -> Candidate {
    anilist(
        "125367",
        &["Kaguya-sama wa Kokurasetai: Ultra Romantic"],
        Format::Tv,
        Some(13),
        Some(2022),
    )
}

fn first_kiss() -> Candidate {
    anilist(
        "151384",
        &["Kaguya-sama wa Kokurasetai: First Kiss wa Owaranai"],
        Format::Tv,
        Some(4),
        Some(2023),
    )
}

#[test]
fn candidates_come_back_best_first() {
    let explanation = explain::rank(
        "[ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic",
        &[first_kiss(), ultra_romantic()],
    );

    let scores: Vec<f64> = explanation
        .ranked
        .iter()
        .map(|scored| scored.score)
        .collect();
    assert!(
        scores.windows(2).all(|pair| pair[0] >= pair[1]),
        "{scores:?}"
    );
}

#[test]
fn the_release_subtitle_prefers_the_matching_entry() {
    let explanation = explain::rank(
        "[ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic",
        &[first_kiss(), ultra_romantic()],
    );

    let top = &explanation.ranked[0].candidate;
    assert_eq!(top.provider_id, "125367", "{:?}", explanation.ranked);
}

#[test]
fn equal_scores_break_on_provider_id_not_input_order() {
    let twin_a = anilist("1", &["Same Title"], Format::Tv, None, None);
    let twin_b = anilist("2", &["Same Title"], Format::Tv, None, None);

    let forward = explain::rank("Same Title", &[twin_a.clone(), twin_b.clone()]);
    let backward = explain::rank("Same Title", &[twin_b, twin_a]);

    let order = |explanation: &explain::Explanation| -> Vec<String> {
        explanation
            .ranked
            .iter()
            .map(|scored| scored.candidate.provider_id.clone())
            .collect()
    };
    assert_eq!(order(&forward), order(&backward));
}

#[test]
fn the_table_lists_the_parse_the_signals_and_each_candidate() {
    let explanation = explain::rank(
        "[ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic",
        &[first_kiss(), ultra_romantic()],
    );
    let text = explain::render(&explanation, 10);

    assert!(text.contains("release: [ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic"));
    assert!(text.contains("parsed:"));
    assert!(text.contains("signals:"));
    assert!(text.contains("candidates: 2 scored, showing 2"));
    assert!(text.contains("125367"));
    assert!(text.contains("151384"));
}

#[test]
fn the_limit_caps_the_rows_but_keeps_the_total() {
    let explanation = explain::rank(
        "Kaguya-sama wa Kokurasetai",
        &[first_kiss(), ultra_romantic()],
    );
    let text = explain::render(&explanation, 1);

    assert!(text.contains("candidates: 2 scored, showing 1"));
    let rows = text.lines().filter(|line| line.contains("anilist")).count();
    assert_eq!(rows, 1, "{text}");
}

#[test]
fn the_season_lines_are_printed_after_the_table() {
    let mut explanation = explain::rank("Kaguya-sama wa Kokurasetai", &[ultra_romantic()]);
    explanation
        .season
        .push("season: top candidate 125367 resolves to 125367".to_owned());
    let text = explain::render(&explanation, 10);

    let table = text.find("125367      tv").expect("a table row");
    let season = text.find("season: top candidate").expect("the season line");
    assert!(season > table, "{text}");
}

#[test]
fn the_offline_run_says_the_season_chain_is_not_resolved() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("candidates.json");
    std::fs::write(
        &path,
        serde_json::to_string(&vec![ultra_romantic()]).expect("json"),
    )
    .expect("write");

    let candidates = explain::load_candidates(&path).expect("load");
    let explanation = explain::offline("Kaguya-sama wa Kokurasetai", &candidates);
    let text = explain::render(&explanation, 10);

    assert!(text.contains("needs the live catalog"), "{text}");
}

#[test]
fn search_notes_are_printed_after_the_table() {
    let mut explanation = explain::rank("Kaguya-sama wa Kokurasetai", &[]);
    explanation
        .notes
        .push("AniList search \"Kaguya\" failed: timeout".to_owned());
    let text = explain::render(&explanation, 10);

    assert!(text.contains("candidates: 0 scored, showing 0"));
    assert!(
        text.trim_end()
            .ends_with("note: AniList search \"Kaguya\" failed: timeout")
    );
}

#[test]
fn a_candidates_file_is_read_as_a_json_list() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("candidates.json");
    let json = serde_json::to_string(&vec![ultra_romantic()]).expect("json");
    std::fs::write(&path, json).expect("write");

    let loaded = explain::load_candidates(&path).expect("load");

    assert_eq!(loaded, vec![ultra_romantic()]);
}

#[test]
fn a_candidates_file_that_is_not_a_list_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("candidates.json");
    std::fs::write(&path, "{\"not\": \"a list\"}").expect("write");

    let error = explain::load_candidates(&path).expect_err("refused");

    assert!(matches!(error, ExplainError::Decode { .. }), "{error:?}");
}

#[test]
fn a_missing_candidates_file_is_reported_with_its_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("missing.json");

    let error = explain::load_candidates(&path).expect_err("missing");

    assert!(matches!(error, ExplainError::Read { .. }), "{error:?}");
    assert!(error.to_string().contains("missing.json"));
}
