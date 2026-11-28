//! Turn matched releases into the desired output tree: folder and file names,
//! NFO documents, artwork and the fallback-font folder (PLAN section 5.6,
//! fonts in section 5.12).
//!
//! The crate is a pure stage: it reads no file, calls no provider and touches
//! no disk; the engine hands it decoded provider payloads, the scanned
//! release, the sidecar association and the episode map, and gets back
//! [`DesiredEntry`](bakalibrary_schema::DesiredEntry) values relative to the
//! output root. The sync stage diffs those against the manifest and writes
//! them (section 5.7). The one exception is [`fonts`]: the family name and
//! content hash of a font file exist only in its bytes, so that module reads
//! the release's font and `.ass`/`.ssa` files.
//!
//! * [`naming`] fixes the four library folders, the `[tmdbid-N]` and
//!   `[anilistid-N]` tags, `Season 02` and the episode and film stems.
//! * [`titles`] applies `naming.anime_title`, `naming.anime_alt_title` and
//!   `naming.tmdb_title`: the display title, the `<originaltitle>` and the
//!   extra titles that become `<tag>`s.
//! * [`nfo`] writes the documents Jellyfin reads, including every tracker
//!   `<uniqueid>` and the always-present `<premiered>`/`<aired>`.
//! * [`artwork`] picks the AniList poster and banner and the TMDB poster,
//!   backdrop, season poster and episode still.
//! * [`item`] builds a film or a show from provider payloads; [`tree`] adds
//!   the release's videos, its sidecars and its extras.
//! * [`fonts`] gathers fonts into one Jellyfin fallback folder, named by
//!   family, style and content hash.
//!
//! ```
//! use bakalibrary_layout::titles::{Naming, TmdbTitle};
//!
//! let naming = Naming {
//!     tmdb_title: TmdbTitle::Original,
//!     ..Naming::default()
//! };
//! let titles = bakalibrary_layout::titles::Titles::tmdb(naming, "Tremors", "Tremors");
//! assert_eq!(titles.title, "Tremors");
//! assert_eq!(titles.original, None);
//! ```

pub mod artwork;
pub mod fonts;
pub mod item;
pub mod media;
pub mod naming;
pub mod nfo;
pub mod text;
pub mod titles;
pub mod tree;

mod error;

pub use error::LayoutError;
pub use fonts::{FontFolder, FontIssue, FontLink, FontScan};
pub use item::{Episode, Movie, Season, Show};
pub use naming::{FolderTag, Library};
pub use titles::{AnimeAltTitle, AnimeTitle, Naming, Titles, TmdbTitle};
pub use tree::{DesiredTree, ReleaseFiles};
