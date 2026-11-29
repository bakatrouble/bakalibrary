//! Threshold decisions, the sorted candidate list and the stored record.

use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_matcher::decision::{Decision, Outcome, Thresholds};
use bakalibrary_matcher::score::{PREFIX_START, ReleaseSignals, SEASON_MISMATCH};
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::{MatchMethod, ReleaseState};
use time::OffsetDateTime;

fn candidate(id: &str, title: &str) -> Candidate {
    Candidate {
        provider: Provider::Anilist,
        provider_id: id.to_owned(),
        kind: MediaKind::Anime,
        format: Format::Tv,
        titles: vec![title.to_owned()],
        episodes: None,
        year: None,
        airing: false,
        season: None,
    }
}

fn signals(title: &str) -> ReleaseSignals {
    ReleaseSignals {
        titles: vec![title.to_owned()],
        ..ReleaseSignals::default()
    }
}

fn evaluate(titles: &[&str], thresholds: Thresholds) -> Decision {
    let candidates: Vec<Candidate> = titles
        .iter()
        .enumerate()
        .map(|(index, title)| candidate(&(index + 1).to_string(), title))
        .collect();
    Decision::decide(&signals("sousou no frieren"), &candidates, thresholds)
}

#[test]
fn the_default_thresholds_are_the_plan_values() {
    let thresholds = Thresholds::default();
    assert!((thresholds.auto - 0.85).abs() < 1e-12);
    assert!((thresholds.margin - 0.08).abs() < 1e-12);
}

#[test]
fn a_clear_winner_is_accepted() {
    let decision = evaluate(
        &["Sousou no Frieren", "unrelated title"],
        Thresholds::default(),
    );
    assert_eq!(decision.outcome, Outcome::Accepted);
    assert_eq!(decision.winner().unwrap().candidate.provider_id, "1");
    assert!((decision.winner().unwrap().score - 1.0).abs() < 1e-12);
}

#[test]
fn a_single_candidate_only_needs_the_threshold() {
    let decision = evaluate(&["Sousou no Frieren"], Thresholds::default());
    assert_eq!(decision.outcome, Outcome::Accepted);
}

#[test]
fn a_low_score_goes_to_review_even_without_a_runner_up() {
    let decision = evaluate(&["a completely different title"], Thresholds::default());
    assert_eq!(decision.outcome, Outcome::Review);
    assert_eq!(decision.candidates.len(), 1, "the candidates are kept");
}

#[test]
fn no_candidates_is_a_review_without_a_winner() {
    let decision = Decision::decide(&signals("frieren"), &[], Thresholds::default());
    assert_eq!(decision.outcome, Outcome::Review);
    assert!(decision.winner().is_none());
    assert!(decision.candidates.is_empty());
    assert_eq!(decision.state(), ReleaseState::Review);
}

#[test]
fn two_equal_scores_go_to_review() {
    let decision = evaluate(
        &["Sousou no Frieren", "Sousou no Frieren"],
        Thresholds::default(),
    );
    assert_eq!(decision.outcome, Outcome::Review);
    assert!((decision.candidates[0].score - decision.candidates[1].score).abs() < 1e-12);
}

#[test]
fn a_lead_below_the_margin_goes_to_review() {
    let titles = ["Sousou no Frieren", "Sousou no Frieren II"];
    let open = evaluate(
        &titles,
        Thresholds {
            auto: 0.0,
            margin: 0.0,
        },
    );
    // The margin compares unclamped scores (`raw`), so the lead does too.
    let lead = open.candidates[0].raw - open.candidates[1].raw;
    assert!(lead > 0.0 && lead < 0.08, "the fixture lead is {lead}");

    let decision = evaluate(
        &titles,
        Thresholds {
            auto: 0.85,
            margin: 0.08,
        },
    );
    assert_eq!(decision.outcome, Outcome::Review);

    let decision = evaluate(
        &titles,
        Thresholds {
            auto: 0.85,
            margin: lead,
        },
    );
    assert_eq!(
        decision.outcome,
        Outcome::Accepted,
        "a lead equal to the margin passes"
    );
    let decision = evaluate(
        &titles,
        Thresholds {
            auto: 0.85,
            margin: lead + 1e-6,
        },
    );
    assert_eq!(decision.outcome, Outcome::Review);
}

#[test]
fn the_candidates_are_sorted_and_ties_break_on_the_provider_id() {
    let decision = evaluate(
        &["unrelated title", "Sousou no Frieren", "Sousou no Frieren"],
        Thresholds {
            auto: 0.0,
            margin: 0.0,
        },
    );
    let scores: Vec<f64> = decision
        .candidates
        .iter()
        .map(|scored| scored.score)
        .collect();
    assert!(scores.windows(2).all(|pair| pair[0] >= pair[1]));
    assert_eq!(decision.candidates[0].candidate.provider_id, "2");
    assert_eq!(decision.candidates[1].candidate.provider_id, "3");
    assert_eq!(
        decision.candidates[2].candidate.provider_id, "1",
        "the unrelated title is last"
    );
}

