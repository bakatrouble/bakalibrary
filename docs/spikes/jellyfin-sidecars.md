# Spike: Jellyfin sidecars through symlinks

Date: 2026-11-28

## Question

Does Jellyfin discover external `.ass`, `.mka` and `.dts` files that are
symlinks whose targets live in other folders, and does it read the planned
`<video stem>.<title>.<lang>[.<flags>].<ext>` names correctly (language,
flags, title)?

## Method

A throwaway Jellyfin 12.4.0 container on media host with `/mnt` mounted read-only
and a scratch library folder whose entries were symlinks into the existing
torrent tree. The library was created through the API, scanned, and the
resulting `MediaStreams` read from `GET /Items`. One VTT conversion and
`ffprobe` of the targets confirmed the bytes and the tags.

## Result

- Every symlink was found, with targets in three different release folders.
  The streams came back with `IsExternal: true` and the symlink path; codec,
  bitrate and channels came from the target. The subtitle endpoint returned
  the real dialogue, so the target is read at runtime.
- `Test Show S01E01.AniLibria.rus.forced.ass` became an ASS subtitle with
  language `rus`, title `AniLibria` and `IsForced: true`.
- `... AVO Гаврилов.rus.dts` (raw DTS, no tags) became audio with language
  `rus`, title `AVO Гаврилов`, 5.1 and 1536 kbit/s. Both values came from the
  file name.
- `... Amediateka.rus.mka` became audio with title `Amediateka (Studio Band)`
  from the stream tag. Renaming the symlink to `.eng.mka` still gave language
  `rus`: for external audio, embedded stream tags win and the file name only
  fills gaps. The parsed file record must keep the effective language and
  title, not assume them from the name.
- Flag words: `default` -> `IsDefault`; `forced` and `foreign` -> `IsForced`;
  `sdh`, `cc` and `hi` -> `IsHearingImpaired`. Cyrillic `надписи` is not a
  flag; it became the title, so signs/надписи/songs must be rewritten to
  `forced` and dropped from the title.
- `ru`, `rus` and `RUS` all normalise to `rus`, i.e. ISO 639-2/B, which
  matches the planned `rus`/`eng` values.
- Jellyfin associates a sidecar only when its file name starts with the video
  stem and it is in the same folder; it does not recurse. An unmatched name
  beside the episode and a file in a `RUS Subs/` subfolder were both ignored.
  The planned layout of linking each sidecar next to its target video under
  the target stem is therefore required.
- No duration check: a 5659 s DTS was listed against a 1425 s episode.
- Bootstrap caveat for the later media host end-to-end test: with no user, 12.4.0
  returns 404 on `POST /Startup/User`, and legacy `X-Emby-Token` auth is off
  by default. API-key auth through
  `Authorization: MediaBrowser Client=..., Device=..., DeviceId=..., Version=..., Token=...`
  works.

## Decision

The output naming scheme stands. The plan gains three constraints:

- the sidecar name is the only lever Jellyfin has for a subtitle, but an
  external audio track keeps its embedded language and title;
- flag words are limited to default, forced, foreign, sdh, cc and hi, so
  `signs`/`надписи`/`songs` are rewritten to `forced` and removed from the
  title;
- every sidecar is linked next to its video, because Jellyfin does not
  recurse.

The media host end-to-end check creates an API key or a user before it starts.
