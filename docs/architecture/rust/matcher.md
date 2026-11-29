# matcher

Files: `crates/matcher/src/lib.rs`, `candidate.rs`, `similarity.rs`,
`score.rs`, `decision.rs`, `season/mod.rs`, `season/graph.rs`,
`episode/mod.rs`, `episode/numbering.rs`, `duplicates/mod.rs`,
`duplicates/quality.rs`.

The crate scores the candidates a provider search returned and decides whether
one is good enough to link, resolves the season through the AniList relations
and the crosswalk, maps a release's videos onto episodes, and picks one
release when several claim the same episode or film (PLAN sections 5.3, 5.4 and
decision 3). It is pure logic over provider *answers* and parsed releases: it
never builds a client. The season resolver reads entries through the
`MediaSource` trait, which the engine implements over the AniList client; the
episode mapper and the duplicate selection take their inputs as values.

## Candidates

`candidate::Candidate` is one entry a provider offered: provider, provider id,
`MediaKind`, `Format`, every title (primary titles first, then synonyms), the
episode count, the year, whether it is still airing, and its library season
(the crosswalk's TMDB season when the dataset has one, else its position in
the sequel chain) when the resolver has set one.

A movie or show that TMDB's search returns nothing for is searched on Trakt
with the same titles (`ProviderCatalog::search_trakt`, through the
`BAKALIBRARY__TRAKT_CLIENT_ID` client). Trakt's typo-tolerant search finds
spellings TMDB misses (`Adams abler` finds `Adam's Apples`, TMDB 1023). Each
hit keeps its TMDB id, so the candidate is a TMDB candidate; the top three
hits also contribute Trakt's aliases (`Adams Æbler`) as extra titles.

`Candidate::anilist` and `Candidate::anilist_entry` map the providers crate's
`SearchHit` and full `Media`; `Candidate::tmdb_movie` and
`Candidate::tmdb_show` map `MovieShort` and `TvShort`. Blank and duplicate
titles are dropped. A search hit cannot know a show's episode count or airing
state (TMDB needs the details call), so those stay `None`/`false` and simply
contribute no adjustment. A TMDB show's date is its first air date, not a
season year; scoring therefore never compares it with a release year.

`season` is the resolver's answer: the crosswalk's TMDB season when the
dataset has one, else the entry's position in the TV/ONA sequel chain, and
`None` for a film, an OVA or a standalone entry. The corpus fixture's search
hits leave it `None`, because a search hit has no relations.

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
| format | film with an episodic format, or episode with a film | -0.07 |
| episodes | highest release episode above a finished entry's count | -0.10 |
| season | season hint equals the entry's season | +0.05 |
| season | season hint and the entry's season both known and different | -0.05 |
| subtitle | entry adds a subtitle the release does not name | -0.03 |
| prefix | best provider title equals a release title | +0.03 |

The entry's season is its crosswalk TMDB season or chain position when the
resolver set one; otherwise the season its own title names (`3rd Season`,
`Season 2`, `4th Season Part 3` is season 4). Provider titles are compared
without trailing season, part, cour and movie markers (`comparison_title`), so
those markers do not lower a match; the candidate keeps its titles for display.

The year is compared only when both sides mean the same thing: a film's
release year against a film entry, or an AniList entry's own season year. A
TMDB show search hit carries the show's first air year, so it is skipped. The
episode penalty is skipped while the entry is airing. A `Special`, `Music` or
unknown format gets no format adjustment, and `Extra` or missing kind hints get
none either.

The final score is `(similarity + adjustments).clamp(0, 1)`: what is stored and
shown. `ScoredCandidate::raw` is the same sum before the clamp, and the
decision sorts and applies the margin on it. Without that, every candidate at
or above one would tie, and a subtitle that lowers a title from 1.02 to 0.98
could never separate it from its neighbour.

Provider titles are compared with `normalize_keeping_brackets`, which keeps
parenthesised text: `28 Weeks Later (Squaddies Story)` no longer reads as the
bare `28 Weeks Later`. The release side keeps the bracket-stripping form.

The subtitle adjustment (`-SUBTITLE_EXTRA`) applies when the best-matching
provider title adds a subtitle after `:`, ` - ` or `(` that the release does
not name, spaces aside. A season or part marker alone (`Cour 2`, `Season 3`,
`II`, `Final`) is not a different work and costs nothing.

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
- `season` is the entry's season — its crosswalk TMDB season or its chain
  position — when the resolver set one, otherwise the parsed season, and
  always `None` for a film;
- `episode_offset` is zero until the episode mapping stage sets it;
- `candidates` is the whole scored list as JSON.

The store writes the row and the release state together
(`Store::matches.apply`); a review with no candidates is
`Store::matches.review_without_candidate`, which clears any stale row as well.
The engine does that at the end of the match stage.

