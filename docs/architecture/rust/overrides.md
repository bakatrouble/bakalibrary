# overrides

Files: `src/overrides/mod.rs`, `review.rs`, `pin.rs`, `file.rs`, plus
`src/cli.rs`, the dispatch in `src/lib.rs` and the store's `OverrideRepo`.

`bakalibrary review`, `pin` and `overrides export|import` are the scripting
surface for the rules stored in the `override` table. The web UI is the main
editor; these commands exist so a person can list the queue, pin a release
from a script, and back the rules up to TOML. PLAN section 5.3 defines the
fields and the data model table is in section 6.

`review` and `pin` need the configuration only for `state_dir`: they open
`<state_dir>/bakalibrary.db` through `Store::connect` and otherwise contact no
provider. A command builds a multi-threaded Tokio runtime because the store is
async and the CLI entry point is not.

## Review

`ReviewReport::load` reads `Store::matches.review_queue()`: every release in
`release.state = review`, with its suggestion when the matcher stored one.
The rendering is line based:

```
release "Anime/Alpha"
  no candidates
release "Anime/Zeta"
  suggestion anilist:154587 kind=anime season=1 score=0.7230
review queue: 2 releases
```

`no candidates` means the provider search found nothing, so the only way
forward is a manual pin. A suggestion is `method = review` and links nothing
until a person accepts it or pins another ref.

## Pin

`pin <release> <ref>` takes the release path relative to its source root and
one `anilist:<id>`, `tmdb-tv:<id>` or `tmdb-movie:<id>` reference. It writes
an override whose key is the path and whose payload sets only `ref` and the
`kind` that follows from the ref. The override key is the relative path, so
if the same folder name exists under two source roots, both releases are
pinned; the result line reports the count:

```
pinned to anilist:154587 (1 release)
```

The `match` row and the release state are written with the override in one
transaction (`OverrideRepo::apply`). The row is `method = override`, has no
score, and the release becomes `matched`, so the review queue drops it before
the next rescan. The season and the episode offset stay unset: automatic
stages fill them in, and a person who wants to force them edits the rule
through the web UI or an imported TOML file.

A ref that does not parse is reported before the store is touched, and a path
with no release is `no release has the path ...`.

## Export and import

`overrides export <file>` writes every rule ordered by key; `overrides import
<file>` reads them back. The file is TOML:

```toml
# bakalibrary overrides. Import with `bakalibrary overrides import <file>`.

[[override]]
key = "Anime/Frieren"
ref = "anilist:154587"
kind = "anime"
season = 1
prefer = true
keep = true

[override.files]
"Anime/Frieren/Frieren - 01.mkv" = "s01e01"

[override.sidecars]
"Anime/Frieren/RUS Subs/Frieren - 01.ass" = "Anime/Frieren/Frieren - 01.mkv"
```

The per-file episode key is the `s01e01` text form (`EpisodeKey`'s `Display`
and `FromStr`). `ignore`, `prefer` and `keep` are written only when true;
omitted fields mean "not set", not `false`, so a rule is still a rule after a
round trip.

`prefer = true` is the per-release switch PLAN decision 3 puts on the Problems
page: when another release claims the same episode or film, the duplicate
ranking links this one instead of the release its quality would pick. The
engine resolves the rule in the linking stage and marks every claim of the
release `preferred`. The page's "Switch in" writes this release's rule and,
when the release it currently lists as the winner carries its own `prefer`
rule from an earlier switch, clears that one first: the ranking treats two
preferred claims as tied on the flag and falls back to the source order,
which would otherwise undo the switch. `ignore` and `prefer` cannot both be
set, because one says not to link the release and the other says to link it.

Import merges: a rule in the file replaces the stored rule with the same key,
and a stored rule the file omits stays. The file must not name one key twice,
and every rule is parsed and validated before the write starts;
`OverrideRepo::put_many` then writes all of them in one transaction, so an
invalid rule leaves the table unchanged. Unknown TOML fields are rejected,
which catches a typo such as `seasons` instead of `season`.

## Tests

`tests/unit/overrides.rs` seeds a real SQLite store on a temporary file and
covers the rendered queue with and without a suggestion, the empty queue, a
pin's override, match row and state, a pin shared by two source roots, the
unknown-release and bad-ref errors, a full export/import round trip, import
merging, and the rejected duplicate key, unknown field, bad episode key and
empty rule. One test drives `bakalibrary::run` through a config file to check
the state-folder URL and the dispatch. The store's own
`crates/store/tests/unit/overrides.rs` covers payload validation and the
exact-key/glob precedence.
