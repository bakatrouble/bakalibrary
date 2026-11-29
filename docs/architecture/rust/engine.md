# engine

Files: `crates/engine/src/lib.rs`, `engine.rs`, `actions/mod.rs`,
`actions/overrides.rs`, `actions/cleanup.rs`, `actions/trash.rs`, `queue.rs`,
`events.rs`, `error.rs`, `cleanup/mod.rs`, `cleanup/list.rs`, `cleanup/row.rs`,
`cleanup/trash.rs`, `cleanup/probe.rs`, `pipeline/mod.rs`,
`pipeline/release.rs`, `pipeline/scan.rs`,
`pipeline/match.rs`, `pipeline/catalog.rs`, `pipeline/sync.rs`,
`link/mod.rs`, `link/prepare.rs`, `link/item.rs`, `link/entries.rs`,
`link/meta.rs`, `link/error.rs`.

The crate is the daemon's core: the dirty-release queue, the per-release
pipeline, the library reconcile and the domain event bus. The linking stage
also lives here because it is a business rule, not a pure stage.

## Queue

`queue::ReleaseKey` is `(root_id, rel_path)`, the same pair the store keys a
release by. `DirtyQueue` is an in-memory `BTreeMap` of dirty releases with
their first and latest event. `mark` restarts the settle window on every
event; `mark_finished` records a close-after-write and makes the release due
at the next tick; a later `mark` clears that flag. `ready(now, settle)`
returns the releases quiet for the window or closed after writing, and
`take_ready` removes them. `Queue` is the shared `Arc<Mutex<_>>` wrapper the
watcher and the worker clone, so the watch stage can mark releases without
owning the engine.

A release marked again while its pass is running is queued afresh: the run in
flight finishes, and the next tick waits for another settle window. The queue
is not persisted. The startup rescan compares snapshots and marks what changed
while the process was down.

## Pipeline

`Engine` owns the store, the queue, the events, the provider catalog, the
artwork source and `PipelineConfig`. `run_due(now)` drains the due keys;
`run_keys` and `rescan` run named releases now. One `tokio::sync::Mutex`
serialises batches, so two passes never write the same release or manifest.

One release goes through `pipeline::release::process`:

1. `scan_and_store` scans the release with `scan`, stores the file rows
   (`FileRepo::replace`), parses the main videos with `parse`, records the
   parse on the release, and associates sidecars with `sidecar`, storing each
   link's `video_id` and Jellyfin name. A folder that vanished is `Empty`
   (gone), and a folder with no main video is `Empty`; both replace the file
   rows so the UI stops showing stale files.
2. The override rule for the release path is decoded. `ignore` sets
   `release.state = ignored` and stops.
3. `match` runs only when the release has no accepted match yet. A release in
   `review` keeps its suggestion; a matched release keeps its row. The stage
   routes `anime` roots to AniList and `auto` roots to TMDB (film or show from
   the parsed episode numbers), searches with the parsed titles, annotates
   AniList candidates with their sequel-chain season, applies the thresholds
   and resolves the season the name states. A hint neither the chain nor the
   crosswalk reaches is a review even when the title matched. The chosen
   entry is warmed in `meta_record` (`Catalog::warm`), so the layout needs no
   provider call.
4. A pinned `ref` override writes a `match` row with `method = override` and
   warms the entry without searching. Its `season`, `offset` and `kind` fields
   win over automatic values.
5. The new row and the release state are written in one transaction
   (`MatchRepo::apply`, or `review_without_candidate` for a search without
   hits), then a `release.matched` or `release.review` event is published.

After the batch, `pipeline::sync::reconcile` runs the linking stage over the
whole library, builds the plan, applies it and publishes `release.linked`,
`release.skipped` and `sync.applied`. The sync unit is the library, not one
release, because duplicate ranking and shared show documents span releases.
Releases in `review`, `ignored` and `pending` are not planned: their manifest
rows stay until a person or a later run decides, as PLAN section 5.7 says.
Only matched releases, empty releases and duplicate losers are in the planned
set.

