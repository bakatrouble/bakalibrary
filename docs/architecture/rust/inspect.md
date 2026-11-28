# inspect

Files: `src/inspect/mod.rs`, `report.rs`, `render.rs`, plus `src/cli.rs` and
the dispatch in `src/lib.rs`.

`bakalibrary inspect` is the offline proof of the scan, parse and sidecar
stages. It walks a source root, parses every release, associates its sidecars
and prints what those stages found. It reads no configuration and contacts no
provider, so the same output comes from a copy of the corpus and from the
live tree.

## Paths

The positional path is a source root: every release in it is reported.

With `--root <source root>`, the positional path is one release instead: a
release folder or a loose file, either relative to the root or an absolute
path inside it. `.` together with `--root` means the root itself. Without
`--root`, a file path is accepted as a loose release: its parent becomes the
root and the file names the release it belongs to.

An absolute path outside `--root` is refused. A release path goes through
`Scanner::scan_release`, so `..`, an ignored top-level folder and a loose file
that belongs to no video are refused there.

Because `--root` decides the mode, a release folder is never guessed from its
contents: a folder holding only season subfolders looks exactly like a source
root whose releases are named `Season 1`, `Season 2`.

## Report

`Report` holds the root, one `ReleaseReport` per release and the root-level
loose files. A `ReleaseReport` is the scanned `Release`, its `ParsedRelease`,
the parsed key of every video (keyed by root-relative path) and the sidecar
`Association`.

Rendering is line based and stable:

```
root /data/media/Anime

release "Your Forma [WEB-DL AMZN 1080p AVC AAC]" directory
  parsed kind=episode season=1 episodes=1-13 year=2025 folder_title="Your Forma"
  title "Your Forma" invariant
  file video "Your Forma .../Your Forma - 01 ...mkv" key=s01e01
  file audio "Your Forma .../RUS Sound/Your Forma - 01 ...mka"
  link "..." -> "..." rule=stem_prefix role=audio lang=rus flags=- title=- name="..."
  orphan "..." role=subtitle reason=unmatched

loose "cert.pem" role=ignored

totals releases=..., files=..., videos=..., ...
```

A file line carries its `FileRole` and, for a video, the episode key the
matcher will use: `s01e02`, `e48.5`, or none when the name has no episode
number. A file without its own season takes the release season, so
`Hannibal.S03` files show `s03e01`. The release line's `parsed` summary gives
the kind hint, season, episode span, year and folder title; the `title` lines
list the candidates the matcher may search with and which rule produced each.

Link lines show which rule matched, the language, flags and the Jellyfin file
name. Orphan lines show why a sidecar stayed unlinked. The totals count every
file by role, loose files included, and sum the links and orphans.

Association uses `Options::default()`: the report names no default subtitle,
because the config that lists `naming.default_sub_langs` is not read. The
`default` flag appears only when the source file name carries the word.

The output is written to stdout by `inspect::print`; the report itself is
plain data, so the tests assert both the `Counts` and the rendered lines.

## Tests

`tests/unit/inspect.rs` builds temporary trees for the role, key and link
lines, both `--root` modes, a loose file, an empty root and an outside-root
error. The corpus test rebuilds the media host path list from
`crates/scan/tests/fixtures/sample-tree.txt` and checks the totals against the
scan crate's golden role counts: 79 releases, 2336 files, 685 videos, 814
subtitles, 264 audio tracks, 50 fonts, 19 extras, 296 images, 208 ignored
files, 984 links and 94 orphans. It also checks that every link points at a
main video of its own release and that every video got a parsed key.
