# matcher

Files: `crates/matcher/src/lib.rs`, `candidate.rs`, `similarity.rs`,
`score.rs`, `decision.rs`.

The crate scores the candidates a provider search returned and decides whether
one is good enough to link. It is pure: it holds the provider *answers*, not
the clients, so the scoring rules can be tested against recorded data and the
season resolver can fill in facts before a decision is made. The crate owns
the `candidate` module of PLAN section 5.3; search orchestration, season
resolution and episode mapping land on top of it.

## Candidates

`candidate::Candidate` is one entry a provider offered: provider, provider id,
`MediaKind`, `Format`, every title (primary titles first, then synonyms), the
episode count, the year, whether it is still airing, and its position in the
sequel chain when the resolver has set one.

`Candidate::anilist`, `Candidate::tmdb_movie` and `Candidate::tmdb_show` map
the providers crate's `SearchHit`, `MovieShort` and `TvShort`. Blank and
duplicate titles are dropped. A search hit cannot know a show's episode count
or airing state (TMDB needs the details call), so those stay `None`/`false`
and simply contribute no adjustment. A TMDB show's date is its first air date,
not a season year; scoring therefore never compares it with a release year.

`Format` folds AniList's formats and TMDB's kinds into the distinctions the
score uses. `episodic()` is `TV`, `TV_SHORT`, `ONA` and `OVA` — the formats
PLAN section 5.3 lists for an episode release — and `film()` is `MOVIE`.

## Similarity

`similarity::title_similarity(left, right)` takes two normalised titles (the
form `bakalibrary_parse::normalize` produces) and returns the higher of:

- `token_set_jaro_winkler`: split into tokens, sort both multisets, take the
  tokens they share and put them first, then run `strsim::jaro_winkler` over
  the two joined strings. Word order and an extra subtitle cost little.
- `strsim::normalized_levenshtein`: catches a misspelling that the
  Jaro-Winkler prefix bonus would over-credit.

An empty side scores zero. The library choice and the corpus comparison are
in `docs/spikes/similarity-scorer.md`: `strsim` 0.11.1 matches Python
`rapidfuzz` to floating-point noise and needs no C++ toolchain.

## Score

`score::score` takes a `ReleaseSignals` (the parser's normalised titles, year,
season hint, highest episode and kind hint) and one candidate. The base is the
best similarity over every release-title / provider-title pair; the provider
title is normalised with `parse::normalize` first. Four adjustments follow:

| Part | Rule | Value |
| --- | --- | --- |
| year | exact match | +0.04 |
| year | both known and different | -0.10 |
| format | film with film, or episode with an episodic format | +0.03 |
| format | film with an episodic format, or episode with a film | -0.05 |
| episodes | highest release episode above a finished entry's count | -0.10 |
| season | season hint equals the entry's chain position | +0.05 |

The year is compared only when both sides mean the same thing: a film's
release year against a film entry, or an AniList entry's own season year. A
TMDB show search hit carries the show's first air year, so it is skipped. The
episode penalty is skipped while the entry is airing. A `Special`, `Music` or
unknown format gets no format adjustment, and `Extra` or missing kind hints get
none either.

The final score is `(similarity + adjustments).clamp(0, 1)`.
`ScoredCandidate` keeps the similarity, the four adjustment parts and the
final score, so a review page can say why a candidate placed where it did.

## Decision

`decision::Decision::decide` scores every candidate, sorts by score descending
and then by provider id, and applies `Thresholds { auto, margin }`:

- no candidates: review, with nothing to store in `match`;
- winner below `auto`: review;
- a runner-up within `margin` of the winner: review;
- otherwise accepted.

`Thresholds::default()` is `0.85` / `0.08`, the values the corpus sweep
supports and the config defaults. The root config converts
`[matching] auto_threshold` and `margin` into this type; the crate does not
read configuration.

`Decision::state()` maps accepted to `ReleaseState::Matched` and review to
`ReleaseState::Review`. `Decision::record(release_id, signals, decided_at)`
builds the `MatchRecord`:

- an accepted decision is `method = auto`; a reviewed one is
  `method = review` and carries the best candidate as a suggestion that links
  nothing;
- `season` is the entry's chain position when the resolver set one, otherwise
  the parsed season, and always `None` for a film;
- `episode_offset` is zero until the episode mapping stage sets it;
- `candidates` is the whole scored list as JSON.

The store writes the row and the release state together
(`Store::matches.apply`); a review with no candidates is
`Store::matches.review_without_candidate`, which clears any stale row as well.
The engine does that at the end of the match stage.

## Tests

`crates/matcher/tests/unit/` holds the tests:

- `similarity.rs` pins the measures and their edge cases;
- `score.rs` pins every adjustment, the ordering of the best pair and the
  clamping;
- `decision.rs` pins the thresholds, the tie-breaking, the state mapping and
  the two stored row shapes;
- `candidate.rs` maps the recorded AniList and TMDB search answers;
- `corpus.rs` replays `fixtures/anilist-corpus.json`: 37 anime releases from
  the media host corpus, 28 with recorded AniList hits, their signals and the tuned
  decision. It also asserts that the four releases whose top candidate is a
  different work stay in review, and that the default margin is what rejects
  the closest wrong candidate. Regenerate the fixture only with a deliberate
  score or threshold change, and read the diff.
