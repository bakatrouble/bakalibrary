# watch

Files: `crates/watch/src/lib.rs`, `daemon.rs`, `router.rs`, `mapping.rs`,
`rescan.rs`, `carry.rs`, `error.rs`.

The crate is the filesystem watcher behind the daemon (PLAN section 5.8). It
owns no pipeline stage and no SQL: it turns notify events into release keys,
writes them to the engine's dirty queue, and asks for full rescans when the
event stream cannot be trusted.

## Watching

`Daemon::run` installs `notify::RecommendedWatcher` on every source root
recursively, wrapped by `notify-debouncer-full`. The debouncer merges event
bursts, pairs `MOVED_FROM`/`MOVED_TO` into one rename, keeps a file-id cache
and delivers `Access(Close(Write))`. The notify config keeps `CORE` events
plus `ACCESS_CLOSE`; close-for-read and open events are noise on a busy tree.

`Daemon::new` takes the store, a cloned `Queue`, the event bus, the roots and
`Settings` (`debounce`, `rescan_every`). The debounce is the event merge
window; the settle window itself is `settle_secs` in the engine's pipeline
config, and `rescan_hours` becomes `rescan_every`. `Daemon::run` runs the
startup rescan after the watches are installed, so a change between the scan
and the first event is buffered by the debouncer rather than lost.

## Routing

`Router::signals` maps one debounced event:

- An overflow or a backend rescan flag (`Event::need_rescan`, the inotify
  `IN_Q_OVERFLOW` mapping) is `Rescan(Overflow)`.
- `Access(Close(Write))` is `Dirty { finished: true }`: the release is due at
  the next tick. A later modify event clears the flag and restarts the settle
  window, because the writer reopened the file.
- `Create(Folder)` is `NewDirectory`: the daemon re-adds the watch and queues
  the release. The scan of the release, not the file event, is what finds files
  written in the same instant as `mkdir`, before the watch existed.
- A rename with both paths is `Renamed`. A folder move is carried: the release
  row, its match, state and manifest rows hang off its id, so they follow the
  new path. A file move inside a release only queues that release; a move
  outside every root queues the old release so it becomes `empty`.
- Everything else with paths queues the release of every path.

`Mapper::key` applies `Scanner::release_path`, so the watcher and the scan
stage agree on the release of a path, including loose videos and their
sidecars. The compiled ignore matcher keeps the output tree (`.library`) and
the other ignored names out of the queue.

`carry_rename` checks the moved tree against the stored files by inode and
size before `ReleaseRepo::move_to` runs: a folder that was replaced rather
than renamed is a different release and is matched again. The exact override
key moves with the release path in the same store transaction.

## Rescans

`rescan::changed_releases` walks one root and compares each release's file set
with the store by path, size, mtime and inode. A release the tree lost is
reported so the pipeline marks it empty; a release only the store knows is
reported the same way. A root that is not a readable directory is skipped
with a warning: a briefly dismounted source must not empty the library.

Startup, debouncer errors, overflow and the optional periodic timer all run
this comparison and publish `watch.rescan` with the reason and the number of
changed releases. The changed keys enter the dirty queue with the normal
settle window. Errors while handling events are logged; they do not stop the
daemon, and the next rescan repairs the state.

## Tests

`crates/watch/tests/unit/` covers the router and the carry rules without a
watcher, then runs the daemon against a real inotify stream in a temporary
tree: a write plus close marks the release finished, a folder rename carries
the match and queues the new path, a new empty folder is queued on its create
event, a file written right after `mkdir` still queues the release, and the
periodic timer marks a release that the store has and the tree lost. The
rescan tests assert that an unchanged tree reports nothing, a grown or added
file reports its release, a missing root keeps its rows, and a vanished
release is reported. The scan, store and engine crates test the helpers it
uses: `release_path`, `move_to` and the queue's finished flag.
