# bakalibrary plan

bakalibrary watches the torrent download directories and builds a Jellyfin
library tree beside them. The tree holds symlinks to the real media files and
their sidecars (external subtitles, external audio tracks), plus NFO files and
artwork from AniList and TMDB. It covers three media types: anime, movies and
shows. Nothing in the source directories is moved, renamed or written.

Status: planning. No code yet.

## 1. Facts this plan is based on

These were checked on the live system on 2026-11-28.

### Host and Jellyfin

- The sources are on `user@media-host` under `/data/media`, on btrfs
  (`/dev/sdb1` mounted at `/mnt/media`). The kernel is 7.3.4, and
  `fs.inotify.max_user_watches` is 524288.
- The top-level folders are `Anime/`, `Movies/` and `Series/`. Other folders
  hold junk such as ISOs, ROMs, Games and `.exe` files. These are not watched.
- The `jellyfin` container bind-mounts `/mnt` at `/mnt`. An absolute symlink to
  `/data/media/...` therefore resolves inside Jellyfin unchanged.
- Current Jellyfin libraries:
  - `Movies` points straight at `/data/media/Movies`.
  - `Anime` points at a Shokofin VFS under `/vfs/...`. The `shoko_server`
    container serves it.
  - The installed plugins include AniList, AniDB, Kitsu, TheTVDB, Shoko and
    Open Subtitles.
- There is no Series library yet.

### Sample media: about 2480 entries

File types: `mkv` 660, `ass` 492, `srt` 322, `png` 309, `mka` 250, `nfo` 187,
`ttf` 50, `mp4` 28, `ts` 16, `ac3` 9, `dts` 7, `txt` 3.

| Pattern | Example | What it means for the design |
| --- | --- | --- |
| Sidecar has the video stem plus a suffix, in the same folder | `Chou Kaguya-hime (2026) [...].full.nf.jpn.srt`, `[Beatrice-Raws] Blame! [...].[RUS Subs].[Izakaya].(RUS) Izakaya.ass` | Match by stem prefix. Take the language, flags and title from the suffix. |
| Sidecar has the same stem, in a language or group subfolder | `Your Forma/RUS Sound/Your Forma - 01 [...].Amediateka.mka`, `Gochuumon/RUS subs/[Wakaba-chan]/... - 01 [...].ass`, `Wolf's Rain/Rus sound/[Animegroup]/Wolf's Rain - 04.mka` | Search the whole release. The folder path carries the language and the dub or sub group. |
| Sidecar has a different naming scheme from the video | Video `The_Mentalist_S01E01_x265_720p_BluRay_30NAMA.mkv`, sub `The Mentalist.2009.1x01 - Pilot.(44.27).srt` | Fall back to the parsed episode number (season, episode) inside the release. |
| A movie folder with many external audio tracks | `Tremors (1990) BDRip 1080p AVO Гаврилов.dts`, `... MVO Киномания.dts` | A release with one video owns all of its sidecars. Cyrillic text becomes the track title. |
| Subs-only leftovers, where the video was deleted | `Bishounen Tanteidan/*.srt`, `Welcome to the NHK/*.jap.srt`, `[VCB-Studio] Paprika/*.srt` | Never link a sidecar that has no video. |
| Files that are not episodes | `NC/` (creditless OP/ED), `Bonus/`, `BD menu/`, `Scan/`, `Special/`, `.unwanted/`, `fonts/`, `*.parts`, `Комментарий.txt` | Each needs its own role: extra, special, ignored, or font. |
| The source folder gives the wrong media type | `Movies/Helluva.Boss.S01.WEBRip.1080p.NewStation/` (a series) | The source root is only a hint. The parsed name decides. |
| Folder and file titles in different languages | `Series/Мир Дикого Запада. 3 сезон. 2020. BDRip. 1080p/Westworld.s03e01. Смилуйся, Господи.mkv` | Search with both titles, and use `ru-RU` for Cyrillic text. |
| The same season in two releases | `Better.Call.Saul.S06.1080p.BDRip...` and `Better.Call.Saul.S06.WEBDL.1080p...` | The best release is linked and the others are listed (section 9). |
| Season given in words, numerals or roman numerals | `Love Live! 2nd Season`, `Re Zero ... III`, `Gochuumon wa Usagi Desuka 2 [TV-2]`, `Kaguya-sama S2` | For anime, the season comes from the AniList sequel chain. |
| Specials and half-numbered episodes | `Shingeki no Kyojin - Final SP1`, `Slime ... Diablo Nikki - 00 (48.5)`, `Revue Starlight/Special/... - 13` | These go to Season 00 or to a separate AniList entry. |
| Empty release | `Series/Westworld (Season 1) 1080p WEBRip/` | Skip it quietly. |

### Filename parser spike

Two parsers were tried on every video file in the sample: `anitomy-ng 1.0.10`
(a Rust port of anitomy) and `hunch 2.1.0` (a Rust port of guessit). Both ran
per folder with sibling context (`parse_together` and `hunch_with_context`).

- **anitomy-ng got every sample right.** That covers years in brackets
  (`Chou Kaguya-hime (2026)`, `NieR ... (2024)`), `2nd Season` read as S2,
  `3rd Season` read as S3 with episode `48.5`, `Luminous Witches 01` read as
  E1, `SP1` read as type SP, `Snatch.2000` read as year 2000, and every western
  `S01E01`, `s01e01`, `S01.E01` and `[S01_E01]` form.
- **hunch merged the year into the title** for `Snatch 2000`,
  `Taxi Driver 2021` and `The Walking Dead 2019`. It missed the episode in
  `Luminous Witches 01` and mangled `NieR - Automata Ver 1 1a`. It is better at
  telling movie, episode and extra apart.
- Decision: **anitomy-ng is the main parser** for all three media types. hunch
  only gives the movie, episode or extra hint when anitomy has no episode
  number. Both crates are pure Rust and contain no `unsafe` code.

## 2. Goals and non-goals

Goals:

- Keep a Jellyfin tree up to date for anime, movies and shows. It holds
  symlinks to the media and to every usable sidecar, and the metadata (NFO and
  artwork) comes from AniList and TMDB.
- React to inotify events. Media and sidecars can appear or disappear at any
  time, including while a torrent is still downloading.
- Fuzzy-match each release to a provider entry automatically. A low-confidence
  match goes to a review queue and is never guessed into the library.
