# TMDB fixtures

No TMDB API token was available when the client was written, so these
payloads are shaped after TMDB's documented v3 responses (search, movie
details, movie images, tv details, tv images, tv external ids, season
details, season images, episode details, episode images) rather than captured
from the live API. The episode-images file documents the body `tmdb-rs` cannot
decode: TMDB answers with `stills`, while the crate's `Images` type has no
such field, which is why the client uses the episode's own `still`.

They keep the real ids of the sample titles: `Tremors` is movie 9362 and
`Hannibal` is show 40008, season 3, episode 1.

The ignored live tests in `tests/unit/tmdb_live.rs` read
`BAKALIBRARY__TMDB_TOKEN` and check that TMDB still answers the same searches
and details; run them by hand when a token exists and refresh these files from
that output then.

The fixtures drive `wiremock`; every image path is a placeholder, so the
tests only check the sizes the client asks the crate for, never a real file.