`Decision::retarget_winner` swaps the stored winner for the chain entry the
season hint resolved to, keeping the search hit's score: the thresholds
decided the franchise, and the match row must name the season entry. The
engine calls it after `SeasonResolver::resolve` when `hint_unmet` is false.

## Season resolution

`season::SeasonResolver` walks the AniList relation graph through the
`MediaSource` trait (`async fn media(id)`), which returns a full `Media`
(relations included) or `None` for an id AniList does not know. The engine
maps provider errors into `MatcherError::source`.

- `annotate(candidates, crosswalk)` gives every AniList TV/ONA candidate its
  season for scoring. The crosswalk's TMDB season wins; otherwise the entry's
  position in the chain is used. A chain position is only set when the entry
  has a TV/ONA prequel or sequel, so a standalone show or film keeps `None`
  and gets no season bonus.
- `resolve(id, hint, crosswalk)` finds the entry the release's season hint
  names. The chain is built backwards over `PREQUEL` edges to its root and
  forwards over `SEQUEL` edges as far as the hint needs. Only TV and ONA nodes
  are chain steps: films, OVAs, specials and side stories sit outside the
  chain, and a node whose crosswalk names a different TMDB show ends the walk.
  Cycles and chains longer than `MAX_CHAIN` (64) stop with a warning.
- The target is: the entry itself when it has the hint's crosswalk season;
  otherwise the first chain entry whose crosswalk maps to the hint's TMDB
  season; otherwise the hint's chain position. When neither reaches the hint,
  the entry the search matched stays the target and `hint_unmet` is true, so
  the engine can send the release to review.
- The crosswalk group (`SeasonGroup`) names the library show and season. An
  entry with a TMDB tv id groups under `tmdb-tv:<id>` with the dataset's
  season; without one it is its own AniList show (`anilist:<id>`) in season 1
  (PLAN decision 1). `base` is the episode count of the same-show, same-season
  chain entries before the target and `capacity` the total of all of them, so
  a split-cour part (two AniList entries, one TMDB season) continues the
  numbering instead of starting at one again. Both are `None` when a
  contributing entry has no episode count.
- `prequel_episodes` totals the episode counts of every same-show chain entry
  before the target, for shifting absolute numbering. `ResolvedSeason::candidate`
  is the target as a `Candidate` ready for `Decision::retarget_winner`. Its
  season is set only for a TMDB group. An AniList-own show's season 1 is a
  placeholder, so the candidate's season stays `None`: the stored match season
  is the release's own hint, and a placeholder there would reach the linking
  stage as a hint and pull the episodes onto the chain's first entry.