- Be idempotent. The output is a pure function of the source files, the
  matches, the metadata and the config. Rebuilding from scratch gives the same
  tree.
- Use existing libraries for parsing, inotify, HTTP caching, rate limiting,
  XML, the database and string similarity.
- List the source folders that hold no video (subs or dubs left behind after
  the video was deleted, empty releases), and let the user delete them from
  the web UI (section 5.11).
- Provide a web UI (Vue with Nuxt UI) as the main way to run the library. From
  it you can review and fix matches, see how every file and sidecar is linked,
  preview the output before it is written, and follow activity live
  (section 5.9).

Non-goals for the first version:

- Moving, renaming, transcoding or remuxing source files, or writing to the
  source tree. The one exception is the opt-in cleanup of video-less folders
  (section 5.11), and even that only moves folders into a trash folder when
  the user asks.
- Downloading subtitles, or talking to the torrent client.
- Music, books and games.

## 3. Architecture

```
          inotify (notify + debouncer)         startup / overflow full scan
                       \                          /
                        v                        v
                 +------------- dirty-release queue -------------+
                 |                                               |
   scan  ->  parse  ->  classify  ->  match  ->  episode map  ->  sidecars
   (fs)   (anitomy-ng) (kind, role) (AniList/TMDB) (seasons,      (assoc +
                                     + overrides   specials)       naming)
                                                                     |
                         desired tree (pure)  <----------------------+
                         symlinks + NFO + art
                                  |
                       reconcile vs manifest (store)
                                  |
                       output root (Jellyfin libraries)

   engine (queue + pipeline) <---- api (axum, OpenAPI) <---- web UI (Vue + Nuxt UI)
        |                              ^
        +---- events (SSE) ------------+
```

The unit of work is a **release**: a top-level folder under a source root, or
a loose video at the root together with the loose sidecars that share its stem
(`Anime/The.Boy.and.the.Heron.2023...mkv` and its `.srt`). A filesystem event marks its release dirty. Once
the release has had no events for a settle window, the whole pipeline runs
again for that release. Everything except reconcile is pure, so every stage
can be tested from fixtures.

## 4. Workspace layout

The layout follows the bakasync conventions: `crates/<name>`, package
`bakalibrary-<name>`, `mod.rs` folders, no `#[cfg(test)]` under `src/`, unit
tests in `crates/<name>/tests/unit/`, and a 400-line soft cap per file.

| Crate | Responsibility | Main libraries |
| --- | --- | --- |
| `schema` | Shared domain types: `MediaKind`, `FileRole`, `ParsedName`, `ProviderRef`, `EpisodeKey`, `MatchDecision`, `DesiredEntry`. Short-path re-exports are allowed here only. | `serde`, `time` |
| `scan` | Walk a release. Classify files into video, subtitle, audio, font, extra, image or ignored. Apply ignore globs. Group files into releases. Snapshot size, mtime and inode. | `walkdir`, `globset` |
| `parse` | Wrap the filename parsers. Normalise titles (NFKC, case folding, transliteration, stripping group tags and brackets). Extract season words and roman numerals. | `anitomy-ng`, `hunch`, `unicode-normalization`, `deunicode` |
| `sidecar` | Link each sidecar to its video. Work out the language, flags and title. Produce a unique Jellyfin sidecar name. | `isolang`, `whatlang` (content sniffing), `regex` |
| `providers` | AniList GraphQL client, TMDB client, the Fribb `anime-lists` ID crosswalk, and the shared HTTP stack, including the proxy settings from the config (section 5.10). | `cynic`, `tmdb-api` or `tmdb-rs` (picked in a spike), `reqwest`, `reqwest-middleware`, `http-cache-reqwest`, `governor` |
| `matcher` | Build search queries, score candidates, pick a winner with thresholds and a margin, resolve the season through relations and the crosswalk, map episodes, apply overrides. | `strsim` or `rapidfuzz` |
| `layout` | Turn the matched releases into the desired output tree: folder and file names, NFO documents, artwork downloads, the fallback-font folder. | `quick-xml` (serde), `sanitize-filename`, `ttf-parser`, `blake3` |
| `store` | All SQL. SQLite through SeaORM: releases, files, matches, metadata records, the manifest. Exposes test helpers behind a `test-helpers` feature. | `sea-orm` (sqlx-sqlite), `sea-orm-migration` |
| `watch` | inotify watches on the source roots. Debounce and pair renames. Map paths to releases and feed the dirty queue. Detect queue overflow and schedule a rescan. | `notify` (inotify backend), `notify-debouncer-full` |
| `sync` | Reconcile the desired tree with the manifest and the disk. Create, replace and remove symlinks atomically, write NFO and artwork atomically, prune empty folders. Supports a dry run. | `tempfile`, `std::os::unix::fs::symlink` |
| `engine` | Owns the dirty-release queue and runs the pipeline stages in order. Publishes domain events (release changed, match decided, sync done, watcher state) on a broadcast channel. All business rules that are not a pure stage live here. | `tokio` |
| `api` | HTTP transport and schema only: REST routes over the engine and store, plus an SSE event stream. It holds no engine logic. The OpenAPI document is generated from doc annotations at build time. | `axum`, `oas-forge` (as in bakasync) |
| `telemetry` | `tracing` setup, plus redaction helpers for API keys. | `tracing`, `tracing-subscriber` |
| root `src/` | Binary: CLI, config loading, tokio runtime, wiring the pipeline together. Serves the web bundle embedded in the binary. | `clap`, `figment` (TOML + env), `tokio`, `rust-embed`, `axum-vite-spa-bundle` |
| `web/` | Vue 3 single-page app (section 5.9). | `vue`, `@nuxt/ui` v4 (Vite plugin), `vue-router`, `@tanstack/vue-query`, `@hey-api/openapi-ts` |

Deviation from bakasync: there is no Valkey. One process owns the state, and
SQLite in WAL mode is enough. The rule "every SQL call lives in `store`" still
holds.

Tooling to copy from bakasync:

- the workspace `[lints]` table and `clippy.toml`;
- `scripts/check-layout.py` and its baseline;
- `.pre-commit-config.yaml`, which runs fmt, clippy `-D warnings` and the
  layout check;
- `mise.toml` tasks: `test`, `layout`, and `gate` (`gate` runs only when the
  user asks for it).

