//! Row fixtures: seed a record, load it back, delete it.

use sea_orm::EntityTrait;

use crate::error::StoreError;
use crate::records::event::EventRecord;
use crate::records::file::FileRecord;
use crate::records::manifest::ManifestEntry;
use crate::records::match_record::MatchRecord;
use crate::records::meta_record::MetaRecord;
use crate::records::override_record::OverrideRecord;
use crate::records::release::ReleaseRecord;
use crate::records::source_root::SourceRootRecord;
use crate::records::trash_item::TrashItemRecord;
use crate::sql::entities;
use crate::store::Store;

/// Insert a source root.
///
/// # Errors
///
/// A constraint or database failure.
pub async fn seed_source_root(store: &Store, record: &SourceRootRecord) -> Result<(), StoreError> {
    let _ = entities::source_root::Entity::insert(entities::source_root::ActiveModel::from(
        entities::source_root::Model::from_record(record),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Insert a release.
///
/// # Errors
///
/// A constraint or database failure (a missing root fails the foreign key).
pub async fn seed_release(store: &Store, record: &ReleaseRecord) -> Result<(), StoreError> {
    let _ = entities::release::Entity::insert(entities::release::ActiveModel::from(
        entities::release::Model::from_record(record),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Insert a file.
///
/// # Errors
///
/// A constraint or database failure (a missing release or video fails the
/// foreign key).
pub async fn seed_file(store: &Store, record: &FileRecord) -> Result<(), StoreError> {
    let _ = entities::file::Entity::insert(entities::file::ActiveModel::from(
        entities::file::Model::from_record(record),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Insert a match.
///
/// # Errors
///
/// A constraint or database failure.
pub async fn seed_match(store: &Store, record: &MatchRecord) -> Result<(), StoreError> {
    let _ = entities::match_record::Entity::insert(entities::match_record::ActiveModel::from(
        entities::match_record::Model::from_record(record),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Insert a cached provider record.
///
/// # Errors
///
/// A constraint or database failure.
pub async fn seed_meta_record(store: &Store, record: &MetaRecord) -> Result<(), StoreError> {
    let _ = entities::meta_record::Entity::insert(entities::meta_record::ActiveModel::from(
        entities::meta_record::Model::from_record(record),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Insert a manifest entry.
///
/// # Errors
///
/// A constraint or database failure.
pub async fn seed_manifest_entry(store: &Store, entry: &ManifestEntry) -> Result<(), StoreError> {
    let _ = entities::manifest::Entity::insert(entities::manifest::ActiveModel::from(
        entities::manifest::Model::from_record(entry),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Insert an override.
///
/// # Errors
///
/// A constraint or database failure.
pub async fn seed_override(store: &Store, record: &OverrideRecord) -> Result<(), StoreError> {
    let _ =
        entities::override_record::Entity::insert(entities::override_record::ActiveModel::from(
            entities::override_record::Model::from_record(record),
        ))
        .exec(store.sql.db())
        .await?;
    Ok(())
}

/// Insert an event.
///
/// # Errors
///
/// A constraint or database failure.
pub async fn seed_event(store: &Store, record: &EventRecord) -> Result<(), StoreError> {
    let _ = entities::event::Entity::insert(entities::event::ActiveModel::from(
        entities::event::Model::from_record(record),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Insert a trash item.
///
/// # Errors
///
/// A constraint or database failure.
pub async fn seed_trash_item(store: &Store, record: &TrashItemRecord) -> Result<(), StoreError> {
    let _ = entities::trash_item::Entity::insert(entities::trash_item::ActiveModel::from(
        entities::trash_item::Model::from_record(record),
    ))
    .exec(store.sql.db())
    .await?;
    Ok(())
}

/// Load a source root by id.
///
/// # Errors
///
/// The query fails.
pub async fn load_source_root(
    store: &Store,
    id: i64,
) -> Result<Option<SourceRootRecord>, StoreError> {
    Ok(entities::source_root::Entity::find_by_id(id)
        .one(store.sql.db())
        .await?
        .map(entities::source_root::Model::into_record))
}

/// Load a release by id.
///
/// # Errors
///
/// The query fails.
pub async fn load_release(store: &Store, id: i64) -> Result<Option<ReleaseRecord>, StoreError> {
    Ok(entities::release::Entity::find_by_id(id)
        .one(store.sql.db())
        .await?
        .map(entities::release::Model::into_record))
}

/// Load a file by id.
///
/// # Errors
///
/// The query fails.
pub async fn load_file(store: &Store, id: i64) -> Result<Option<FileRecord>, StoreError> {
    Ok(entities::file::Entity::find_by_id(id)
        .one(store.sql.db())
        .await?
        .map(entities::file::Model::into_record))
}

/// Load a release's match.
///
/// # Errors
///
/// The query fails.
pub async fn load_match(store: &Store, release_id: i64) -> Result<Option<MatchRecord>, StoreError> {
    Ok(entities::match_record::Entity::find_by_id(release_id)
        .one(store.sql.db())
        .await?
        .map(entities::match_record::Model::into_record))
}

/// Load a cached provider record.
///
/// # Errors
///
/// The query fails.
pub async fn load_meta_record(
    store: &Store,
    provider: &str,
    provider_id: &str,
    kind: bakalibrary_schema::MediaKind,
) -> Result<Option<MetaRecord>, StoreError> {
    Ok(entities::meta_record::Entity::find_by_id((
        provider.to_owned(),
        provider_id.to_owned(),
        kind,
    ))
    .one(store.sql.db())
    .await?
    .map(entities::meta_record::Model::into_record))
}

/// Load a manifest entry by path.
///
/// # Errors
///
/// The query fails.
pub async fn load_manifest_entry(
    store: &Store,
    path: &str,
) -> Result<Option<ManifestEntry>, StoreError> {
    Ok(entities::manifest::Entity::find_by_id(path.to_owned())
        .one(store.sql.db())
        .await?
        .map(entities::manifest::Model::into_record))
}

/// Load an override by id.
///
/// # Errors
///
/// The query fails.
pub async fn load_override(store: &Store, id: i64) -> Result<Option<OverrideRecord>, StoreError> {
    Ok(entities::override_record::Entity::find_by_id(id)
        .one(store.sql.db())
        .await?
        .map(entities::override_record::Model::into_record))
}

/// Load an event by id.
///
/// # Errors
///
/// The query fails.
pub async fn load_event(store: &Store, id: i64) -> Result<Option<EventRecord>, StoreError> {
    Ok(entities::event::Entity::find_by_id(id)
        .one(store.sql.db())
        .await?
        .map(entities::event::Model::into_record))
}

/// Load a trash item by id.
///
/// # Errors
///
/// The query fails.
pub async fn load_trash_item(
    store: &Store,
    id: i64,
) -> Result<Option<TrashItemRecord>, StoreError> {
    Ok(entities::trash_item::Entity::find_by_id(id)
        .one(store.sql.db())
        .await?
        .map(entities::trash_item::Model::into_record))
}

/// Delete a source root (and, by cascade, its releases).
///
/// # Errors
///
/// A constraint or database failure.
pub async fn delete_source_root(store: &Store, id: i64) -> Result<(), StoreError> {
    let _ = entities::source_root::Entity::delete_by_id(id)
        .exec(store.sql.db())
        .await?;
    Ok(())
}

/// Delete a release (and, by cascade, its files and match).
///
/// # Errors
///
/// A constraint or database failure.
pub async fn delete_release(store: &Store, id: i64) -> Result<(), StoreError> {
    let _ = entities::release::Entity::delete_by_id(id)
        .exec(store.sql.db())
        .await?;
    Ok(())
}

/// Delete a file (a video delete sets its sidecars' `video_id` to null).
///
/// # Errors
///
/// A constraint or database failure.
pub async fn delete_file(store: &Store, id: i64) -> Result<(), StoreError> {
    let _ = entities::file::Entity::delete_by_id(id)
        .exec(store.sql.db())
        .await?;
    Ok(())
}
