# parse

Files: `crates/parse/src/lib.rs`, `filename.rs`, `release.rs`, `season.rs`,
`normalize.rs`, `types.rs`.

The crate turns release paths and video names into a `ParsedRelease`. It reads
no files and has no error type: every input is a string and every parse is
total. The pipeline calls it after `scan`, and the matcher consumes its title
candidates, season hint, kind hint and episode range.

## Parsing

anitomy-ng is the only parser for titles, episode numbers and years. It is run
through `anitomy_ng::parse_together` over all videos of a release, so sibling
context resolves folder batch ranges and a title that lives only in the parent
folder. The release folder name is parsed separately with `parse_path`, because
it often carries the only season word or a bilingual title.

Every input is NFKC-normalised first; anitomy asks for composed input.

After anitomy, `filename::clean_title` tidies the title it reported. It removes a
standalone `Gekijouban` or `Movie` at either end and sets the kind to movie
(the theatrical marker, unless the name has an episode number), turns dots
between words of two letters or more into spaces, and removes a trailing
`Rip` or `Rip by <group>` credit. Initials such as `S.H.I.E.L.D.` are left to
anitomy.
`parse_names` returns one `ParsedName` per input, in order; `parse_name` is the
single-name form.

hunch is asked for the movie, episode or extra hint only when anitomy has no
episode number, and only when its `Type` element does not already give one. It
is not used for titles or episode numbers: on the sample it merged years into
titles and missed bare episode numbers (section 1 of the plan).

Two small anitomy gaps are filled locally:

- `S03E23E24` leaves the pair in the title and returns no episode. The parser
  takes the first number (season 3, episode 23) and removes the pair from the
  title. One episode key per file is what the provider episode list offers.
- A video in an extra folder (`NC/`, `Bonus/`) or with a name marker such as
  `Creditless`, `NCOP` or `Trailer` is an extra even when anitomy reports no
  type. The scanner's folder class still decides the stored `FileRole`; this
  only keeps the parser's hint in step.

## Title candidates

`ParsedRelease::titles` is ordered and deduplicated by the normalised form:

| Source | Candidate |
| --- | --- |
| `Invariant` | the title an absolute majority of files share (a single file always counts) |
| `Folder` | the release folder title, or the loose video's title |
| `InvariantWithoutSeason` | the invariant title with its season suffix removed |
| `FolderWithoutSeason` | the folder title with its season suffix removed |
| `InvariantBase` | the part of the invariant title before ` - ` |
| `FolderBase` | the part of the folder title before ` - ` |

`Kaguya-sama wa Kokurasetai - Ultra Romantic` therefore gives the full title
and `Kaguya-sama wa Kokurasetai`. A release with a mixed-language folder and
file name (`Мир Дикого Запада` / `Westworld`) keeps both. When no title at all
parses, the bracket-stripped release name is the last resort.

The release year is the year most files agree on, falling back to the folder's
year. `ParsedRelease::episodes` is the first and last episode of the main
videos; extras are excluded.

`ParsedName::source` and `ParsedName::resolution` keep anitomy's `Source` and
`VideoResolution` elements (`BDRip`, `WEB-DL`, `BluRay`, `1080p`,
`1920x1080`). A streaming release can carry both a service tag and the rip
format as separate `Source` elements, in either order (`NF.WEB-DL`,
`WEB-DL.AMZN`); `source_value` picks the rip-format one when one of the two is
recognised, so the service tag never hides it from the duplicate ranking, and
falls back to the first element (the service tag included) when neither is a
recognised format. `ParsedRelease` takes the value most files agree on,
falling back to the release name; the duplicate ranking in the matcher
canonicalises it against `naming.release_rank`. Both fields default to `None`,
so a `parsed` JSON column written by an older build still decodes.

## Normalisation

`normalize` is the scoring key: NFKC, bracketed groups removed, transliterated
with `deunicode` (Cyrillic becomes ASCII), lowercased, every punctuation
character turned into a word break. `Kaguya-sama wa Kokurasetai!` becomes
`kaguya sama wa kokurasetai` and `Мир Дикого Запада` becomes
`mir dikogo zapada`. `strip_brackets` and `split_base` expose the two steps the
release stage also uses.

## Season hints

anitomy handles `S2`, `2nd Season`, `Season 2` and `Season II`. `season::hint`
adds the sample's other spellings:

| Spelling | Example |
| --- | --- |
| `TV-2` | `Gochuumon wa Usagi Desuka 2 [TV-2]` |
| `N сезон`, `сезон N` | `Мир Дикого Запада. 3 сезон.` |
| bare roman numeral | `Re Zero III` |

The release stage takes the season from the files when they all agree, because
a folder can be wrong (`The_Walking_Dead_(s10)` reads as season 1 in anitomy
while every file says 10). Otherwise it uses anitomy's season for the release
name, then this table. A bare roman numeral only counts when at least one file
has an episode number, so `Rocky III` stays a film.
`season::strip_suffix` removes the matched suffix for the
`*WithoutSeason` candidates; it also removes a trailing number equal to the
hint, which turns `Gochuumon wa Usagi Desuka 2` into its base title.

## Tests

`crates/parse/tests/unit/` holds the tests. `support.rs` rebuilds the media host
corpus from the scan crate's fixture and runs its scanner, so the parse tests
see the same releases and main/extras split as the pipeline.
`parse-videos.txt` records one line per video (path, title, season, episode,
kind) and `parse-releases.txt` one per release (season, year, kind, folder
title, candidates). Both are compared as a whole. Regenerate after a deliberate
parser change with:

```sh
BAKALIBRARY_UPDATE_GOLDEN=1 cargo test -p bakalibrary-parse
```

and read the diff before committing it.
