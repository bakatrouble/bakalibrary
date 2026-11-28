# Spike: Fallback fonts

Date: 2026-11-28

## Question

Does Jellyfin's fallback-font folder work when it holds symlinks to font
files, does the web player render an external `.ass` whose font is not
embedded, and how much does the client download (all fonts or only the
referenced ones)? The answer sets the `fonts.only_referenced` default.

## Method

A throwaway Jellyfin 12.4.0 container, a scratch library over a sample MKV
with no attachments and an external Russian `.ass` that uses Century and
Lucida Sans. Fifty sample `.ttf` files from five releases were symlinked
into the fallback folder. Playwright drove headless Chromium, logged every
`/FallbackFont` request and took screenshots. The run was repeated with a
two-font folder and with `EnableFallbackFont=false`. The relevant jellyfin-web
and libass-wasm source was read.

## Result

- Symlinked `.ttf` files are served unchanged (`sha256` matches), and the
  subtitle renders in the fallback font. With `EnableFallbackFont=false` the
  same line draws in the default sans font, with zero font requests.
- The web client downloads the entire folder when the ASS renderer starts,
  not only the referenced fonts: 1 list request plus 50 file requests,
  9.26 MiB in about 190 ms. The `.ass` references two families. A folder
  holding only those two fonts cost 0.47 MiB and rendered the same.
- Font responses carry no `Cache-Control` and no `ETag`, so every fresh
  session re-downloads them. The cost lands at subtitle start, not while
  browsing.
- `only_referenced` keeps 36 of the 50 sample files (7.58 MiB). Identical
  fonts linked under two names are downloaded twice, so hash dedupe matters:
  with dedupe the referenced set is 22 unique files (5.01 MiB), and even the
  unfiltered set drops from 9.26 to 6.30 MiB.
- The link file name does not affect matching: libass resolves by the family
  name inside the font (the client lowercases it and strips a leading `@`),
  and the two-font test used the planned `<family>-<style>-<hash8>` names.
- `GET /FallbackFont/Fonts` ignores `EnableFallbackFont` and still lists the
  folder; the web client gates on the flag. Both the flag and the path must
  be set.
- jellyfin-web passes every entry of the list to libass-wasm, whose worker
  preloads all of them; its per-family filtering is never used because
  jellyfin-web does not pass the family map.

## Decision

Set `fonts.only_referenced = true` by default and keep the content-hash
dedupe. Set both `EnableFallbackFont` and `FallbackFontPath` in the Jellyfin
setup. Warn in the log and on the Dashboard when the fallback folder exceeds
a size threshold (100 MiB is a reasonable first value), since the whole
folder is re-downloaded per playback.

The spike also confirms that the planned link naming is safe and that the
`only_referenced` filter must read `Style:` lines and `\fn` tags.
