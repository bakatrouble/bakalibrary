# scan

Files: `crates/scan/src/lib.rs`, `scan.rs`, `release.rs`, `classify.rs`,
`ignore.rs`, `snapshot.rs`, `error.rs`.

The crate reads one source root and returns its releases. It does no parsing,
matching or writing. Everything except reading the tree is pure, so the role
and grouping rules are tested without media.

## Releases

A release is a top-level folder under the root, or a loose video at the root
together with the loose sidecars that share its stem. `Scanner::scan` returns
the whole root; `Scanner::scan_release` rescans one release for the dirty
queue. A path with `..`, an absolute path, an ignored top-level folder, or a
loose file that belongs to no video is `ScanError::NotARelease`.

`Scanner::release_path` is the watcher's mapping rule without the requirement
that the path still exists: it returns the first component under the root for
a path inside a release folder, and the loose video for a root-level file.
A removed root-level name maps from its extension: a video is its own release,
a known sidecar belongs to the surviving video with the same stem, and any
other name is a release folder that disappeared.

`ReleaseKind` is `Directory` or `Loose`. `Release::has_video` counts
`FileRole::Extra` as a video, so a folder holding only creditless OP/EDs is not
offered for cleanup. `Release::main_videos` leaves extras out, which is what
sidecar association counts.

Loose grouping is by stem: a non-video file joins the video whose stem is the
longest prefix of its own stem at a word boundary (`.`, space, `_`, `-`, `[`,
`(`), so `Movie.rus.srt` joins `Movie.mkv` and `MovieNight.srt` does not.

## Roles and folder classes

`classify::role` maps extensions to `bakalibrary_schema::FileRole`: video
(`mkv mp4 m4v avi ts m2ts webm`), subtitle (`ass ssa srt vtt sup`, and `sub`
only with an `.idx` sibling), audio (`mka ac3 eac3 dts thd flac aac mp3 opus`),
font (`ttf otf ttc`), image (jpeg, png, webp, bmp, gif, tif, avif), and
`Ignored` for everything else. Files that match an ignore glob are `Ignored`
before extension rules apply.

`classify::folder_class` gives every file a `FolderClass`, decided from the
folders inside its release:

| Class | Folder names |
| --- | --- |
| `Extra` | `NC`, `NCOP`, `NCED`, `Creditless`, `Bonus`, `Extra`, `Extras`, `Menu`, `Trailers` |
| `Special` | `Special`, `Specials`, `SP`, `OVA`, `OAD` |
| `Sidecar` | language words and codes (`RUS`, `ENG`, `Rus subs`, `надписи`), role words (`Sound`, `Subs`, `Subtitles`, `Audio`, `Signs`, `Commentary`), and bracket group tags (`[AniDub]`, `[Wakaba-chan]`) |

Precedence is extra, then special, then sidecar. A video inside an extra folder
becomes `FileRole::Extra`; every other role is unchanged. A video in a special
folder stays `Video`, because season 00 is the matcher's decision.

## Ignore globs

`IgnoreGlobs` holds the patterns; `Scanner::with_ignore` replaces the default
set. The default set is `**/.unwanted/**`, `**/.*`, `**/*.parts`, `**/*.!qB`,
`**/BD menu/**`, `**/Scan/**`, `**/*sample*`. Patterns are matched
case-insensitively with literal separators against every path from the release
root down, so a match on a folder ignores everything below it even when the
pattern only matches entries inside. Gitignore's `!` negation is not supported;
there is no need for it yet. `IgnoreGlobs::matcher` compiles the set once for
a caller that matches many paths, such as the watcher on every event.

## Snapshots

`Snapshot` records size, mtime (`time::OffsetDateTime`) and inode.
`Snapshot::changed` reports a size or mtime change (the settle window's input
and a sign the file is still being written); `Snapshot::replaced` reports a
different inode, which means the rows must be re-keyed rather than reused. The
snapshot is read from `symlink_metadata`, and symlinks are recorded as
`Ignored` instead of followed.

## Tests

`crates/scan/tests/unit/` holds the tests. `corpus.rs` rebuilds the real path
list in `crates/scan/tests/fixtures/sample-tree.txt` (tab-separated kind, size and
path; no media) into a temporary tree of empty files, then asserts the release
counts, the role counts and the released-folder behaviour of the real sample.