## 5. Pipeline in detail

### 5.1 Scan and classify

- Source roots come from the config, each with a kind hint:

  ```toml
  [[source]]
  path = "/data/media/Anime"
  kind = "anime"

  [[source]]
  path = "/data/media/Movies"
  kind = "auto"
  default = "movie"

  [[source]]
  path = "/data/media/Series"
  kind = "auto"
  default = "show"
  ```

- File roles are decided by extension and by the folder path:
  - video: `mkv mp4 m4v avi ts m2ts webm`
  - subtitle: `ass ssa srt vtt sup`, and `sub` with `idx`
  - audio: `mka ac3 eac3 dts thd flac aac mp3 opus`
  - font: `ttf otf ttc`
  - image and text: ignored
- Default ignore globs, all configurable: `**/.unwanted/**`, `**/.*`,
  `**/*.parts`, `**/*.!qB`, `**/BD menu/**`, `**/Scan/**`, `**/*sample*`.
- Folder roles:
  - `NC`, `Creditless`, `NCOP`, `NCED`, `Bonus`, `Extras` and `Menu` mark
    extras;
  - `Special`, `Specials`, `SP` and `OVA` mark specials;
  - a folder whose name holds a language word or a group tag (`RUS Sound`,
    `ENG Subs`, `Rus subs/[Wakaba-chan]`, `Subtitles`, `Audio`) holds sidecars.
- Video files are trusted only when they are complete. A file still being
  written (no close-after-write event since its last change, or a size that is
  still changing between two stats) waits until the settle window ends.

### 5.2 Parse

- Run `anitomy_ng::parse_together` over all video stems in each folder.
  Siblings sharpen the title. Run it on the release folder name as well.
- The title candidates for a release are: the title invariant across its files,
  the folder title, the folder title without its season suffix, and the
  `A - B` splits (`Kaguya-sama wa Kokurasetai - Ultra Romantic` gives both the
  full title and the base title).
- Season hints: `S2`, `2nd Season`, roman numerals (`II`, `III`), `TV-2`,
  `Season 1`, `3 сезон`. A small regex table handles these on top of the
  anitomy output.
- Kind:
  - `anime` roots always use AniList.
  - `auto` roots choose a series when episode numbers exist and a movie
    otherwise. hunch breaks ties between movie, episode and extra.

### 5.3 Match

Each release gets candidates from its providers. Searches are cached per
normalised query.

- **Anime (AniList).** Search with `Page(media(search, type: ANIME))`. Pull
  the romaji, english, native and synonym titles, plus format, episodes,
  seasonYear, startDate, status and the relations (`SEQUEL`, `PREQUEL`,
  `SIDE_STORY`, `SPECIAL`, `PARENT`).
- **Movies and shows (TMDB).** Search with `search/movie` or `search/tv`, with
  the year when it is known. Use `language=ru-RU` when the title is Cyrillic
  (detected with `whatlang`) and `en-US` otherwise.
- **Score** = the best similarity over every pair of (release title, provider
  title), each normalised. Use token-set Jaro-Winkler and normalised
  Levenshtein, and keep the higher of the two. Then adjust:
  - plus for an exact year match, minus for a year that disagrees;
  - plus when the format fits (movie against MOVIE; episodes against
    TV/ONA/OVA);
  - minus when the release's highest episode is above the entry's episode
    count (unless the entry is still airing);
  - plus when the season hint matches the entry's position in the sequel
    chain.
- **Accept** when the score is at or above `auto_threshold` (for example 0.85)
  and leads the runner-up by `margin` (for example 0.08). Anything else goes to
  the review queue, keeps its candidates, and is not linked.
- **Anime season resolution.** When a release says "S2" or "III" and the best
  title match is the franchise root, walk the `SEQUEL` chain over TV and ONA
  entries to the Nth season.
- **Crosswalk.** The Fribb `anime-lists` dataset (`anime-list-full.json`,
  rebuilt daily) maps AniList IDs to TMDB tv or movie, TVDB, AniDB, MAL and
  IMDb IDs, and gives the TMDB season number. It is downloaded with ETag
  revalidation and indexed in memory.
- **Overrides** are stored in the database, so the web UI can edit them. Each
  one is keyed by a release path or a glob, and can set:
  - the provider and ID (`anilist:12345`, `tmdb-tv:1396`, `tmdb-movie:603`);
  - the kind;
  - a season number and an episode offset;
  - per-file episode keys, and moving a sidecar to another video;
  - `ignore = true`.

  An override always beats automatic matching. The web UI is the main editor.
  The CLI keeps `review` and `pin <release> <ref>` for scripting, and
  `overrides export` / `overrides import` copy them to and from a TOML file for
  backup and review.

### 5.4 Episode mapping

- Shows: the parsed (season, episode) is used as it is. When a file has only a
  season, the release folder's season fills it in (`Hannibal.S03`).
- Anime: the parsed episode is relative to the matched AniList entry.
  - Episodes above the entry's count try the entry's `SPECIAL`, `OVA` and
    `SIDE_STORY` relations. `Wolf's Rain - 27..30` should map to the Wolf's
    Rain OVA entry.
  - If that fails, the episode goes to Season 00 in order.
  - Episode `0`, half-numbered episodes (`48.5`), `SP` files and files in a
    `Special` folder go to Season 00.
  - Releases that use absolute numbering across seasons (episode 25 or more on
    a season 2 entry) are shifted by the episode counts of the sequel chain.
- Version tags (`01v2`) are dropped. When v1 and v2 of the same episode both
  exist, the higher version wins.

### 5.5 Sidecar association

These rules run in order inside one release. The first rule that gives exactly
one video wins.

1. **Stem prefix.** The sidecar file name starts with a video's stem. The
   longest stem wins. The rest of the name is the suffix.
2. **Same stem in a subfolder.** The sidecar's stem, with its suffix taken
   off, equals a video's stem. The sidecar may sit anywhere in the release.
3. **Episode key.** The sidecar parses to the same (season, episode) as
   exactly one video in the release.
4. **Single video.** The release has exactly one main video (extras are not
   counted). Every sidecar not yet matched belongs to it, except those in
   extra folders.
5. Anything still unmatched is recorded as an orphan, listed in the web UI and
   in `status`, and not linked. In the UI an orphan can be assigned to a video
   by hand; that is stored as an override.

