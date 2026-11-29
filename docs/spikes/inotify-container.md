# Spike: inotify in the container

Date: 2026-11-28

## Question

On the media host, does a read-only Docker bind mount of `/data/media` deliver
the full inotify stream while qBittorrent writes? Is close-after-write a
reliable "download finished" signal? What breaks with new directories,
event bursts, queue overflow and the rename-based trash?

## Method

Scratch directories under `/data/media` and `/root`, a container with
a read-only bind of the first, `inotifywait` and a raw inotify reader in
Python. A host script simulated a 60 MiB torrent at 1 MiB/s with `fsync` per
chunk and a final `.part` rename, wrote from a second container, created
2000-file bursts, and raced `mkdir` against the first write. A second
container with two read-write bind mounts of sibling directories tested
renames, and the planned read-only tree plus read-write `.library` overlay
was tested separately.

## Result

- The read-only bind delivered everything: create, open, attrib,
  close-write and delete for a file touched on the host.
- The simulated download produced exactly 60 `IN_MODIFY` events, one per
  write, gaps 1.005/1.008/1.010 s, with no loss. `IN_CLOSE_WRITE` arrived
  exactly once, at `close`, 1 s after the last chunk; a file kept open after
  its last write produced it only at close. `IN_MODIFY` therefore means still
  downloading and `IN_CLOSE_WRITE` is the completion signal.
- A finished `.part` rename delivered `MOVED_FROM` then `MOVED_TO` 9 us
  apart. Subfolders delivered create/delete for the directory and the files
  in it.
- A burst of 2000 small files (8000 events) and 2000 unlinks were drained
  without loss; a raw reader sustained about 55,800 events/s while the host
  created 100,000 files. Writes from a second container (the qBittorrent
  pattern: `dd conv=fsync` then `mv`) produced the same sequence, so events
  are per-inode, not per mount namespace.
- New-directory race: inotify is not recursive, and the watch on a new
  directory exists only after its create event. `mkdir` followed immediately
  by a write lost the file's creation event in 10 of 10 cases at zero delay
  and in 0 of 10 at 0.5 ms or more; a 20-folder batch lost 19 of 20. A
  daemon must watch a new directory and then rescan it.
- Queue overflow is silent in inotify-tools 4.23.9: 40,000 files filled the
  16,384-event queue and produced one `IN_Q_OVERFLOW`, but `inotifywait`
  printed nothing. Raw inotify sees the flag. `notify` 8.2.2 maps
  `EventMask::Q_OVERFLOW` to `EventKind::Other` with `Flag::Rescan`
  (`src/inotify.rs:213`), so its inotify backend is acceptable; a wrapper
  that hides the flag is not.
- Rename across two read-write bind mounts of sibling directories on the
  same btrfs failed with `EXDEV` in both directions, while every rename
  inside one bind mount and the same rename on the host succeeded. The mount
  boundary, not the filesystem, causes it.
- The planned layout (read-only bind of the tree, read-write bind of
  `.library` on top) accepts our writes into `.library` and refuses writes
  into the tree, which is what cleanup off needs. A rename from the tree into
  `.library` returns `EXDEV`, so the trash cannot be a separate mount.
- The tree has 306 directories against `fs.inotify.max_user_watches` 524288,
  `max_user_instances` 1024 and `max_queued_events` 16384.

## Decision

Keep `notify` with the inotify backend and `notify-debouncer-full`, with two
added obligations:

- after a directory-create event, add its watch and rescan it before its
  contents are treated as known;
- treat `IN_Q_OVERFLOW` as a rescan trigger, and keep a regression test that
  an overflowed queue produces a rescan (the `Flag::Rescan` path), rather
  than relying on a wrapper.

`IN_CLOSE_WRITE` stays the settle trigger, `MOVED_TO` marks a completed
torrent, and the settle window still covers files that keep their handle
open.

The deployment mounts keep the read-only tree plus read-write `.library`
overlay while cleanup is off. With cleanup on, the whole tree is one
read-write mount and `.bakalibrary-trash` is a plain subdirectory of it.
