# explain

Files: `src/explain.rs`, plus `src/cli.rs` and the dispatch in `src/lib.rs`.

`bakalibrary explain <NAME>` shows how one release folder name scores against
the provider candidates. It exists to trace a surprising match: each row
prints the score and every adjustment term, so the cause is visible.

## Inputs

- `NAME` is a release folder name, parsed with `parse_release(name, &[])`. No
  video files are passed, so episode and source hints come from the name only.
- Candidates come from one of two places:
  - the live providers, through the catalog `serve` builds
    (`serve::provider_catalog`): AniList for every query title, and TMDB as
    a movie and as a show. The store is opened for the provider metadata cache;
  - `--candidates <FILE>`, a JSON list of `Candidate` values. This path reads
    no config and makes no network call.

## Output

1. `parsed`: folder title, titles, season, year, kind, source, resolution.
2. `signals`: the normalised titles and last episode the score reads.
3. `candidates`: the total scored and the rows shown (`--limit`, default 10),
   best first. Each row shows the score, the similarity and the year, format,
   season and episode adjustments, then the provider, id, format, episode
   count, year and first title.
4. `season:` lines for the top candidate, from the same season resolver the
   matching stage runs: the entry it targets, its chain position, its group,
   the library season a match would store, and the release's season hint. With
   `--candidates` the chain needs the live catalog, so the line says the season
   was not resolved.
5. `note:` lines for failed searches, such as TMDB without a token.

## Ordering

`rank` sorts by score, best first. Ties break on provider name, then provider
id, so the order does not depend on the input order. The ranking is the
matcher's `score()`; `explain` adds no scoring of its own.

## Limits

- The season lines describe the top candidate only. The pipeline retargets a
  match only when it is accepted, which `explain` does not decide; the line
  shows what the resolver would store if it were.
- A name without a year, format or episode hint gets zero for those terms. Only
  title similarity decides, which is the case for most folder names.
- Live search uses the parsed titles, at most three per run, so a title the
  parser splits oddly may not reach the provider.

## Tests

`tests/unit/explain.rs` covers ordering, the tie rule, the rendered table, the
limit, the season note, search notes and the candidates file. The CLI parse
tests are in `tests/unit/cli.rs`.