The Jellyfin name for a sidecar is
`<target stem>[.<title>].<lang>[.<flags>].<ext>`. Jellyfin reads `default`,
`forced`/`foreign` and `sdh`/`cc`/`hi` as flags. Any other text becomes the
track title.

- **Language**, in order:
  1. an ISO 639-1, 639-2 or 639-3 token in the suffix or the folder path
     (`rus`, `eng`, `jpn`, `ukr`, `ru`);
  2. a table of aliases (`RUS`, `Rus`, `jap`, `JPN`, `Русские`, `ENG`);
  3. the language detected from the subtitle text (the first few kilobytes of
     dialogue lines, using `whatlang`).

  When none of these gives an answer, the language is left out.
- **Flags.** `signs`, `надписи`, `forced` and `songs` set `forced`.
  `sdh` and `cc` set `sdh`. A configurable language order picks one `default`
  subtitle, for example `rus` full subs.
- **Title.** Collect the dub or sub group and any remaining words. Group names
  come from folder components such as `[AniDub]` and `Stan WarHammer & Nesitach`
  and from suffix words such as `Amediateka`, `AVO Гаврилов` and `offset`.
  Language and role words are dropped.
- **Collisions.** When two sidecars of the same video end up with the same
  name, the title is extended. If that is not enough, `#2`, `#3` and so on are
  appended.
- **Fonts.** Jellyfin does not read font folders next to external `.ass`
  files. Fonts go into Jellyfin's fallback-font folder instead
  (section 5.12).

### 5.6 Output layout

The output root is configurable. On media host it is `/data/media/.library`.
It is on the same filesystem and is visible to Jellyfin at the same path.

```
/data/media/.library/
├── .fonts/                                  # Jellyfin fallback-font folder (5.12)
├── Anime/                                   # Jellyfin "Shows" library
│   └── Kaguya-sama - Love Is War (2019) [tmdbid-<id>]/
│       ├── tvshow.nfo  poster.jpg  fanart.jpg  banner.jpg
│       ├── Season 02/
│       │   ├── season.nfo  poster.jpg
│       │   ├── Kaguya-sama - Love Is War S02E01.mkv  -> /data/media/Anime/[VCB-Studio] .../... S2 - 01 [...].mkv
│       │   ├── Kaguya-sama - Love Is War S02E01.nfo
│       │   ├── Kaguya-sama - Love Is War S02E01.rus.ass  -> .../RUS Subs/...ass
│       │   └── Kaguya-sama - Love Is War S02E01.AniLibria.rus.mka -> .../RUS Sound/...mka
│       ├── Season 00/ ...
│       └── extras/  (NC OP/ED, bonus videos)
├── Anime Movies/                            # Jellyfin "Movies" library
│   └── Blame! (2017) [anilistid-<id>]/
├── Movies/
│   └── Tremors (1990) [tmdbid-<id>]/
│       ├── movie.nfo  poster.jpg  fanart.jpg
│       ├── Tremors (1990).mkv -> ...
│       └── Tremors (1990).AVO Гаврилов.rus.dts -> ...
└── Shows/
    └── Westworld (2016) [tmdbid-<id>]/Season 03/Westworld S03E01.mkv -> ...
```

- Symlinks are absolute. An optional `path_map` rewrites the target prefix for
  setups where Jellyfin sees the sources at a different path.
- Media and sidecars are symlinks. NFO files and artwork are real files that
  bakalibrary owns.
- Anime grouping (decided in section 9): when the crosswalk gives a
  TMDB tv ID, AniList entries that share it become seasons of one show, using
  the crosswalk's TMDB season numbers. Without a crosswalk entry, each AniList
  entry is its own show, named by its preferred title with `[anilistid-N]`.
- NFO contents:
  - title, original title, sort title, plot, genres and tags, studios, year and
    premiered, status, rating;
  - `<uniqueid>` for `anilist`, `tmdb`, `tvdb`, `imdb`, `anidb` and `mal`;
  - for episodes: title, plot, aired and thumbnail.

  AniList has no per-episode data, so anime episode titles and plots come from
  TMDB through the crosswalk. When there is no crosswalk entry, episodes get
  numbers only.
- Artwork:
  - AniList: `coverImage.extraLarge` becomes the poster and `bannerImage` the
    banner.
  - TMDB: posters, backdrops, season posters and episode stills.
- Metadata refresh: every 1 day for airing entries and every 14 days for
  finished ones, plus `bakalibrary refresh <release>`.

### 5.7 Reconcile

- The manifest table records every output path bakalibrary created: the path,
  its kind (dir, symlink, nfo or image), its target or content hash, and the
  owning release. bakalibrary never deletes or overwrites a path that is not in
  the manifest. If a foreign file is in the way, the conflict is logged and
  that entry is skipped.
- For each dirty release, the diff between desired and manifest becomes a list
  of operations: create, retarget or remove.
  - A symlink is written as a temporary name in the same folder, then renamed
    into place (`symlinkat` followed by `renameat`).
  - NFO and artwork go through `tempfile::NamedTempFile::persist`.
  - Empty owned folders are pruned afterwards.
- `--dry-run` prints the operation list and writes nothing.
- A release that loses its last video loses every output entry it owned.
  Metadata already in the store is kept, so a re-download links again without
  calling the provider.
- After a batch, the matching Jellyfin library can be refreshed (optional,
  through the API with a key). Jellyfin's real-time monitor on the output root
  usually picks up the changes without this.

### 5.8 Watching

- `notify::RecommendedWatcher` (the inotify backend), recursive, on each
  source root, wrapped by `notify-debouncer-full`. The debouncer merges event
  bursts, pairs `MOVED_FROM` and `MOVED_TO` into renames, and keeps a file-ID
  cache.
- Each event path is mapped to its release (the first component under the
  root), and that release is marked dirty with a timestamp. A worker runs a
  release once it has been quiet for `settle` (default 60 s). A file that
  shows close-after-write runs at the next tick instead.
