# engine

Files: `crates/engine/src/lib.rs`, `link/mod.rs`, `link/prepare.rs`,
`link/item.rs`, `link/entries.rs`, `link/meta.rs`, `link/error.rs`.

The crate owns the business rules that are not a pure stage. The
dirty-release queue, the settle timers and the event channel land with the
watch stage; the linking stage is here now.

## Linking

`link::link_library(store, options)` returns the desired entries for every
release that can be linked, the global font folder, the skipped releases and
the duplicate count.

1. It reads the source roots and the releases in `release.state = matched`.
   Releases in `empty` are added afterwards with an empty entry list, which is
   how sync removes the output of a release that lost its last video.
2. For each matched release it scans the release folder with `scan`, parses
   the main videos with `parse`, associates sidecars with `sidecar`, and
   registers the release's fonts in the layout `FontFolder`. Fonts are
   contributed even by a release whose metadata is missing, because the font
   bytes do not depend on a provider.
3. `link/item.rs` builds the library item:
   - a `tmdb` film from the cached `MoviePayload`;
   - a `tmdb` show from the cached `ShowPayload` and every cached season, with
     `map_show`; the matcher's resolved season is the fallback when the name
     does not state one;
   - an AniList film from the cached `Media`, with the crosswalk's TMDB film
     for its backdrop when there is one;
   - an AniList series through `SeasonResolver` over a cache-only
     `MediaSource`. A crosswalk group with a TMDB show needs the cached TMDB
     show and seasons; without them the release is skipped rather than
     written under the wrong folder. Entries without a crosswalk group stay
     their own show (`[anilistid-N]`).
4. Duplicate ranking runs over every claim (`DuplicateReport::select` with
   `naming.release_rank`). Only the winning release of a film or episode
   slot contributes that entry; a release that loses all its slots stays in
   the result with no entries.
5. The layout stage turns the winning assignment into directories, symlinks,
   NFOs and image URLs. Sidecar folders are read there; nothing else on this
   path touches the disk except the font scanner.

A matched release whose metadata is not cached, whose folder disappeared, or
whose entry shape the layout cannot handle becomes a `SkippedRelease` with the
reason. Its manifest rows are not planned, so the previous output stays until
the daemon refreshes the metadata and replans.

The stage is offline by design: it never calls a provider. The matcher owns
`meta_record` updates, and a plan run costs no provider request.

## Boundaries

- `episode_offset` and override file keys are not applied here yet; the
  matcher writes them and the override path will feed them into the episode
  map.
- An AniList episode that resolves into a related entry's show is claimed, but
  the layout item covers only one show per release. The daemon's linking stage
  will build the related items; until then such an episode is not written.
- The duplicate `current` flag is false: the manifest does not yet map a slot
  to the release path that links it.

## Tests

`crates/engine/tests/unit/link.rs` seeds a real SQLite store and a temporary
source tree. It covers a TMDB film, a TMDB show, the season fallback, an
AniList series, duplicate ranking by source, missing metadata, a vanished
folder, an empty release, and a full link → sync plan → apply run that checks
the symlink and NFO on disk.
