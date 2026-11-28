//! Regenerate `schema/anilist.graphql` from a live AniList introspection.
//!
//! The SDL is committed and this binary is behind the `schema-gen` feature,
//! so a normal build never touches the network. Run it deliberately:
//!
//! ```text
//! cargo run -p bakalibrary-providers --features schema-gen --bin schema-gen
//! ```
//!
//! It spends one AniList request from the rate budget. Review the diff and
//! commit it with the code that needs the change (spike: anilist-client).

use std::path::PathBuf;

use bakalibrary_providers::http::{HttpClientFactory, HttpSettings, Provider};
use cynic::QueryBuilder;
use cynic_introspection::IntrospectionQuery;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let factory = HttpClientFactory::new(HttpSettings::default())?;
    let client = factory.client(Provider::Anilist)?;
    let operation = IntrospectionQuery::build(());
    let response = client
        .post("https://graphql.anilist.co")
        .json(&operation)
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("AniList introspection answered HTTP {status}").into());
    }

    let body: cynic::GraphQlResponse<IntrospectionQuery> = response.json().await?;
    if let Some(errors) = body.errors {
        return Err(format!("AniList introspection errors: {errors:?}").into());
    }
    let data = body.data.ok_or("AniList introspection returned no data")?;
    let sdl = data.into_schema()?.to_sdl();

    let path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schema/anilist.graphql"
    ));
    std::fs::write(&path, &sdl)?;
    eprintln!("wrote {} bytes to {}", sdl.len(), path.display());
    Ok(())
}
