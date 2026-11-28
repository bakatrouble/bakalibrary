# store

Files: `crates/store/src/lib.rs`, `store.rs`, `error.rs`, `records/*`,
`repos/*`, `sql/*` (connection, entities, migrations), `test_helpers/*`.

The crate owns the SQLite database: opening it, migrating it, and every SQL
statement. No other crate opens SQL or sees a SeaORM `Model`. The rest of the
workspace holds a `Store` and calls its repo fields.

## Connection

`Store::connect(database_url)` takes a `sqlite:` URL. It creates the file and
its parent folder when missing, runs the migrations on a single connection,
then opens a runtime pool of eight connections in WAL mode with foreign keys
on and a five-second busy timeout. Migrations run alone because DDL through a
pool that hands out a second connection mid-change can fail; the runtime pool
opens only once the schema is final. `is_healthy` is a `SELECT 1` for the
startup log and the Dashboard, not a gate on individual calls.

## Records and models

Every table has a record in `records/`, which is what callers see, and a
SeaORM model in `sql/entities/`. The model is crate-private; the conversion is
two methods on the entity, `from_record` and `into_record`. `ReleaseState`,
`MatchMethod`, `ManifestEntryKind`, `TrashState` and `CleanupReason` are
store-owned enums (`records/state.rs`) stored as the same lowercase text serde
writes; `MediaKind` and `FileRole` come from the schema crate.

The public record types are plain `serde` data: `SourceRootRecord`,
`ReleaseRecord`, `FileRecord`, `MatchRecord`, `MetaRecord`, `ManifestEntry`,
`OverrideRecord`, `EventRecord`, `TrashItemRecord`, and the composed
`ReviewItem`. `OverridePayload` is the typed shape of `OverrideRecord`'s JSON
payload.

## Repos

The `Store` handle exposes one repo field per stage; the repos hold the
connection and expose inherent methods. There is no `Store`-wide trait.

- `Store::meta` (`repos/meta.rs`): the provider metadata cache, one upsert on
  `(provider, provider_id, kind)`. The provider client decides staleness; the
  repo only stores what it is given.
- `Store::releases` (`repos/release.rs`): read one release, find it by root
  and path, list the releases in a state, under one root or all of them,
  record a scan's parse and time, `ensure` the row a watcher first reports
  (created `pending`), set a release's state, and `move_to` a release when its
  folder is renamed. The state update is one `UPDATE`, so a concurrent rescan
  cannot drop a column it does not touch. `move_to` keeps the release id, so
  its match, state and manifest rows follow; it rewrites the file path prefix
  and moves the exact override key in the same transaction, and refuses when
  the target path already has a release. A missing id is
  `StoreError::MissingRelease`.
- `Store::files` (`repos/file.rs`): list one release's files, list every file
  row for the Problems view, and `replace` a release's scanned set in one
  transaction. A path that is still there keeps its row id; a path that is
  gone loses its row; the association fields are cleared so the sidecar stage
  runs again. `link_sidecar` writes a sidecar's `video_id` and Jellyfin name.
- `Store::events` (`repos/event.rs`): append one activity row, read the history
  newest first for one release or for all, read it with a kind filter applied
  in the query (so a filtered page is not emptied by the limit), and prune
  rows older than a cutoff. The engine writes the row before broadcasting it.
- `Store::matches` (`repos/match_repo.rs`): read and upsert a `match` row,
  clear one, read every row (the Releases list filters by kind) and read the
  review queue.
- `Store::overrides` (`repos/override_repo.rs`): list, read, write and delete
  user rules, resolve the rule that applies to a release path, and write a
  rule together with the decisions it implies.
- `Store::manifest` (`repos/manifest.rs`): list every owned output path, list
  one release's rows or the global rows (`release_id` is null), read one path,
  upsert one row or many in one statement, and delete paths or a release's
  rows. The sync stage writes a row after every successful write and deletes
  it after a removal (PLAN section 5.7).
- `Store::sources` (`repos/source_root.rs`): list the configured source roots,
  read one by id or by path, and `ensure` the row for a configured path. The
  service registers every root at startup, so the watcher and the pipeline
  have an id; an existing row keeps its id and takes a changed kind hint. The
  linking stage resolves a release's `root_id` to the absolute path its
  relative paths start from.