A release that fails on its own (a provider error, for example) becomes a
`release.failed` event with the stage error and does not stop the batch. A
whole-batch failure (a store read, the linking stage, the reconcile) is
returned; the keys have already left the queue, and the startup rescan covers
the next attempt.

## Matching seam

`pipeline::catalog::Catalog` is the provider seam: search AniList, read one
AniList entry, search TMDB as a film or a show, and warm an entry's details.
`ProviderCatalog` implements it over `AnilistClient` and `TmdbClient`; a
missing TMDB token makes the TMDB route fail one release with
`CatalogError::NotConfigured` instead of taking the daemon down. The season
resolver reads entries through the same trait, so no client is built inside
the matcher. `Catalog::budgets` has a default empty answer and the production
catalog reports the AniList pace for the Dashboard.

## Actions

`actions/` holds the rules the web UI triggers. The API crate calls these
methods and never writes a rule itself.

- `pin_release(id, ref, fields, actor, now)` writes the override keyed by the
  release path and the `method = override` match rows for every release at
  that path in one transaction, then publishes `release.matched` with the
  `actor` in the payload when one was passed.
- `write_override(id, payload, actor, now)` writes the rule; a reference also
  writes the match rows and marks the releases matched, `ignore` marks them
  ignored, and any other payload returns them to `pending`. It publishes
  `override.written` with the actor.
- `rescan_by_id(id, actor, now)` publishes `release.rescan` and runs the
  release through the normal pipeline.
- `preview()` returns the cached plan when nothing has been written since it
  was built (`src/preview_cache.rs`). Otherwise it locks the worker, links the
  library, builds the plan without writing, and caches the result. Every
  action that writes takes a guard that ends the cached preview when it
  finishes, on any path. A preview that started before a write is not stored,
  so a stale result cannot outlive the write that made it.
- `apply_now(actor, now)` links, plans and applies, and `sync.applied` carries
  the actor.
- `Engine::catalog()` exposes the search seam to the API.

A missing actor adds no `actor` key, so a person action is distinguishable
from the pipeline's own events.

## Cleanup

`cleanup/` is the video-less folder feature (PLAN section 5.11). The list is
built even when cleanup is off: it is useful on its own and the page disables
the actions.