#[test]
fn the_state_maps_from_the_outcome() {
    let accepted = evaluate(&["Sousou no Frieren"], Thresholds::default());
    assert_eq!(accepted.state(), ReleaseState::Matched);
    let review = evaluate(&["unrelated"], Thresholds::default());
    assert_eq!(review.state(), ReleaseState::Review);
}

#[test]
fn an_accepted_decision_builds_an_auto_match_row() {
    let mut winner = candidate("154587", "Sousou no Frieren");
    winner.kind = MediaKind::Anime;
    winner.year = Some(2023);
    winner = winner.with_season(Some(1));
    let signals = ReleaseSignals {
        titles: vec!["sousou no frieren".to_owned()],
        season: Some(1),
        ..ReleaseSignals::default()
    };
    let decision = Decision::decide(&signals, &[winner], Thresholds::default());
    let record = decision
        .record(7, &signals, OffsetDateTime::from_unix_timestamp(0).unwrap())
        .unwrap()
        .unwrap();

    assert_eq!(record.release_id, 7);
    assert_eq!(record.provider, "anilist");
    assert_eq!(record.provider_id, "154587");
    assert_eq!(record.kind, MediaKind::Anime);
    assert_eq!(record.season, Some(1));
    assert_eq!(record.episode_offset, 0);
    assert!((record.score.unwrap() - 1.0).abs() < 1e-12);
    assert_eq!(record.method, MatchMethod::Auto);
    assert_eq!(record.candidates.as_array().unwrap().len(), 1);
    assert!(record.candidates[0]["score"].is_number());
    assert_eq!(record.candidates[0]["candidate"]["provider_id"], "154587");
}

#[test]
fn a_review_keeps_its_suggestion_as_a_review_row() {
    let signals = ReleaseSignals {
        titles: vec!["frieren".to_owned()],
        ..ReleaseSignals::default()
    };
    let decision = Decision::decide(
        &signals,
        &[candidate("154587", "Sousou no Frieren II")],
        Thresholds {
            auto: 0.99,
            margin: 0.0,
        },
    );
    assert_eq!(decision.outcome, Outcome::Review);
    let record = decision
        .record(7, &signals, OffsetDateTime::from_unix_timestamp(0).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.method, MatchMethod::Review);
    assert_eq!(record.provider_id, "154587");
    assert_eq!(record.candidates.as_array().unwrap().len(), 1);
}

#[test]
fn a_review_without_candidates_builds_no_row() {
    let signals = signals("frieren");
    let decision = Decision::decide(&signals, &[], Thresholds::default());
    assert_eq!(
        decision
            .record(7, &signals, OffsetDateTime::from_unix_timestamp(0).unwrap())
            .unwrap(),
        None
    );
}

#[test]
fn a_film_never_records_a_season() {
    let mut film = candidate("1943", "Paprika");
    film.format = Format::Movie;
    film = film.with_season(Some(2));
    let signals = ReleaseSignals {
        titles: vec!["paprika".to_owned()],
        season: Some(2),
        ..ReleaseSignals::default()
    };
    let decision = Decision::decide(&signals, &[film], Thresholds::default());
    let record = decision
        .record(1, &signals, OffsetDateTime::from_unix_timestamp(0).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.season, None);
}

#[test]
fn an_episodic_entry_falls_back_to_the_parsed_season() {
    let signals = ReleaseSignals {
        titles: vec!["hannibal".to_owned()],
        season: Some(3),
        ..ReleaseSignals::default()
    };
    let mut show = candidate("40008", "Hannibal");
    show.kind = MediaKind::Show;
    let decision = Decision::decide(&signals, &[show], Thresholds::default());
    let record = decision
        .record(1, &signals, OffsetDateTime::from_unix_timestamp(0).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.season, Some(3));
}

#[test]
fn a_retargeted_winner_is_the_entry_the_record_names() {
    let signals = ReleaseSignals {
        titles: vec!["re zero".to_owned()],
        season: Some(2),
        ..ReleaseSignals::default()
    };
    let mut root = candidate("21355", "Re:Zero");
    root.season = Some(1);
    let mut decision = Decision::decide(&signals, &[root], Thresholds::default());
    let target = candidate("108632", "Re:Zero kara Hajimeru Isekai Seikatsu 2nd Season")
        .with_season(Some(2));
    decision.retarget_winner(target);
    let record = decision
        .record(7, &signals, OffsetDateTime::from_unix_timestamp(0).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(record.provider_id, "108632");
    assert_eq!(record.season, Some(2));
    assert!(
        (record.score.unwrap() - (1.0 - SEASON_MISMATCH + PREFIX_START)).abs() < 1e-12,
        "the search hit score stays, less its season mismatch: {:?}",
        record.score
    );
}
