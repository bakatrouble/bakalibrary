//! AniList entries and crosswalks for the season and episode tests.
//!
//! The entries are built as the JSON an AniList `Media` query returns, then
//! decoded through the providers crate, so the tests exercise the same shape
//! the client caches. A [`Source`] answers the resolver's [`MediaSource`]
//! trait from a map of those entries.

use std::collections::HashMap;

use async_trait::async_trait;
use bakalibrary_matcher::MatcherError;
use bakalibrary_matcher::season::MediaSource;
use bakalibrary_providers::anilist::Media;
use bakalibrary_providers::crosswalk::Crosswalk;
use serde_json::{Value, json};

/// One relation edge: relation type, node id, node format, node episodes and
/// the node's season year.
pub type Edge = (&'static str, i32, &'static str, Option<i32>, Option<i32>);

/// An AniList entry with its relations, in the provider's JSON shape.
pub fn entry(id: i32, format: &str, episodes: Option<i32>, relations: &[Edge]) -> Value {
    let edges: Vec<Value> = relations
        .iter()
        .map(|(relation, node, node_format, node_episodes, year)| {
            json!({
                "relationType": relation,
                "node": {
                    "id": node,
                    "title": null,
                    "format": node_format,
                    "episodes": node_episodes,
                    "seasonYear": year,
                    "status": "FINISHED",
                },
            })
        })
        .collect();
    json!({
        "id": id,
        "idMal": null,
        "title": { "romaji": format!("Entry {id}"), "english": null, "native": null },
        "synonyms": [],
        "format": format,
        "episodes": episodes,
        "seasonYear": 2020,
        "status": "FINISHED",
        "startDate": { "year": 2020, "month": null, "day": null },
        "description": null,
        "genres": null,
        "averageScore": null,
        "studios": null,
        "coverImage": { "extraLarge": null, "large": null, "color": null },
        "bannerImage": null,
        "relations": { "edges": edges },
    })
}

/// A TV entry with no relations.
pub fn tv(id: i32, episodes: Option<i32>) -> Value {
    entry(id, "TV", episodes, &[])
}

/// A TV entry with one sequel edge.
pub fn tv_with_sequel(id: i32, episodes: i32, sequel: i32) -> Value {
    entry(
        id,
        "TV",
        Some(episodes),
        &[("SEQUEL", sequel, "TV", Some(episodes), Some(2021))],
    )
}

/// The same entry with AniList's `RELEASING` status.
pub fn releasing(mut value: Value) -> Value {
    value["status"] = json!("RELEASING");
    value
}

/// A TV entry between its neighbours in a chain, with both edges.
pub fn linked(id: i32, episodes: i32, prequel: Option<i32>, sequel: Option<i32>) -> Value {
    let mut relations: Vec<Edge> = Vec::new();
    if let Some(prequel) = prequel {
        relations.push(("PREQUEL", prequel, "TV", Some(episodes), Some(2019)));
    }
    if let Some(sequel) = sequel {
        relations.push(("SEQUEL", sequel, "TV", Some(episodes), Some(2021)));
    }
    entry(id, "TV", Some(episodes), &relations)
}

/// The entries a [`Source`] answers with.
#[derive(Default)]
pub struct Source {
    entries: HashMap<i32, Value>,
}

/// The recorded chain: Kaguya-sama S1/S2 and its OVA, Wolf's Rain and its OVA.
///
/// The JSON is what the AniList `Media` query returned, with every field the
/// client asks for, so the resolver sees the provider's real relation shapes.
pub fn recorded() -> Source {
    let entries: Vec<Value> = serde_json::from_str(include_str!("../fixtures/anilist-chain.json"))
        .expect("the recorded chain decodes");
    Source::new(entries)
}

impl Source {
    /// The raw JSON of one entry, for a test that decodes it.
    pub fn entry(&self, id: i32) -> Value {
        self.entries[&id].clone()
    }

    /// A source holding the given entries.
    pub fn new(entries: Vec<Value>) -> Self {
        let entries = entries
            .into_iter()
            .filter_map(|value| {
                let id = value.get("id")?.as_i64()?;
                Some((i32::try_from(id).ok()?, value))
            })
            .collect();
        Self { entries }
    }
}

#[async_trait]
impl MediaSource for Source {
    async fn media(&self, id: i32) -> Result<Option<Media>, MatcherError> {
        let Some(value) = self.entries.get(&id) else {
            return Ok(None);
        };
        serde_json::from_value(value.clone())
            .map(Some)
            .map_err(MatcherError::source)
    }
}

/// A decoded entry, for a test that needs the provider type.
pub fn media(value: Value) -> Media {
    serde_json::from_value(value).expect("the entry decodes")
}

/// A crosswalk from `(anilist id, tmdb tv id, tmdb season)` rows.
pub fn crosswalk(rows: &[(i32, u64, Option<u32>)]) -> Crosswalk {
    let entries: Vec<Value> = rows
        .iter()
        .map(|(anilist, show, season)| {
            let season = season.map_or(Value::Null, |season| json!({ "tmdb": season }));
            json!({
                "anilist_id": anilist,
                "themoviedb_id": { "tv": show },
                "season": season,
            })
        })
        .collect();
    let body = serde_json::to_vec(&entries).expect("the crosswalk fixture writes");
    Crosswalk::from_json(&body).expect("the crosswalk fixture decodes")
}