- Any of the following triggers a full rescan: startup, a debouncer error, an
  inotify queue overflow (notify's `Rescan` flag), and an optional periodic
  safety-net timer (default 6 h). A full rescan only compares the snapshots
  (size, mtime, inode) with the store and marks the changed releases dirty.
- Renaming a release folder carries its match over. The files are matched to
  their stored rows by inode and size, so a manual pin follows the release.
- The watch limit is about one watch per folder. That is far below 524288.

### 5.9 Web UI

The web app follows the bakasync stack, so the tooling and the conventions
carry over:

- **Build.** Vue 3 and Vite, with Nuxt UI v4 through its Vite plugin
  (`@nuxt/ui/vite`). Nuxt UI runs without the Nuxt framework, as in bakasync.
  Tailwind v4, `vue-router`, and `@tanstack/vue-query` for server state.
  Biome, ESLint (Vue and Tailwind rules only), `vue-tsc` in strict mode,
  vitest, and `bun`.
- **API client.** The API client is generated with `bun run gen:api`
  (`@hey-api/openapi-ts`) from `src/docs/openapi.yaml`. `oas-forge`
  regenerates that file in `build.rs`. A schema change commits the regenerated
  YAML and the client together.
- **Live updates.** One Server-Sent Events stream (`GET /api/events`) carries
  the engine's events. The UI uses them to invalidate its vue-query caches.
  SSE is enough because the browser only listens; actions go through REST.
- **Serving.** Release builds embed `web/dist` with `rust-embed` and serve it
  through `axum-vite-spa-bundle`. Debug builds proxy to the Vite dev server
  with HMR. The result is one binary and one container.

Pages:

| Page | Contents |
| --- | --- |
| Dashboard | Counts by state (matched, review, orphans, ignored, conflicts), watcher health and the last rescan, provider rate-limit budget, the queue depth, and the latest activity. |
| Review queue | One card per release that needs a decision. Each card shows the parsed titles, season hint and episode range, and the candidates with poster, titles, year, format, episode count and score breakdown. Actions: accept a candidate, search the provider by hand, set the kind, season or episode offset, or ignore the release. |
| Releases | Search and filter by source root, state and kind. A release page shows its file tree with roles, parsed keys, the episode map, and each sidecar with its rule, language, flags and Jellyfin name. Files can be re-keyed and sidecars moved to another video by drag and drop, both saved as overrides. |
| Output preview | The planned operations (create, retarget, remove) for one release or for everything, before they are applied. There is an apply button, and a dry-run toggle for the whole daemon. |
| Library | The output tree as Jellyfin will see it: shows with seasons and movies, with artwork, NFO fields and links back to their releases. A refresh-metadata action. |
| Problems | Orphan sidecars, conflicts with foreign files, provider errors, and duplicate releases of the same episode or movie, each with a direct fix. |
| Video-less folders | The cleanup list (section 5.11). Each row shows the folder, its size, the file count by role, when it last changed and why it qualifies. Rows can be expanded to show the file tree. Select several rows, then move them to trash after a confirmation dialog that lists every path and the total size. A Trash tab lists trashed folders with restore and delete-now actions and the purge date. |
| Activity | The live event log, filterable by release and by kind. |
| Settings | Read-only view of the config (secrets hidden), overrides export and import. |

API, all under `/api/`:

- `GET /releases`, `GET /releases/{id}`
- `POST /releases/{id}/match` (accept a candidate or pin a ref)
- `PUT /releases/{id}/overrides`
- `POST /releases/{id}/rescan`
- `GET /review`
- `GET /search/{provider}?q=` (passes through the provider client, with its
  cache and rate limit)
- `GET /plan`, `POST /apply`
- `GET /library`
- `GET /problems`
- `GET /cleanup` (the video-less folder list, each with a fingerprint)
- `POST /cleanup/trash` (a list of paths with their fingerprints)
- `GET /trash`
- `POST /trash/{id}/restore`
- `DELETE /trash/{id}`
- `GET /stats`
- `GET /events` (SSE)
- `GET /config`

Every route in `api` calls the engine or the store. None of them holds
business rules.

Poster images are proxied and cached by the server (`GET /api/images/...`).
The browser never calls AniList or TMDB directly, so it does not spend the
rate-limit budget and does not need the API key.

### 5.10 Outbound HTTP and proxies

Every outbound HTTP request must honour the proxy settings in the config. That
covers AniList, TMDB, the anime-lists download, artwork downloads, the image
proxy and the optional Jellyfin calls.

- **One factory.** `providers::http` builds every `reqwest::Client` from the
  `[http]` config. No crate creates its own client, and no third-party crate
  is used if it cannot take our client. This rules out any TMDB or GraphQL
  crate that only builds its client internally.
  - `cynic` only builds the query and decodes the result. The request is sent
    with our client.
  - `tmdb-rs` takes a client through `with_http_client`. `tmdb-api` takes one
    as its executor, including a `reqwest-middleware` client.
- **Settings.**
  - `proxy` is a single URL used for all schemes, through `reqwest::Proxy::all`.
    Supported schemes are `http://`, `https://`, `socks5://` and `socks5h://`;
    `socks5h` resolves names on the proxy side. reqwest needs its `socks`
    feature for the SOCKS schemes.
  - `no_proxy` is a list of hosts and domains that skip the proxy, for example
    the local Jellyfin.
  - Each provider can override `proxy` (`[http.anilist] proxy = ...`) or turn
    it off with `proxy = "none"`.
- **Precedence.** A per-provider value beats the global one. A configured
  value beats the `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` environment
  variables. `"none"` forces a direct connection (`ClientBuilder::no_proxy`).
  With no value anywhere, reqwest's default of reading the environment applies.
- **Credentials.** A proxy URL may contain a user and password. The whole URL
  can come from the environment instead (`BAKALIBRARY_HTTP_PROXY`, and
  `BAKALIBRARY_HTTP_<PROVIDER>_PROXY` per provider), and it is always redacted
  in logs and in the Settings page.
- **Other client settings** from the same table: connect and request timeouts,
  the user agent (a generic product name only), and the retry count.
- **Version alignment.** The `tmdb-api` choice brings reqwest 0.12 and
  `reqwest-middleware` 0.4. The current releases are reqwest 0.13 and
  middleware 0.5, which `tmdb-rs` follows. Picking the TMDB crate therefore
  also picks the reqwest major version, and the workspace keeps exactly one.
  Rate limiting with `governor` and the metadata cache in `meta_record` do not
  depend on middleware, so they work with either choice.

### 5.11 Cleanup of video-less folders

The sample shows the need. Six release folders on media host have no video:

- `Bishounen Tanteidan`, `Welcome to the NHK` and `[VCB-Studio] Paprika` hold
  only subtitles;
- `How.to.Sell.Drugs.Online.Fast.S01` and `S03` hold only `.srt` and `.nfo`
  files;
- `Westworld (Season 1) 1080p WEBRip` is empty.

**What is listed.** Two kinds of rows:

- A loose sidecar at a source root with no loose video of the same stem
  (reason `loose sidecar`). Unknown loose files such as `Movies/cert.pem` are
  shown but can never be selected.
- A release folder (a top-level folder under a source root) for which all of
  the following hold:
  - it has no file with the video role after the ignore rules. Extras count
    as videos, so a folder with only `NC/` videos is not listed;
  - it has no partial-download markers (`*.parts`, `*.!qB`, or files that are
    still growing);
  - it has had no filesystem event for `cleanup.min_age` (default 24 h), so a
    torrent that has written only its subtitles so far is not offered;
  - no override marks it `keep`.

Each row carries a reason:

- `empty`;
- `sidecars only`: subtitles, audio, fonts, and the release's own `.nfo` or
  images;
- `ignored files only`.

Each row also carries a fingerprint: a hash of every path, size and mtime
under it.

Subfolders inside a release that still has videos are never offered. Removing
those is not the same feature, and a stray `RUS Sound/` folder is linked
anyway.

**Delete means trash.**

- The action moves the folder into `cleanup.trash_dir` with one `rename`, so
  the trash must be reachable by `rename` from every source root. A matching
  `st_dev` is not enough: inside a container, two bind mounts of the same
  filesystem still fail with `EXDEV`. The default is
  `/data/media/.bakalibrary-trash`, inside the same mount as the source
  roots and hidden from the scanner by the `**/.*` ignore. On media host,
  `/mnt/media` and `/data/media` are the same device and not separate
  btrfs subvolumes (checked). At startup, a probe folder is renamed from each
  source root into the trash and back. If that fails, cleanup is turned off
  with an error.
- Each trashed folder is recorded with its original path, size and the time it
  was trashed.
- Restore moves it back, unless something now exists at the original path.
- The trash is purged after `cleanup.purge_after` (default 30 days). There is
  also a per-item "delete now", which needs its own confirmation.
- Permanent removal uses `std::fs::remove_dir_all`, which does not follow
  symlinks out of the folder.
- A trash folder is used instead of the freedesktop trash (the `trash` crate)
  because the service runs in a container under a service uid. The
  freedesktop per-user top-dir trash would put the files in a place that
  user's desktop never shows.

**Safety checks at the moment of the action**, in the engine and not in the
API:

1. The path must be a direct child of a configured source root. It is
   resolved without following symlinks, and anything containing `..` or a
   symlink at the top is refused.
2. The release is rescanned and compared with the fingerprint the UI showed.
   If anything changed, for example a video arrived, that folder is refused
   and the list is refreshed. The other folders go ahead.
3. The conditions above (no video, no markers, quiet for `min_age`) are
   checked again.

Each action is logged as an event with its paths and sizes. The release's
output entries are removed through the normal reconcile, triggered by the
watcher's events.

**Torrent client caveat.** If the torrent is still loaded in qBittorrent, it
will report missing files. The UI says so in the confirmation dialog. Removing
the torrent from the client as well is left to the later integration with the
torrent client.

**Opt-in.** Cleanup is off unless `cleanup.enabled = true`. When it is off,
the list is still shown (it is useful on its own), but the actions are
disabled, and the source mount can stay read-only.

### 5.12 Fonts for external ASS subtitles

Jellyfin's web player draws ASS subtitles in the browser. It uses the fonts
attached to the MKV plus the server-wide fallback-font folder (Dashboard →
Playback). Font folders next to external `.ass` files are not read, so the
release fonts (50 `.ttf` files in the sample, under `fonts/`, `Fonts/` and
`RUS Subs/fonts/`) are gathered into that one folder.

- **Folder.** `<output>/.fonts/`, owned by bakalibrary and tracked in the
  manifest like any other output. Jellyfin's fallback-font path is set to it,
  with fallback fonts enabled.
- **Entries.** Symlinks to the source font files, so no space is copied. The
  link name is `<family>-<style>-<hash8>.<ext>`.
  - The family and style names are read from the font's `name` table with the
    `ttf-parser` crate.
  - `hash8` is the first eight hex digits of the file's BLAKE3 hash, so two
    different fonts that share a family name both stay, without clashes.
  - Identical files (the same hash) from different releases become one entry,
    which keeps a reference count of the releases that provide it.
- **Lifetime.** An entry is removed when the last release that provides it
  disappears. Fonts in `.ttc` collections are linked whole, named after their
  first face.
- **Optional filter.** With `fonts.only_referenced = true`, only fonts whose
  family appears in the release's `.ass` files (the `Style:` lines and `\fn`
  tags) are linked. This keeps the folder small when many releases ship large
  font packs. It is off by default until the spike shows whether size matters.
