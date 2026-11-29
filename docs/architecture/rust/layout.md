# layout

Files: `crates/layout/src/lib.rs`, `naming.rs`, `titles.rs`, `media.rs`,
`nfo.rs`, `artwork.rs`, `text.rs`, `item.rs`, `tree.rs`, `error.rs`,
`fonts/mod.rs`, `fonts/face.rs`, `fonts/ass.rs`, `fonts/collect.rs`.

The crate turns a matched release into the entries the output tree needs
(PLAN section 5.6). It reads no file, calls no provider and writes nothing;
the caller hands it decoded provider payloads, the scanned release, the
sidecar association and the episode map, and gets back `DesiredEntry` values
(from `bakalibrary-schema`) whose paths are relative to the output root. The
sync stage diffs them against the manifest and writes them (section 5.7).
The exception is `fonts`, which reads the release's font and `.ass`/`.ssa`
files: a family name and content hash exist only in the bytes.

## Tree

| Library | Folder | Item folder |
| --- | --- | --- |
| anime series | `Anime (bakalibrary)` | `<title> (<year>) [tmdbid-N]` or `[anilistid-N]` |
| anime films | `Anime Movies` | `<title> (<year>) [anilistid-N]` |
| films | `Movies` | `<title> (<year>) [tmdbid-N]` |
| shows | `Shows` | `<title> (<year>) [tmdbid-N]` |

A show adds `Season 02/` (and `Season 00/` for specials) with `season.nfo`
and `poster.jpg`, `tvshow.nfo`, `poster.jpg`, `fanart.jpg`, `banner.jpg`, and
`extras/`. A film folder has `movie.nfo`, `poster.jpg` and `fanart.jpg`.
Every media file is a symlink whose target is the absolute source path; NFOs
and images are real files.

Episode files are `<show title> S02E01.<ext>`, film files are
`<title> (<year>).<ext>`. A film release with several main videos links them
as `<stem> - part<n>.<ext>`. Extras link under `extras/` with their own stem.
A sidecar keeps its Jellyfin description and flags but is re-rooted onto the
video's library stem (`SidecarLink::name_for_stem`), because Jellyfin only
looks beside the video.

A video the episode map did not claim and that is not an extra is skipped. A
superseded version is skipped with its sidecars.

## Fonts

`fonts::FontFolder` is the global Jellyfin fallback-font folder
(`<output>/.fonts`, section 5.12). It is not part of one release's
`DesiredTree`: the engine registers each reconciled release and passes
`FontFolder::desired` to the sync stage, whose manifest rows for it are global
(`release_id` is `None`).

- `register(release, files)` reads the release's font-role files and hashes
  each with BLAKE3; `ttf-parser` gives the family (typographic name, then
  name id 1) and style (id 17, then 2). The link is
  `<family>-<style>-<hash8>.<ext>` in `.fonts`, pointing at the source file.
  A `.ttc` collection is linked whole and named after its first face.
- Entries are keyed by the full hash. Several copies of one font share one
  entry, and the entry keeps a map of the releases that provide it; the
  smallest release key supplies the target. `unregister` drops a release's
  references and removes the entry when the last one goes.
- With `fonts.only_referenced` (the default), a font is linked only when its
  family appears in the release's `.ass`/`.ssa` files (section 5.12). The
  reader takes the `Fontname` field of each style line, following the
  section's `Format:` order, and every `\fn` tag; names are matched
  case-insensitively with a leading `@` dropped and whitespace collapsed.
- `total_bytes` and `warning(limit)` back the Dashboard and startup warning:
  the web player downloads the whole folder on every playback, so the default
  limit is 100 MiB (`WARNING_BYTES`).
- Files that cannot be read or parsed are returned as `FontIssue`s in
  `FontScan`, not as a hard error, so the rest of the release still links.

## Titles

`naming.anime_title` (`romaji` by default) chooses the anime display title,
falling back through romaji, English and native when the chosen one is empty.
`naming.anime_alt_title` (`english`) chooses `<originaltitle>`; every other
AniList title becomes a `<tag>`, because Jellyfin search only matches the
display name and `OriginalTitle`. `naming.tmdb_title` chooses between TMDB's
original title and the localised one; the other one is `<originaltitle>` and
is omitted when it repeats the display title. `<sorttitle>` is the display
title without a leading English article and is never an alternative.

The TMDB client fetches one localised payload, so the `english` choice is
that payload's title. It is the `en-US` title while `naming.metadata_language`
is `en-US` (the default); another metadata language and `tmdb_title =
"english"` would need a second title fetch, which is not done.

## Grouped anime

`Show::from_grouped_anime` builds the show a crosswalk TMDB id groups several
AniList entries under. The folder, `tvshow.nfo`, seasons and episodes come
from TMDB, so every season of the franchise writes the same folder and NFO;
the AniList poster, banner and tracker ids are merged in, and the entry's
titles become `<tag>`s. `Show::from_anilist` covers an entry without a TMDB
show: it stays its own show with `[anilistid-N]`, no episode NFO and numbers
only.

## NFO

`nfo::movie`, `nfo::show`, `nfo::season` and `nfo::episode` serialise with
`quick-xml`'s serde support. Fields are skipped when absent instead of written
empty. Writing rules:

- `<title>`, `<originaltitle>` (suppressed when equal to the title),
  `<sorttitle>`, plot, genres, tags, studios, year, `<premiered>`, status and
  rating;
- `<uniqueid>` in the order tmdb, tvdb, imdb, `AniDB`, `MAL`, `AniList`; the
  last one keeps its exact casing because Jellyfin stores the type verbatim;
- episodes use `<episodedetails>` with `<aired>` and no `<premiered>`. No
  `<thumb>`: Jellyfin's NFO parser accepts only a URL or an absolute path there,
  and a relative name is rejected. The still is found by its name beside the
  video;
- `<lockdata>` is never written: a locked item stops rereading its NFO.

A first-air or release date is written even when only the year is known (the
first of January). AniList descriptions are flattened from markdown (`text::plain`):
`<br>` becomes a newline, other tags are removed, and the few entities
AniList emits are decoded.

## Artwork

AniList gives the poster (`coverImage.extraLarge`, then `large`) and the
banner; it has no fanart. TMDB gives the poster and backdrop the payload's
`Images` helper picked (textless first), a season poster and an episode still.
A grouped anime show takes the AniList poster and banner and the TMDB
backdrop as `fanart.jpg`; a missing field falls back across the two sources
(`Artwork::fill_from`). File names are fixed: `poster.jpg`, `fanart.jpg`,
`banner.jpg`, season `poster.jpg` and `<video stem>-thumb.jpg`.

## Tests

`crates/layout/tests/unit/` covers the naming rules (`naming.rs`), title
choices (`titles.rs`), NFO fields and escaping (`nfo.rs`), artwork selection
(`artwork.rs`), markdown flattening (`text.rs`) and whole trees built from
TMDB payloads, an AniList fixture and a sidecar association (`tree.rs`).
`fonts/` builds real temporary source trees from three generated font
fixtures (two single faces and a two-face collection) and covers the ASS
family reader, the name table and hash naming, the referenced filter,
cross-release deduplication and reference counts, collections, unreadable
files and the size warning.

## Artwork copies

`src/library/artwork.rs` downloads each image through the shared HTTP client
and keeps a copy under `state_dir/artwork`, named by the BLAKE3 hash of the URL.
A copy is written to a `.part` file and renamed into place, so a reader never
sees half an image. A failed download is not copied. Copies are never evicted;
the folder grows with the library, and deleting it only costs a re-download.
