//! The tuned decisions over the recorded corpus sample.
//!
//! `fixtures/anilist-corpus.json` holds one AniList search per anime release
//! in the media host path corpus (28 found hits, 9 found nothing) and the decision
//! the default thresholds made when the constants were tuned. A change to the
//! score or to the thresholds shows up here as a diff.
//!
//! The fixture was recorded on 2026-11-28; see
//! `docs/spikes/similarity-scorer.md` for the sweep and the four releases
//! where the top candidate is a different work.

use bakalibrary_matcher::decision::{Decision, Outcome, Thresholds};

use crate::support::{Query, fixture};

fn decide(query: &Query, thresholds: Thresholds) -> Decision {
    Decision::decide(&query.signals.to_signals(), &query.candidates(), thresholds)
}

#[test]
fn the_fixture_covers_every_anime_release() {
    let fixture = fixture();
    assert_eq!(fixture.queries.len(), 37);
    assert_eq!(
        fixture
            .queries
            .iter()
            .filter(|query| query.hits.is_empty())
            .count(),
        9,
        "the other nine folder titles found nothing on AniList"
    );
}

#[test]
fn every_release_gets_the_tuned_decision() {
    let fixture = fixture();
    let mut accepted = 0;
    for query in &fixture.queries {
        let decision = decide(query, Thresholds::default());
        assert_eq!(
            decision.candidates.len(),
            query.hits.len(),
            "{}: every hit is scored",
            query.release
        );
        assert_eq!(
            decision.outcome, query.expected.outcome,
            "{}: the tuned outcome changed",
            query.release
        );
        if decision.outcome == Outcome::Accepted {
            accepted += 1;
            let winner = decision.winner().unwrap();
            assert_eq!(
                Some(winner.candidate.provider_id.clone()),
                query.expected.provider_id,
                "{}: the winner changed",
                query.release
            );
            let expected_score = query.expected.score.unwrap();
            assert!(
                (winner.score - expected_score).abs() < 1e-9,
                "{}: score {} is not {expected_score}",
                query.release,
                winner.score
            );
        }
    }
    assert_eq!(accepted, 22, "the tuned defaults accept 22 of the 37");
}

#[test]
fn no_different_work_is_accepted() {
    let fixture = fixture();
    let wrong: Vec<&str> = fixture
        .queries
        .iter()
        .filter(|query| query.expected.top_is_wrong)
        .map(|query| query.release.as_str())
        .collect();
    assert_eq!(wrong.len(), 4, "four releases have a wrong top candidate");
    for query in &fixture.queries {
        if query.expected.top_is_wrong {
            assert_eq!(
                decide(query, Thresholds::default()).outcome,
                Outcome::Review,
                "{}: the wrong top candidate must stay in review",
                query.release
            );
        }
    }
}

#[test]
fn a_release_without_hits_is_reviewed_with_no_suggestion() {
    let fixture = fixture();
    for query in fixture.queries.iter().filter(|query| query.hits.is_empty()) {
        let decision = decide(query, Thresholds::default());
        assert_eq!(decision.outcome, Outcome::Review, "{}", query.release);
        assert!(decision.winner().is_none(), "{}", query.release);
    }
}

#[test]
fn the_default_margin_is_what_keeps_the_closest_wrong_candidate_out() {
    let fixture = fixture();
    let love_live = fixture
        .queries
        .iter()
        .find(|query| {
            query
                .release
                .starts_with("Anime/[Leopard-Raws] Love Live! 2nd Season")
        })
        .expect("the Love Live release");
    let decision = decide(love_live, Thresholds::default());
    assert_eq!(decision.outcome, Outcome::Review);
    let lead = decision.candidates[0].score - decision.candidates[1].score;

    let loose = Thresholds {
        auto: 0.85,
        margin: lead - 1e-6,
    };
    assert_eq!(
        decide(love_live, loose).outcome,
        Outcome::Accepted,
        "with a margin just under the lead the spin-off would be accepted"
    );
    assert!(lead < 0.08, "the default margin has headroom above {lead}");
}
