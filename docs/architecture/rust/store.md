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
`ReviewItem`.

## Repos

The `Store` handle exposes one repo field per stage; the repos hold the
connection and expose inherent methods. There is no `Store`-wide trait.

- `Store::meta` (`repos/meta.rs`): the provider metadata cache, one upsert on
  `(provider, provider_id, kind)`. The provider client decides staleness; the
  repo only stores what it is given.
- `Store::releases` (`repos/release.rs`): read one release, list the releases
  in a state in path order, and set a release's state. The state update is one
  `UPDATE`, so a concurrent rescan cannot drop a column it does not touch. A
  missing id is `StoreError::MissingRelease`.
- `Store::matches` (`repos/match_repo.rs`): read and upsert a `match` row,
  clear one, and read the review queue.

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
and the review queue with and without a suggestion.