The rule follows the plan's "walk the SEQUEL chain to the Nth season" and
refines "N" with the crosswalk: for a show the dataset splits by TMDB season
(Kaguya-sama, Attack on Titan), the season number is the dataset's, and a
release matched on the franchise root lands on the right entry. Where the
dataset has no usable season (Re:Zero's entries all map to TMDB season 1),
the walk falls back to the Nth TV/ONA entry, which the plan already asks for.

## Episode mapping

`episode::map_episodes(release, resolved, crosswalk)` returns `None` for a
film or a music video and an `EpisodeMap` otherwise. Each assignment carries
the show it belongs to, because an overflow episode can land in a related
entry's own show. A video is skipped when its parse marks it an extra, and
when it has neither an episode number nor a special marker: a file in a
`Special`/`OVA` folder or with an `SP`/`Special` type goes to Season 00 even
without a number.

| Input | Place |
| --- | --- |
| a normal episode | the group's season, counted from 1 |
| a number above the entry's count but within the season capacity | used as it is: it is already relative to the whole TMDB season |
| a number above the season capacity | shifted by `prequel_episodes` when the shift lands inside the capacity, else an overflow |
| an overflow with a fitting relation | the related entry's own show and season, counted from its first episode |
| episode 0, a half number, an `SP`/`Special` type, or a file in a `Special`/`OVA` folder | season 0, numbered in parsed-episode order; a special without a number sorts last, by path |
| an airing entry's number above its count | kept in the season: the count is stale, not an overflow |
| a second version of the same episode | superseded; only the higher version is linked |

The overflow relation is the shortest `SIDE_STORY`, OVA or special entry that
can hold the episode (`SPECIAL` in the plan is AniList's special *format*; the
relation type is `SIDE_STORY`). A relation whose crosswalk keeps it in the
release's show is linked in that show's season (usually the specials season,
0); any other related entry is its own show, as a shared TMDB show is what
makes seasons of one show. This is the plan's Wolf's Rain case: episodes 27 to
30 belong to the OVA entry, which the dataset does not map into the TV show,
so they are linked under the OVA's own AniList show.

Season 0 numbers are assigned after the regular episodes, in parsed-episode
order, and skip numbers a regular episode in season 0 already took (a
crosswalk can put the whole entry in TMDB's specials season). A special
without an episode number (`Show - SP.mkv`, a file in `Special/`) sorts after
the numbered specials, by path, and still gets a Season 00 number. Two files are versions of one episode when
their mapped key matches, or, for specials, when their names match after the
`v2`-style token is removed; the higher `release_version` wins and the other
assignment is kept with `superseded = true` so the UI can show it.

`episode::map_show(release, show)` is the TMDB show rule from PLAN section
5.4's first bullet: the parsed (season, episode) is the key, a file without a
season takes the release folder's, and versions collapse the same way.

## Duplicate releases

`duplicates::DuplicateReport::select(claims, &ranking)` groups
`duplicates::ReleaseClaim` values by their `duplicates::LibrarySlot` and keeps
one release per slot (PLAN decision 3). A slot is one film keyed by its
`ProviderRef`, or one episode keyed by its show and `EpisodeKey`, so the same
episode number in two shows is never a duplicate. A release normally claims
several slots (one per episode); the quality is the same for all of them.

`duplicates::ReleaseQuality` comes from `ParsedRelease`: the release-wide
source and resolution, plus the highest `release_version` any file carries.
`duplicates::Ranking::new` takes `naming.release_rank` as a best-first list;
the root config's `NamingConfig::ranking()` is the one conversion. Sources are
compared as lowercase alphanumeric tokens, with `BluRay`/`BD`/`BDREMUX`/
`REMUX` folded to `bdrip`, bare `Web`/`WebDL` to `webdl`, `HDTVRip`/`TVRip` to
`hdtv`, and the DVD spellings to `dvdrip`. A source outside the list ranks
after every listed one; a release with no source token ranks after those.
Resolution is compared as pixel height (`4K` is 2160, `1920x1080` is 1080, a
bare `720` is 720), and a missing one is worse than any known one. A version compares as a
number, and no version counts as zero.

The order is: an override's `prefer` flag, the source position, the
resolution, the version, the release the manifest already links for the slot,
and finally the release path. The last two keep a rescan from moving an
unchanged library and make the result independent of input order.

`SlotChoice.duplicates` keeps the losing claims best first, each with a
`DuplicateReason` (`Override`, `Source`, `Resolution`, `Version` or `Tie`).
`DuplicateReport::problems()` pairs every duplicate with its slot; that is the
list the Problems page will show.

The engine reads an override's `prefer` flag in `link::prepare`: every claim
of a release whose resolved rule sets it is marked with
`ReleaseClaim::preferred`, which is what the ranking sees. The Problems page
sets the flag with a "Switch in" button on each duplicate row; because
`preferred` only breaks a tie among claims that have it, the page also clears
the flag on the release it currently lists as the slot's winner before it
sets the flag on the one a person picked, or two preferred claims would tie
and the ranking would fall back to the source order underneath them.

## Tests

`crates/matcher/tests/unit/` holds the tests:

- `similarity.rs` pins the measures and their edge cases;
- `score.rs` pins every adjustment, the ordering of the best pair, the
  clamping, the unclamped order and the subtitle penalty;
- `decision.rs` pins the thresholds, the tie-breaking, the state mapping, the
  two stored row shapes and the retargeted winner;
- `candidate.rs` maps the recorded AniList and TMDB search answers;
- `season.rs` pins the chain walk (hint target, positions, crosswalk seasons,
  split-cour group, cycle and missing-entry stops, multi-sequel order) and the
  candidate annotation;
- `season_support.rs` builds AniList entry JSON and crosswalk fixtures, and
  loads `fixtures/anilist-chain.json` (the real Kaguya-sama and Wolf's Rain
  entries with their relations);
- `episode.rs` pins the mapping rules, `episode_recorded.rs` replays the
  recorded Kaguya-sama and Wolf's Rain chains, and `episode_show.rs` covers
  the TMDB show keys;
- `corpus.rs` replays `fixtures/anilist-corpus.json`: 37 anime releases from
  the media host corpus, 28 with recorded AniList hits, their signals and the tuned
  decision. It also asserts that the four releases whose top candidate is a
  different work stay in review, and that the default margin is what rejects
  the closest wrong candidate. Regenerate the fixture only with a deliberate
  score or threshold change, and read the diff.
- `duplicates.rs` pins the source order and its aliases, resolution and
  version tie-breaks, the override preference, the current-link and path
  tie-breaks, independent slots and input-order independence, and
  `duplicates_quality.rs` covers the parsed quality and the claims an episode
  map makes.
