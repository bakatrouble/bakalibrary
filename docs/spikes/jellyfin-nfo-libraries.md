# Spike: NFO-only libraries

Date: 2026-11-28

## Question

With every remote metadata and image fetcher switched off and only the NFO
reader enabled, does Jellyfin 12.4.0 take every field and every local image
from our files, reread a changed NFO, and write nothing into the media tree?

Also: does `<uniqueid type="anilist">` produce an AniList provider ID, is a
folder tag `[anilistid-N]` read, and is `<lockdata>true</lockdata>` needed?

## Method

A throwaway Jellyfin 12.4.0 container with scratch libraries built over
symlinked sample media, our NFO and artwork files as real files. Libraries
were created through the API with `MetadataSavers=[]`,
`LocalMetadataReaderOrder=["Nfo"]`, `EnableInternetProviders=false`,
`SaveLocalMetadata=false` and empty per-type fetcher lists. The item API was
read before and after a scan, after item refreshes and after a full library
refresh. Artwork was compared by SHA-256, and a `find` snapshot (inode, size,
mtime, target) proved that nothing in the media tree changed.

## Result

- All NFO fields landed: title, original title, sort name, plot, genres,
  tags (including non-Latin), studio, year, premiered, status, rating,
  tagline and critic rating. Season and episode NFOs delivered their own
  fields.
- Local artwork was used with every image fetcher off: `poster.jpg` ->
  Primary, `fanart.jpg` -> Backdrop, `banner.jpg` -> Banner,
  `Season 02/poster.jpg` -> season Primary, `<video stem>-thumb.jpg` ->
  episode Primary. Served bytes were SHA-256 identical to the files, also
  after replacing the files. A folder without an NFO still got its local
  poster and fanart, so artwork does not depend on the NFO reader or on any
  fetcher list.
- Both an item refresh and a plain `POST /Library/Refresh` reread changed
  NFOs, including a newly added `<uniqueid>`.
- `<lockdata>true</lockdata>` is harmful: a locked item reads its NFO on the
  first scan and then freezes. A changed plot survived an item refresh, a
  replace-all refresh and a full scan. Nothing needs protecting when no
  remote fetcher is enabled, so the lock only blocks our own rewrites.
- Jellyfin stores the `uniqueid` type string verbatim:
  `type="anilist"` becomes `ProviderIds["anilist"]`, `type="AniList"` becomes
  `ProviderIds["AniList"]`. Core only canonicalises tmdb, imdb and tvdb, and
  has no AniList provider, so the exact casing matters.
- The folder tag `[anilistid-N]` is read for series folders (with or without
  an NFO uniqueid) but not for movie folders. Movies accept only tmdb, imdb
  and tvdb folder tags.
- When `<premiered>`/`<aired>` is missing, Jellyfin falls back to the video
  file's mtime for `PremiereDate`, so both must always be written.
- In 12.4.0 fetcher selection is per item type in
  `LibraryOptions.TypeOptions` (Movie, Series, Season, Episode); there is no
  top-level fetcher list. `GET /Libraries/AvailableOptions` must be read
  first, because the defaults are not implied.
- Jellyfin wrote nothing into the media tree: the before/after `find`
  snapshots were byte-identical, and the container log held no URL at all.

## Decision

The NFO-only library stands. The plan changes:

- never write `<lockdata>`; keep the NFO saver and every remote fetcher off,
  with empty per-type lists in `LibraryOptions.TypeOptions`;
- write the AniList ID as `<uniqueid type="AniList">`, exact casing;
- always write `<premiered>` (shows, movies) and `<aired>` (episodes);
- do not rely on `[anilistid-N]` for anime movies: the movie NFO carries the
  uniqueid;
- local artwork is safe with `ImageFetchers=[]`, which the library setup
  documents.