- **Risk** (spike in section 10): if the web player downloads every fallback
  font before playback, a large folder slows down subtitle start. The spike
  measures that with the sample's fonts and decides the `only_referenced`
  default.

## 6. Data model (SQLite through SeaORM)

| Table | Columns |
| --- | --- |
| `source_root` | id, path, kind_hint |
| `release` | id, root_id, rel_path, state (`pending`, `matched`, `review`, `ignored`, `empty`), parsed (JSON), last_scan_at |
| `file` | id, release_id, rel_path, inode, size, mtime, role, parsed (JSON), video_id (for sidecars), episode_key, sidecar_name |
| `match` | release_id, provider, provider_id, kind, season, episode_offset, score, method (`auto` or `override`), candidates (JSON), decided_at |
| `meta_record` | provider, provider_id, kind, payload (JSON), fetched_at, refresh_after |
| `manifest` | path, entry_kind, target_or_hash, release_id |
| `override` | id, key (release path or glob), payload (JSON: ref, kind, season, offset, file keys, sidecar moves, ignore), updated_at |
| `event` | id, at, kind, release_id, payload (JSON). Kept for a bounded period and backs the Activity page. |
| `trash_item` | id, source_root_id, original_rel_path, trash_path, size, file_count, reason, trashed_at, purge_after, state (`trashed`, `restored`, `purged`) |

