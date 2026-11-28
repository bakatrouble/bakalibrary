# Spike: similarity scorer and thresholds

Date: 2026-11-28

## Question

Which title-similarity library should the matcher use, `strsim` or
`rapidfuzz`, and what values should `auto_threshold` and `margin` have on the
real corpus? PLAN section 5.3 scores a candidate as the better of token-set
Jaro-Winkler and normalised Levenshtein over every release/provider title
pair, then adjusts for year, format, episode count and season. Section 10 of
the plan left this spike open.

## Method

A scratch harness
(`/tmp/opencode/bakalibrary-matcher`) searched AniList for the folder title of
every anime release in the media host corpus fixture, then for the release's other
parsed title candidates when that found nothing, at 2.2 s between requests
(the AniList client's 30/min pace). This produced 28 releases with 79 hits;
nine releases found nothing, which is AniList's search being strict, not the
scorer's concern.

The harness then used the matcher's own code: `Candidate::anilist` for every
hit, `ReleaseSignals` from the parse golden file (titles, year, season, kind,
highest episode), and `Decision::decide` with the default thresholds. It wrote
the 733 (release title, provider title) pairs it scored. A Python script
(`uv run --with rapidfuzz`) recomputed each pair with `rapidfuzz` 3:
`JaroWinkler.normalized_similarity` after the same token-set partition, and
`Levenshtein.normalized_similarity`, keeping the higher. That is the same
algorithm, so the comparison isolates the implementations.

The decisions were judged by hand against the release folders: for each
release, is the top-scored entry the same work? Four of the 28 have a top
candidate that is a different work, and all four stay in review:

| Release | Top candidate | Why it is the wrong work |
| --- | --- | --- |
| `Re Zero III` | `Re:Zero ... OVAs` | an OVA, not season 3 |
| `Love Live! 2nd Season` | `Love Live! Sunshine!!` | a different franchise |
| `[VCB-Studio] Paprika` | `Paprika` (music video) | the music entry ties the 2006 film |
| `Tensei Shitara Slime ... Kanwa - Diablo Nikki` | franchise root or `Clayman REVENGE` | a recap special, not the root |

## Result

**The libraries agree.** Over 733 pairs the largest difference between
`strsim` 0.11.1 and `rapidfuzz` 3.0 is 5.55e-17 and the mean is 2.65e-18; no
pair differs by more than 1e-9. Every rank and every decision is therefore
identical. `strsim` scores a decision in 63 µs on this sample (6.3 ms for 100
decisions over each release, up to ten candidates, release build), so speed is
not a reason to prefer either.

**The score separates works, and the margin separates parts.** With the
defaults `auto_threshold = 0.85` and `margin = 0.08`, 17 of the 28 releases are
accepted automatically, all 17 to the correct work, and 11 go to review. The
nine releases with no hits are reviews with no suggestion. The reviews are
close calls of three kinds: a sequel or part with the same base title
(`Blame! 2`, `Demon Slayer Infinity Castle Part 2`, the two
`Attack on Titan` final chapters), a spin-off or mini series
(`Yani Neko Mini`, `Petit Forma`), or a top candidate of the wrong kind
(`Paprika` music video). These are exactly the cases a person should see.

The sweep at `auto_threshold = 0.85` (accepted / accepted-but-wrong of 28):

| margin | accepted | wrong |
| --- | --- | --- |
| 0.02 | 23 | 1 |
| 0.03 | 22 | 1 |
| 0.04 | 21 | 0 |
| 0.05 | 19 | 0 |
| 0.06 | 19 | 0 |
| 0.08 | 17 | 0 |
| 0.10 | 16 | 0 |
| 0.12 | 16 | 0 |

The one wrong accept below 0.04 is `Love Live! 2nd Season` to `Sunshine!!`,
whose lead is 0.033. 0.04 is the smallest margin that rejects it on this
sample, and it is only 0.007 above the wrong lead; 0.08 leaves a factor of 2.4
of headroom and costs four extra correct reviews. The threshold itself is flat
between 0.70 and 0.94 (the lowest accepted winner is 0.943, the Kaguya OVA);
0.95 drops that release into review. The AniList sample cannot set the
threshold for TMDB's localised titles, which often differ from the release
name by more than an AniList romaji title does, so 0.85 stays.

The episode-count adjustment changes six releases' scores or order and two
outcomes on the sample: the release ranges come from `parse-videos.txt`. It
demotes the `Your Forma` mini series and the `Re:Zero` OVA, and promotes
`Your Forma` and `Kaguya Ultra Romantic` from review to accepted; it also
lowers `Revue Starlight` to a 0.077 lead (still review) and reorders the
`Shingeki` and `Tensei Slime` tops. The year adjustment is not exercised by
most of the sample because the parser finds a year on only a few releases;
TMDB show hits are excluded from it because a search hit carries the show's
first air year, not the season's (a `Taxi.Driver.S02.2023` release against a
2021 show would otherwise always disagree).

## Decision

Use `strsim` 0.11.1. It is pure Rust with no C++ build step, MIT-licensed, and
numerically identical to `rapidfuzz` on the sample; the `rapidfuzz` Rust crate
would add a C++ toolchain for no accuracy gain.

Keep `auto_threshold = 0.85` and `margin = 0.08`. The sweep supports both: the
threshold has a wide stable plateau, and the margin keeps the closest wrong
candidate out with more than twice its lead. The tuning data is committed as
`crates/matcher/tests/fixtures/anilist-corpus.json`: 37 releases with their
recorded hits, signals and tuned decision, plus a flag on the four releases
whose top candidate is a different work. `crates/matcher/tests/unit/corpus.rs`
replays it, so a score or threshold change that starts accepting a wrong work
fails a test.

Operational rules for the implementation:

- normalise every provider title with `parse::normalize` before comparing; the
  release titles are already normalised;
- token-set Jaro-Winkler partitions the sorted token multisets, puts the shared
  tokens first and runs `strsim::jaro_winkler` on the two joined strings;
- keep the higher of that and `strsim::normalized_levenshtein`;
- adjust years only for films and AniList entries, never for a TMDB show hit;
- store the whole scored list in `match.candidates`, and give the top
  candidate a `match` row with `method = review` only when the search found
  something.