- `Store::trash` (`repos/trash.rs`): insert a cleanup trash row (the store owns
  the id), read one by id, list the rows in one state oldest first, list the
  trashed rows whose purge date has passed, and move a row to another state.
  The engine writes the row after the rename and rolls the rename back when
  the write fails; a missing id is `StoreError::MissingTrashItem`. The
  `trash_item.source_root_id` foreign key is `RESTRICT`, so a root with trash
  history cannot be deleted.

### Match rows and the review queue

`match` has at most one row per release and it holds the scored candidate list
the decision was made from. `MatchMethod` says what the row is:

- `auto`: the scorer accepted the top candidate at or above the auto threshold
  and with the required margin;
- `review`: the scorer's best candidate, kept as a suggestion for a person; it
  links nothing while `release.state` is `review`;
- `override`: a person's pin, stored in `override` as well.

`MatchRepo::apply(record, state)` writes the row and the release state in one
transaction, after checking the release exists: a crash cannot leave the two
disagreeing, and a missing release is `StoreError::MissingRelease` with
nothing written. `review_without_candidate` does the same for a review whose
search found nothing, removing any row an earlier run left behind. `put`
alone does not move the state and exists for tests and repair paths; `clear`
removes a row without touching the state.

`MatchRepo::review_queue()` left-joins the releases in `release.state =
review` with their `match` row, ordered by relative path. A `ReviewItem` is
the release plus an optional suggestion: a release whose search found no
candidate has no row and still belongs in the queue, because a person can pin
a ref by hand.

### Overrides

An `override` row is one user rule, keyed by a release path or a glob. The
payload column is JSON so the web UI and the CLI can edit it without a
migration; `OverridePayload` is its typed shape and the store validates it on
every write. It carries the provider `ref`, the `kind`, a `season`, an
`offset` added to every parsed episode, per-file `EpisodeKey`s, sidecar moves
(sidecar path to video path), `ignore`, `prefer` and `keep`. A rule must set
at least one field, `ignore` is exclusive with `keep` and `prefer`, a `kind`
must agree with its `ref`, and unknown JSON fields are rejected so a typo in
an imported file is reported rather than dropped.

A key containing `*` or `?` is a glob (`**` crosses folders, `*` and `?` stop
at `/`); any other key is the exact release path, so a folder such as
`[VCB-Studio] Paprika` needs no escaping. `OverrideRepo::resolve(path)` returns
the exact key when there is one, otherwise the longest matching glob, with a
tie broken by the lexicographically smaller key. `put` and `put_many` validate
every rule first, so a bad import writes nothing; `put_many` is one
transaction. `apply(key, payload, decisions, now)` upserts the rule and writes
each decision's `match` row and release state in the same transaction, which
keeps a `pin` visible in the review queue before the next rescan.

## Migrations

One file per migration under `sql/migration/`; never edit one that has run.
The initial migration creates the nine PLAN section 6 tables with the unique
keys (`source_root.path`, `override.key`, `(root_id, rel_path)` on `release`,
`(release_id, rel_path)` on `file`, `meta_record` by
`(provider, provider_id, kind)`) and the cascade rules. Adding a value to a
store-owned enum is a data change, not a migration: the column is text.

## Tests

`crates/store/tests/unit/` runs against a real SQLite file in a temporary
folder, never an in-memory fake. `support::scratch()` opens one;
`test_helpers` (the `test-helpers` feature the dev-dependency enables) seeds
records and inspects the schema. `repos.rs` covers the release state moves,
the match upsert, the transactional `apply`, the rollback on a missing release
and the review queue with and without a suggestion. `files.rs` covers the
file-set replacement and sidecar links, `events.rs` the append, history and
prune paths, and `release_scan.rs` the `ensure`/`record_scan` lookups.
`manifest.rs` covers the
manifest round trip, the upsert replacing kind/target/owner, the list scopes
(everything, one release, global), the batch upsert, path deletes, the row a
release deletion leaves unowned, and the source-root reads. `overrides.rs`
covers the rule round trip, the payload validation, exact-key and glob
resolution and the transactional pin write. `trash.rs` covers the insert and
its root foreign key, the state-filtered ordered list, the due query, the
state move and its missing id, and the restricted root delete.