- The SeaORM `Model`s stay inside `store`. Other crates see domain records,
  with the conversions written as entity methods.
- Times are `time::OffsetDateTime`.
- One migration per file under `crates/store/src/sql/migration/`.
- HTTP response caching is handled by `http-cache-reqwest` with its disk
  cache, not by our tables.

## 7. Configuration

The config is a TOML file loaded through `figment`. The API keys are only
taken from the environment: `BAKALIBRARY_TMDB_TOKEN`, and optionally
`BAKALIBRARY_JELLYFIN_API_KEY`.

```toml
output = "/data/media/.library"
state_dir = "/var/lib/bakalibrary"   # sqlite, http cache, anime-lists copy
listen = "0.0.0.0:8790"               # web UI and API
settle_secs = 60
rescan_hours = 6

[cleanup]
enabled = false                         # true needs a read-write source mount
trash_dir = "/data/media/.bakalibrary-trash"   # same mount as the sources
min_age_hours = 24
purge_after_days = 30

[http]
proxy = "socks5h://proxy.example:1080"   # or set BAKALIBRARY_HTTP_PROXY
no_proxy = ["localhost", ".example.com"]
timeout_secs = 30

[http.tmdb]
proxy = "http://other-proxy.example:3128"   # per-provider override

[http.jellyfin]
proxy = "none"                              # always direct

[matching]
auto_threshold = 0.85
margin = 0.08

[naming]
anime_title = "romaji"                # romaji | english | native
anime_alt_title = "english"           # english | native -> <originaltitle>
tmdb_title = "original"               # original | english; the other -> <originaltitle>
metadata_language = "en-US"           # plots, episode titles
release_rank = ["bdrip", "web-dl", "webrip", "hdtv", "dvdrip"]
default_sub_langs = ["rus", "eng"]

[[source]]
path = "/data/media/Anime"
kind = "anime"
```

## 8. Testing

- **Golden corpus.** `crates/scan/tests/fixtures/sample-tree.txt` holds the real
  path list (paths and sizes only, no media). A test helper builds an empty
  tree from it in a temporary folder. Golden tests then check:
  - the parser output for every video;
  - the release grouping and the file roles;
  - the sidecar association and the Jellyfin names: every Your Forma `.mka` is
    linked to its episode, the Mentalist subs are linked by episode key, the
    Tremors tracks all go to the one movie, and the Bishounen subs are orphans.
- **Providers.** `wiremock` serves recorded AniList and TMDB responses for
  each sample title. Live tests are `#[ignore]`d and run by hand to refresh
  the recordings.
- **Proxy.** For each outbound client (AniList, TMDB, anime-lists, images,
  Jellyfin), a test points the proxy setting at a `wiremock` server and checks
  that the request arrived there in absolute form. Further tests check that
  `no_proxy` and `"none"` bypass it, that a per-provider value wins, and that
  credentials never appear in the log output.
- **Cleanup.** Built on the golden corpus tree:
  - the list holds exactly these six folders, with the right reasons:
    `Bishounen Tanteidan`, `Welcome to the NHK`, `[VCB-Studio] Paprika`,
    `How.to.Sell.Drugs.Online.Fast.S01` and `S03` (srt and nfo only), and
    `Westworld (Season 1)` (empty);
  - `The.Boy.and.the.Heron...srt` is not listed, because its loose `.mkv`
    sits beside it;
  - the hidden `.parts` file and `cert.pem`/`key.pem` are never selectable;
  - trash and restore round-trip;
  - a video added after listing makes the action refuse that folder;
  - paths outside a root, `..`, and a symlink at the top are refused;
  - a trash folder that the startup rename probe cannot reach turns cleanup
    off;
  - purge removes only items past their date.
- **Store.** Tests use a real SQLite file in a temporary folder. No in-memory
  fakes.
- **Sync and watch.** Integration tests in a temporary folder:
  - create, rename and delete videos and sidecars, then check the symlinks and
    the manifest after the settle window (set short in tests);
  - check that foreign files in the output are never touched;
  - check that an overflow rescan reaches the same state.
- **End to end on media host**, with a dry run first. Run `bakalibrary plan` against
  the real `/data/media` and review the operation list. Then apply it to
  a scratch output root, point a test Jellyfin library at that root, and check
  in Jellyfin that the external tracks and NFO metadata appear.

## 9. Decisions

These were decided by the user. The sections above follow them.

1. **Anime grouping: group via TMDB.** When the crosswalk gives a TMDB tv ID,
   the AniList entries that share it become seasons of one show, numbered with
   the crosswalk's TMDB seasons. An entry without a crosswalk entry becomes its
   own show, with `[anilistid-N]` in the folder name.
2. **Anime movies: a separate `Anime Movies` library.**
3. **Duplicate releases: link the best release only.** Releases are ranked by a
   configurable order of source (BDRip > WEB-DL > HDTV ...), then resolution,
   then version. The others are listed on the Problems page, where one can be
   switched in as a per-release override.
4. **Metadata authority: full NFO, Jellyfin fetchers off.** The new Jellyfin
   libraries enable only the NFO metadata reader. All remote metadata and image
   fetchers are off, and so are "save artwork into media folders" and the NFO
   saver, so Jellyfin never writes into the output tree. bakalibrary writes
   every NFO field and every image itself. Whether `<lockdata>` is needed is
   part of the Jellyfin spike (section 10).
5. **Titles: romaji for anime; original or English for TMDB media, set in the
   config.**
   - `naming.anime_title = "romaji"` (also `english` or `native`). When the
     chosen title is missing, the next in the order romaji → english → native
     is used.
   - `naming.tmdb_title = "original"` or `"english"`. `original` uses TMDB's
     `original_title` / `original_name`, so a Korean show keeps its Hangul
     name. `english` uses the `en-US` title.
   - The language for plots, episode titles and taglines is
     `naming.metadata_language` (default `en-US`).
   - **Alternative title.** The second title goes into the NFO's
     `<originaltitle>`. Jellyfin's search matches the display name and
     `OriginalTitle` and nothing else (checked in the Jellyfin source,
     `Jellyfin.Server.Implementations/Item/BaseItemRepository.TranslateQuery.cs`),
     so both titles are searchable and both show on the item page.
     - TMDB media: `<title>` gets the `tmdb_title` choice and
       `<originaltitle>` gets the other one. With `tmdb_title = "original"`,
       a Korean show is titled in Hangul and is also found by its English
       name. When the two titles are identical, `<originaltitle>` is left
       out.
     - Anime: `<title>` is romaji and `<originaltitle>` is
       `naming.anime_alt_title` (`english` by default, or `native`).
   - `<sorttitle>` is used only for sorting (the display title without a
     leading article). It is never used for alternative titles, because it
     does not affect search. A third title (for anime, the native one when
     the alternative is English) has no searchable slot. It is written as a
     `<tag>` so it is at least visible and filterable.
