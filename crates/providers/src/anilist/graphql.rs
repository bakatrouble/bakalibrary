//! The two AniList documents, typed with `cynic` against the committed SDL.
//!
//!
//! The schema lives at `crates/providers/schema/anilist.graphql` and is
//! regenerated only by the `schema-gen` binary, never by `build.rs` (that
//! would spend AniList rate budget on every clean build).
//!
//! The fragments decode the provider response. They are not serialised back:
//! the metadata cache keeps the raw `Media` JSON object, so a cached record
//! is exactly what AniList returned (PLAN section 6).

pub mod schema {
    cynic::use_schema!("schema/anilist.graphql");
}

/// Scalars, enums and fragments used by [`super::AnilistClient`].
///
/// `use_schema!` only emits marker structs for enums, so every enum the
/// documents touch is declared here with `cynic::Enum`. Each one keeps a
/// fallback variant: a new AniList value must not fail a whole response.
/// Every fragment whose Rust name differs from the GraphQL type needs
/// `graphql_type`; the root fields need their capitalised names.
#[cynic::schema_for_derives(file = "schema/anilist.graphql", module = "schema")]
pub mod fragments {
    use super::schema;
    /// `MediaType`: the search is always limited to anime.
    #[derive(cynic::Enum, Clone, Copy, Debug, PartialEq, Eq)]
    #[cynic(graphql_type = "MediaType", non_exhaustive)]
    pub enum MediaType {
        Anime,
        Manga,
        #[cynic(fallback)]
        Unrecognized,
    }

    /// The format of an entry or a related entry.
    #[derive(cynic::Enum, Clone, Copy, Debug, PartialEq, Eq)]
    #[cynic(graphql_type = "MediaFormat", non_exhaustive)]
    pub enum MediaFormat {
        Tv,
        TvShort,
        Movie,
        Special,
        Ova,
        Ona,
        Music,
        #[cynic(fallback)]
        Unrecognized,
    }

    /// Airing state; it decides how soon the metadata cache expires.
    #[derive(cynic::Enum, Clone, Copy, Debug, PartialEq, Eq)]
    #[cynic(graphql_type = "MediaStatus", non_exhaustive)]
    pub enum MediaStatus {
        Finished,
        Releasing,
        NotYetReleased,
        Cancelled,
        Hiatus,
        #[cynic(fallback)]
        Unrecognized,
    }

    /// How two entries relate; the matcher walks `Sequel` for season hints.
    #[derive(cynic::Enum, Clone, Copy, Debug, PartialEq, Eq)]
    #[cynic(graphql_type = "MediaRelation", non_exhaustive)]
    pub enum MediaRelation {
        Adaptation,
        Prequel,
        Sequel,
        Parent,
        SideStory,
        Character,
        Summary,
        Alternative,
        SpinOff,
        Other,
        #[cynic(fallback)]
        Unrecognized,
    }

    /// Variables of the `Page` search.
    #[derive(cynic::QueryVariables, Debug)]
    pub struct SearchVariables {
        /// The normalised release title.
        pub search: Option<String>,
        /// One-based page number.
        pub page: Option<i32>,
        /// Entries per page.
        pub per_page: Option<i32>,
        /// The schema argument is called `type`, a Rust keyword.
        #[cynic(rename = "type")]
        pub media_type: Option<MediaType>,
    }

    /// `Page(media(...))`, the search document.
    #[derive(cynic::QueryFragment, Debug)]
    #[cynic(graphql_type = "Query", variables = "SearchVariables")]
    pub struct SearchQuery {
        #[cynic(rename = "Page")]
        #[arguments(page: $page, perPage: $per_page)]
        pub page: Option<SearchPage>,
    }

    /// The one page of search hits.
    #[derive(cynic::QueryFragment, Debug)]
    #[cynic(graphql_type = "Page", variables = "SearchVariables")]
    pub struct SearchPage {
        #[arguments(search: $search, type: $media_type)]
        pub media: Option<Vec<Option<SearchHit>>>,
    }

    /// One search hit: the titles to score against, plus what the score
    /// adjustments need.
    #[derive(cynic::QueryFragment, Debug)]
    #[cynic(graphql_type = "Media")]
    pub struct SearchHit {
        pub id: i32,
        pub title: Option<MediaTitle>,
        pub synonyms: Option<Vec<Option<String>>>,
        pub format: Option<MediaFormat>,
        pub episodes: Option<i32>,
        pub season_year: Option<i32>,
        pub status: Option<MediaStatus>,
        pub cover_image: Option<MediaCoverImage>,
        pub banner_image: Option<String>,
    }

    /// Variables of the `Media` document.
    #[derive(cynic::QueryVariables, Debug)]
    pub struct MediaVariables {
        /// The AniList id.
        pub id: Option<i32>,
    }

    /// `Media(id: ...)` with its relation edges.
    #[derive(cynic::QueryFragment, Debug)]
    #[cynic(graphql_type = "Query", variables = "MediaVariables")]
    pub struct MediaQuery {
        #[cynic(rename = "Media")]
        #[arguments(id: $id)]
        pub media: Option<Media>,
    }

    /// One entry with everything the matcher and layout need.
    ///
    /// `description` is AniList's markdown, which still carries the `<br>` and
    /// `<i>` tags its editors write; the layout flattens it for the NFO.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct Media {
        pub id: i32,
        pub id_mal: Option<i32>,
        pub title: Option<MediaTitle>,
        pub synonyms: Option<Vec<Option<String>>>,
        pub format: Option<MediaFormat>,
        pub episodes: Option<i32>,
        pub season_year: Option<i32>,
        pub status: Option<MediaStatus>,
        pub start_date: Option<FuzzyDate>,
        pub description: Option<String>,
        pub genres: Option<Vec<Option<String>>>,
        pub average_score: Option<i32>,
        #[arguments(isMain: true)]
        pub studios: Option<StudioConnection>,
        pub cover_image: Option<MediaCoverImage>,
        pub banner_image: Option<String>,
        pub relations: Option<MediaConnection>,
    }

    /// The main studios of an entry.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct StudioConnection {
        pub nodes: Option<Vec<Option<Studio>>>,
    }

    /// One animation studio.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct Studio {
        pub name: String,
    }

    /// The three AniList title variants.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct MediaTitle {
        pub romaji: Option<String>,
        pub english: Option<String>,
        pub native: Option<String>,
    }

    /// Artwork URLs and the cover's dominant colour.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct MediaCoverImage {
        pub extra_large: Option<String>,
        pub large: Option<String>,
        pub color: Option<String>,
    }

    /// AniList's partial date; any component may be missing.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct FuzzyDate {
        pub year: Option<i32>,
        pub month: Option<i32>,
        pub day: Option<i32>,
    }

    /// The relation connection of an entry.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct MediaConnection {
        pub edges: Option<Vec<Option<MediaEdge>>>,
    }

    /// One relation edge.
    #[derive(cynic::QueryFragment, Debug)]
    pub struct MediaEdge {
        pub relation_type: Option<MediaRelation>,
        pub node: Option<RelationMedia>,
    }

    /// The node of a relation edge: enough to walk the sequel chain.
    #[derive(cynic::QueryFragment, Debug)]
    #[cynic(graphql_type = "Media")]
    pub struct RelationMedia {
        pub id: i32,
        pub title: Option<MediaTitle>,
        pub format: Option<MediaFormat>,
        pub episodes: Option<i32>,
        pub season_year: Option<i32>,
        pub status: Option<MediaStatus>,
    }
}
