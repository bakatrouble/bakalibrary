# sync

Files: `crates/sync/src/lib.rs`, `plan/mod.rs`, `plan/diff.rs`, `apply.rs`,
`entry.rs`, `error.rs`.

The crate is the reconcile stage (PLAN section 5.7). It takes the desired
entries the linking stage produced, diffs their union against the `manifest`
table and the disk, and writes the difference. It reads the store only through
`ManifestRepo`, so no SQL lives here; it is not a pure stage because it owns
the atomic writes.

## Plan

`Contribution` is one release's entries, or the global entries (the
fallback-font folder) with `release_id = None`. `Plan::build` merges the
contributions by path:

- identical paths from two releases collapse to one entry owned by the
  smaller release id (global entries rank before release entries);
- two different contents for one path are a `ConflictReason::DuplicatePath`,
  and the path is blocked from both writing and removing;
- a path that is absolute, empty or contains `.`/`..` is
  `ConflictReason::UnsafePath`; a non-absolute symlink target is
  `ConflictReason::UnsafeTarget`.

It then diffs the merged map:

- a manifest row with the same kind and target or hash is unchanged;
- a row a run does not plan (`planned` holds the release ids whose rows may
  go) is left alone and reported as `ForeignOwner`; the engine plans only
  matched, empty and duplicate-losing releases, so a release in `review`,
  `ignored` or `pending` keeps its rows;
- a different row owned by a planned release is retargeted;
- a missing row whose path exists on disk is a `ForeignFile` unless the
  desired kind is a directory, in which case an existing directory is
  adopted;
- a row that is no longer desired is removed only when the disk still matches
  its recorded kind and target or hash (`ChangedOnDisk` otherwise). Rows
  owned by no release are always considered; they are global entries or
  orphans left by a release deletion.

Writes are ordered by path, so parents come before children. Removals are
ordered deepest first, so a folder is tried after its files.

Artwork is downloaded during a plan through `ArtworkSource`, because the
manifest stores the image's BLAKE3 hash: the hash decides between "unchanged"
and "retarget". A dry run therefore fetches images but writes nothing to the
output root. NFOs are hashed from the bytes the layout produced.

## Apply

`apply(plan, root, manifest)` creates the root if needed and executes each
operation:

- a directory is created (or adopted), then its row is written;
- a symlink is written under a temporary `.bakalibrary-link-<pid>-<n>` name in
  the target's folder and renamed over the path;
- NFO and image bytes go through `NamedTempFile`, are flushed and synced, and
  are persisted (renamed) over the path;
- each successful write upserts its manifest row immediately;
- a removal re-checks the kind and target or hash, unlinks or removes the
  directory, then deletes the row. A missing path only drops the row. A
  non-empty folder is `NotEmpty` and keeps its row for the next run.

An ancestor that is a symlink or a non-directory is refused while preparing
a write: following it would land outside the tree the manifest describes. A
path that changed after planning is skipped: a file that appeared where no
row existed is `ForeignFile`, a recorded file whose content changed is
`ChangedOnDisk`. The foreign file survives and no row is written.

`Applied` reports the write count, the removal count and the apply-time
conflicts. `Plan::render` is the plan text: one line per operation and per
conflict, with a count summary.

## Tests

`crates/sync/tests/unit/` uses a temporary output root and a real SQLite file.
`plan.rs` covers ordering, adoption, foreign files, unplanned rows, duplicate
paths, unsafe paths, hash-based removal checks and globals; `apply.rs` covers
writes, atomic replacement, retargeting, idempotence, pruning, foreign files,
post-plan changes and a non-empty folder.
