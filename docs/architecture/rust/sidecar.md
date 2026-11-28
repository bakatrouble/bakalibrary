# sidecar

Files: `crates/sidecar/src/lib.rs`, `associate.rs`, `finalize.rs`, `name.rs`,
`words.rs`, `language.rs`.

The crate links the subtitles and audio files of one release to their video and
gives each link the name Jellyfin reads. It is called after `scan` and
`parse`. Association needs no network; the only read is a subtitle's first
kilobytes when its name and folders carry no language.

## Entry point

`associate(root, release, options)` returns an `Association` with `links` and
`orphans`, both in file order. `root` is the source root the relative paths in
the release are based on. `Options::default_sub_langs` is the subtitle
language order, best first; codes may be 639-1 or 639-2/B.

Every `FileRole::Subtitle` and `FileRole::Audio` file is considered. Fonts,
images and ignored files are left to other stages.

## Association rules

The rules run in order and the first one that names exactly one video wins.
Extras are never candidates: `Release::main_videos` excludes them.

| Rule | Test |
| --- | --- |
| `StemPrefix` | the sidecar stem starts with the video stem and ends there or at `.`, space, `_`, `-`, `[` or `(`; the longest stem wins |
| `SameStem` | the sidecar stem, with a trailing known suffix taken off, equals the video stem; this also accepts a concatenated code such as `MovieRUS.srt` |
| `EpisodeKey` | both parse to the same season and episode; the sidecar's missing season falls back to its `s01`-style folder and then to the release |
| `SingleVideo` | the release has exactly one main video and the sidecar is not in an extra folder |

A sidecar that no rule claims is an `Orphan` with `NoVideo`, `ExtraFolder`
(the single-video rule's exclusion) or `Unmatched`. It is never linked.

Rules 1, 2 and 4 ignore the folder when matching a video, so a sidecar in
`RUS Sound/` or `RUS Subs/` links by its name; rule 3 reads an `s01`-style
folder, but only to fill in a season the sidecar's own name leaves out. Only
rule 4 refuses extra folders.

## Track description

A title comes from:

- `StemPrefix` and `SameStem`: the words after the video stem, then the folder
  components;
- `SingleVideo`: the whole sidecar name, then the folders;
- `EpisodeKey`: only the folders, because the rest of the name is the show and
  episode title, not a track title. Its language and flags still come from the
  name's dot-separated tags (see below).

Folder components are the directories between the release root and the file,
nearest first. Group names such as `[AniDub]` and `Stan WarHammer & Nesitach`
come from their surviving words; repeated words and repeated groups are
dropped.

Words are split on everything except letters, digits, `&`, `'` and `’`.
Language words, flag words, role and technical words (`dub`, `sub`, `sound`,
`commentary`, `x265`, `srt`, ...), bare numbers and season markers (`s01`,
`E02`, `Ep05`, `Season 1`) are not part of a title.

## Language

1. An ISO 639-1, 639-2/B or 639-3 token in the sidecar name or the folders.
   The name words depend on the rule: the suffix after the video stem for the
   stem rules, the whole name for the single-video rule, and the name's
   dot-separated tags for the episode-key rule. The free text of an
   episode-key name is the show and episode title, so it is not read (`Red Rum`
   in `The Mentalist.2009.1x12 - Red Rum.srt` is not Romanian); a tag is a
   segment of its own, as `rus` in `Show 1x02.rus.srt`. Only languages in
   `whatlang`'s set count, so technical words that are also obscure 639-3 codes
   (`srt`, `ass`, `dub`, `and`, `the`) stay words. Two letter codes that are
   English words or flags (`it`, `no`, `hi`) are skipped; `ita`, `nor` and `hin`
   still work.
2. An alias from the sample: `Rus`, `jap`, `ENG`, `Русские`, `English`,
   `German`, `японский`, ...
3. `whatlang` over the subtitle's dialogue lines, first 8 KiB, when no name or
   folder token matched. The result must be reliable. `.sup` and `.sub` bitmap
   subtitles and audio files are not sniffed.

The value is always ISO 639-2/B: `ru` becomes `rus`, `deu` becomes `ger`,
`cmn` becomes `chi`. Jellyfin accepts both B and T forms and normalises them.

## Flags

| Word | Flag |
| --- | --- |
| `default` | `default` |
| `forced`, `foreign`, `signs`, `songs`, `надписи` | `forced` |
| `sdh`, `cc`, `hi` | `sdh` |

Flag words are removed from the title. They are read from the same words as
the language (the suffix, the whole name or the name's tags, and the folders).
After the links are made, exactly one subtitle per video gets `default`: the
first language in `default_sub_langs` that has a track, preferring a `default`
word from the source, then a non-forced, non-SDH, full (`full`, `полные`)
track, then file order. Without a configured language that has a track, a
source `default` word still wins; any other `default` flag is removed.

## Names and collisions

The name is `<target stem>[.<title>].<lang>[.<flags>].<ext>`, with flags in
`default`, `forced`, `sdh` order. Dots and path separators in a title become
spaces so Jellyfin still sees one title segment. This keeps every sidecar next
to its video, because Jellyfin does not recurse and matches on the stem.

Names must be unique per video. On a collision the title is extended with the
removed language words; if the name is still taken, `#2`, `#3`, ... are
appended to the title. Flag and role words are not used, because they describe
the sidecar, not the track, and Jellyfin would show them as a title. The first
sidecar keeps the plain name.

The association only knows the source video's stem. The layout links the video
under a library stem (`Show S01E01`), so it calls `SidecarLink::name_for_stem`
to rebuild the name on that stem; title, language and flags are kept, so the
collision suffix and the one `default` flag survive.

Jellyfin reads an external audio track's embedded language and title tags
before the file name. Those effective values are recorded where the file's
media tags are read; this crate only names the link and is the fallback for an
audio track without tags.

## Tests

`crates/sidecar/tests/unit/` holds the tests. `support.rs` builds temporary
releases and rebuilds the media host corpus from the scan crate's fixture. `rules.rs`
covers the association rules, `names.rs` the descriptions for a shared stem,
`tags.rs` the single-video and episode-key descriptions, and `language.rs` the
sniffing. The corpus tests cover the plan's four cases (Your Forma audio,
Mentalist subtitles by episode key, all Tremors tracks on the film, Bishounen
orphans) and assert that every link name starts with its video stem and is
unique per video.