- `cleanup/list.rs` scans every source root once. Folder releases go through
  `cleanup/row.rs`, which refuses a video (extras included), a
  `*.parts`/`*.!qB` marker, a `keep` override, and a folder whose newest file
  or folder mtime is inside `cleanup.min_age`. The reason is `empty`,
  `ignored_files_only` (every file also matches an ignore glob) or
  `sidecars_only` (the release's own `.nfo` and images left). Loose root files
  are `loose_sidecar` rows when their role is subtitle, audio or font and are
  selectable; an unknown or image file is shown with `ignored_files_only` and
  is never selectable. A row carries the file list, size, role counts, last
  change and a BLAKE3 fingerprint over every path, size and mtime.
- `cleanup/probe.rs` renames a dot-prefixed scratch folder from each root into
  the trash and back at startup. A `st_dev` check would pass between two bind
  mounts of one filesystem and still fail the rename, so the probe is the only
  honest test. A failure disables cleanup.
- `cleanup/trash.rs` names a trash entry from the timestamp and a hash of the
  source path, moves it with one `rename`, restores it only when the original
  path is free, and removes a folder with `remove_dir_all` (a loose file with
  `remove_file`).
- `actions/cleanup.rs` holds the engine methods. `cleanup(now)` lists.
  `trash(requests, actor, now)` re-checks each path: a direct child of a
  registered root, not a symlink, freshly scanned, the same fingerprint and
  the same conditions; a refusal is per row and the batch continues. The
  rename happens first and the `trash_item` row second, and a failed row
  write puts the folder back. `restore_trash` and `purge_trash_item` move the
  row state, and `purge_trash(now)` removes every row past its date. Each
  batch publishes `cleanup.trashed`, `cleanup.restored` or `cleanup.purged`
  with the paths and sizes; the automatic purge has no actor.

The worker calls `purge_trash` at startup and hourly. Trashing a folder is
not a reconcile: the watcher sees the removal and marks the release dirty, and
the next pass records it `empty` and removes its manifest entries the normal
way.

## Events

`events::EventKind` is the engine-owned vocabulary (`release.scanned`,
`release.matched`, `release.review`, `release.ignored`, `release.empty`,
`release.skipped`, `release.linked`, `release.failed`, `sync.applied`,
`watch.rescan`, `release.rescan`, `override.written`, `cleanup.trashed`,
`cleanup.restored`, `cleanup.purged`). `Events::publish` appends the row through `EventRepo` first
and then broadcasts the stored `Event` on a bounded `tokio::sync::broadcast`
channel. A subscriber that lags loses broadcasts but can reload the history
from the store; no subscriber is not an error.

## Linking

`link::link_library(store, options)` returns the desired entries for every
release that can be linked, the global font folder, the skipped releases, the
duplicate count and the full `DuplicateReport` (the Problems page lists the
losers and why they lost).

1. It reads the source roots and the releases in `release.state = matched`.
   Releases in `empty` are added afterwards with an empty entry list, which is
   how sync removes the output of a release that lost its last video.
2. For each matched release it scans the release folder with `scan`, parses
   the main videos with `parse`, applies the match's episode offset, associates
   sidecars with `sidecar`, and registers the release's fonts in the layout
   `FontFolder`. Fonts are contributed even by a release whose metadata is
   missing, because the font bytes do not depend on a provider.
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
   `naming.release_rank`). An override's `prefer = true` marks every claim of
   its release first, and that flag beats source, resolution and version, so a
   person can switch a slot without editing the release. Only the winning
   release of a film or episode slot contributes that entry; a release that
   loses all its slots stays in the result with no entries.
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

- Per-file keys and sidecar moves are not fed into the episode map yet.
  `ignore`, `ref`, `kind`, `season`, `offset` and `prefer` are.
- An AniList episode that resolves into a related entry's show is claimed, but
  the layout item covers only one show per release. The linking stage will
  build the related items; until then such an episode is not written.
- The duplicate `current` flag is false: the manifest does not yet map a slot
  to the release path that links it.
- File rows store role, parse and sidecar association; the episode key column
  stays empty until the map is persisted for the API.
- A matched release is not re-matched on every filesystem event; metadata
  refresh is the daemon's timer, not this stage.

## Tests

`crates/store/tests/unit/events.rs`, `files.rs` and `release_scan.rs` cover
the new repos on a real SQLite file. `crates/engine/tests/unit/queue.rs`
covers the settle window, re-marking and the shared queue;
`events_bus.rs` covers persistence, broadcast and the kind text forms;
`engine_pipeline.rs` runs the whole pipeline against a temp source tree and
store with a fixed catalog for the film, series, anime, empty and settle
paths; `engine_decisions.rs` covers review, a search without hits, ignore,
a pin and a provider failure, and that review/ignored releases keep the rows
they linked before; `prefer.rs` checks that an override switches the duplicate
winner and `send.rs` that the link and engine futures are `Send` and run from
a spawned task. `link.rs` covers the linking stage and `offset.rs` the episode
offset. `actions.rs` covers the pin and override writes with the actor in the
event payload, the pending transition of a non-reference rule, and that
`preview` writes nothing while `apply_now` writes the tree and publishes the
actor. `cleanup.rs` rebuilds the media host corpus and checks the list holds exactly
the six video-less folders with their reasons, that the loose `The Boy and the
Heron` subtitle is not offered and `cert.pem`, `key.pem` and the `.parts` file
are never selectable, the minimum age, partial markers, extras, `keep`, the
trash/restore round trip for a folder and a loose sidecar, the refusal of a
folder that gained a video or changed its fingerprint, `..`, nested,
absolute and symlink paths, a failed startup probe, the timed purge and the
disabled actions.