6. **Shokofin: side by side first.** The new tree gets its own Jellyfin
   libraries, named `Anime (bakalibrary)` and `Anime Movies`. The Shokofin
   `Anime` library stays until the user decides to switch. The current
   `Movies` library, which points at the raw torrent folder, stays as well.
7. **Fonts: collect into Jellyfin's fallback fonts** (section 5.12).
8. **Output root: `/data/media/.library`.** It is hidden from the
   scanner by the `**/.*` ignore rule, and it sits on the same mount as the
   sources and the trash.
9. **Web UI access: forward auth at the reverse proxy.** The app has no login
   of its own. It listens only on the host's internal network, and the proxy
   serves it as `library.example.com` with the existing forward auth
   in front. When the proxy passes a user header, the app records the user
   name on each action in the Activity log, for trash and override actions in
   particular. It never uses that header for authorization.

## 10. Spikes to run before committing to the details

- **Jellyfin sidecars through symlinks.** Check that Jellyfin finds
  symlinked external `.mka`, `.dts` and `.ass` files whose targets live in
  other folders. Check how it parses `Name.AVO Гаврилов.rus.dts` and
  `Name.AniLibria.rus.forced.ass` (title, language, flags).
- **NFO provider IDs.** Check that `<uniqueid type="anilist">` in an NFO gives
  an AniList provider ID in Jellyfin, and that the installed AniList plugin
  uses it. Check whether a folder tag `[anilistid-N]` is read.
- **TMDB client.** Pick between `tmdb-api` (1.0.0-alpha.5) and `tmdb-rs`
  (1.0.4, typed v3 and v4). The test is search, tv details with seasons,
  episode details and images, all sent through our client with a proxy set.
  The choice also fixes the reqwest major version (section 5.10). If neither
  covers it cleanly, use a thin `reqwest` client with `serde` types for those
  four endpoints only.
- **AniList client.** Generate `cynic` types from the AniList schema
  (introspection, committed as a file). Check one `Page` search and one
  `Media` with relations. Budget 30 requests per minute (the current degraded
  limit) with `governor`, and honour `Retry-After` on HTTP 429.
- **inotify in the container.** On media host, a Docker bind mount of
  `/data/media`, read-only, must deliver events while qBittorrent
  writes. Measure the event rate during a download and the close-after-write
  behaviour.
- **NFO-only libraries.** With every remote fetcher off and only the NFO
  reader on, check that Jellyfin takes all fields and local images from our
  files, that a refresh rereads changed NFOs, and that it writes nothing into
  the output tree. Check whether `<lockdata>true</lockdata>` is needed or does
  harm.
- **Fallback fonts.** Point Jellyfin's fallback-font folder at a folder of
  symlinked sample fonts. Check that the web player renders an external
  `.ass` file with a non-embedded font. Measure what it downloads before
  playback (all fonts or only some) to set the `fonts.only_referenced`
  default.
- **Similarity scorer.** Run `strsim` and `rapidfuzz` over the sample titles
  against real candidate lists, and tune the thresholds on that data.

## 11. Phases

The order is chosen so that useful output appears early, and the risky
integration work comes after the offline core is proven against real data.

1. **Skeleton.** Workspace, lints, clippy config, mise tasks, pre-commit,
   the layout check, `telemetry`, config loading, `clap` subcommands as stubs.
2. **Offline core.** `scan`, `parse` and `sidecar`, with golden tests on the
   media host corpus. Command: `bakalibrary inspect <path>`, which prints releases,
   roles, parsed keys and sidecar links. It needs no network.
3. **Providers.** AniList client, TMDB client, the crosswalk loader, and the
   HTTP stack (client factory with proxy settings, cache, rate limit, retry).
   Recorded fixtures and the proxy tests.
4. **Matcher.** Scoring, season resolution, episode mapping, overrides, the
   review queue. Commands: `match --dry-run`, `review`, `pin`.
5. **Layout and sync.** The desired tree, NFO and artwork, reconcile with the
   manifest. Commands: `plan` (dry run) and `apply`. First real run is into a
   scratch root on media host.
6. **Daemon.** `watch`: debounced inotify, the settle window, the startup and
   overflow rescans, metadata refresh timers. The `engine` crate and its event
   channel.
7. **API and web UI.**
   - `api` routes with `oas-forge` docs and the SSE stream. The web bundle is
     embedded through `axum-vite-spa-bundle`.
   - `web/` scaffold copied from bakasync's tooling: Vite, Nuxt UI, Biome,
     ESLint, vitest, and the generated client.
   - Pages are built in the order Review queue → Releases → Problems →
     Video-less folders → Output preview → Dashboard → Library → Activity →
     Settings. The cleanup engine (5.11) lands with its page. Review and Releases
     come first because they replace the CLI flow from phase 4.
   - The API can start earlier, right after phase 4, if review through the CLI
     turns out to be painful on the real corpus.
8. **Deployment.**
   - A Docker image, built with cache mounts and pushed to the server
     registry.
   - A deploy tool stack on media host with these mounts:
     - `/data/media` as one bind mount. It is read-only while cleanup is
       off, with `/data/media/.library` bind-mounted read-write on top.
       It is fully read-write once cleanup is enabled, because the trash
       folder must be reachable by rename.
     - the state folder.
   - New Jellyfin libraries `Anime (bakalibrary)`, `Anime Movies`, `Movies`
     and `Shows`, pointed at the output root with NFO-only metadata. They sit
     beside the existing Shokofin `Anime` library and the raw `Movies`
     library, which stay until the user switches over. Fallback fonts point
     at `.library/.fonts`.
   - The web UI as `library.example.com` behind the proxy's forward
     auth.
9. **Later.** Jellyfin refresh calls, and integration with the torrent client
   for completion status.
