//! `m20261128_000001_init`: the initial schema.
//!
//! Nine tables: `source_root`, `release`, `file`, `match`, `meta_record`,
//! `manifest`, `override`, `event` and `trash_item`. Every column is a
//! database-native SQLite type through SeaORM: `text` for strings, paths and
//! fixed-value enums, `integer` for ids, counts, inodes and byte sizes,
//! `double` for scores, `json_text` for payloads and `timestamp_with_timezone_text`
//! for instants.
//!
//! Foreign keys carry the lifecycle rules: a source root cascades to its
//! releases, a release cascades to its files, match and children, a deleted
//! video sets its sidecars' `video_id` to null, a deleted release leaves the
//! manifest and activity rows in place (with `release_id` null) for reconcile
//! and history, and a source root with trash items cannot be deleted.

use sea_orm_migration::prelude::*;

#[derive(DeriveIden)]
enum SourceRoot {
    Table,
    Id,
    Path,
    KindHint,
}

#[derive(DeriveIden)]
enum Release {
    Table,
    Id,
    RootId,
    RelPath,
    State,
    Parsed,
    LastScanAt,
}

#[derive(DeriveIden)]
enum File {
    Table,
    Id,
    ReleaseId,
    RelPath,
    Inode,
    Size,
    Mtime,
    Role,
    Parsed,
    VideoId,
    EpisodeKey,
    SidecarName,
}

#[derive(DeriveIden)]
enum Match {
    Table,
    ReleaseId,
    Provider,
    ProviderId,
    Kind,
    Season,
    EpisodeOffset,
    Score,
    Method,
    Candidates,
    DecidedAt,
}

#[derive(DeriveIden)]
enum MetaRecord {
    Table,
    Provider,
    ProviderId,
    Kind,
    Payload,
    FetchedAt,
    RefreshAfter,
}

#[derive(DeriveIden)]
enum Manifest {
    Table,
    Path,
    EntryKind,
    TargetOrHash,
    ReleaseId,
}

#[derive(DeriveIden)]
enum Override {
    Table,
    Id,
    Key,
    Payload,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Event {
    Table,
    Id,
    At,
    Kind,
    ReleaseId,
    Payload,
}

#[derive(DeriveIden)]
enum TrashItem {
    Table,
    Id,
    SourceRootId,
    OriginalRelPath,
    TrashPath,
    Size,
    FileCount,
    Reason,
    TrashedAt,
    PurgeAfter,
    State,
}

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m20261128_000001_init"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        create_source_roots(manager).await?;
        create_releases(manager).await?;
        create_files(manager).await?;
        create_matches(manager).await?;
        create_meta_records(manager).await?;
        create_manifest(manager).await?;
        create_overrides(manager).await?;
        create_events(manager).await?;
        create_trash_items(manager).await
    }
}

/// The configured source roots. The path is unique: one row per folder.
async fn create_source_roots(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(SourceRoot::Table)
                .col(
                    ColumnDef::new(SourceRoot::Id)
                        .big_integer()
                        .auto_increment()
                        .primary_key(),
                )
                .col(
                    ColumnDef::new(SourceRoot::Path)
                        .text()
                        .not_null()
                        .unique_key(),
                )
                .col(ColumnDef::new(SourceRoot::KindHint).text().not_null())
                .to_owned(),
        )
        .await
}

/// Releases, unique per root and relative path, with the state index the
/// dashboard and the queue read.
async fn create_releases(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(Release::Table)
                .col(
                    ColumnDef::new(Release::Id)
                        .big_integer()
                        .auto_increment()
                        .primary_key(),
                )
                .col(ColumnDef::new(Release::RootId).big_integer().not_null())
                .col(ColumnDef::new(Release::RelPath).text().not_null())
                .col(ColumnDef::new(Release::State).text().not_null())
                .col(ColumnDef::new(Release::Parsed).json().not_null())
                .col(
                    ColumnDef::new(Release::LastScanAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(Release::Table, Release::RootId)
                        .to(SourceRoot::Table, SourceRoot::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(Release::Table)
                .name("idx_release_root_rel_path")
                .col(Release::RootId)
                .col(Release::RelPath)
                .unique()
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(Release::Table)
                .name("idx_release_state")
                .col(Release::State)
                .to_owned(),
        )
        .await
}

/// Files, unique per release and relative path, with the inode/size index the
/// rename matcher uses and the video index the sidecar view reads.
async fn create_files(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(File::Table)
                .col(
                    ColumnDef::new(File::Id)
                        .big_integer()
                        .auto_increment()
                        .primary_key(),
                )
                .col(ColumnDef::new(File::ReleaseId).big_integer().not_null())
                .col(ColumnDef::new(File::RelPath).text().not_null())
                .col(ColumnDef::new(File::Inode).big_integer().not_null())
                .col(ColumnDef::new(File::Size).big_integer().not_null())
                .col(
                    ColumnDef::new(File::Mtime)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(ColumnDef::new(File::Role).text().not_null())
                .col(ColumnDef::new(File::Parsed).json().not_null())
                .col(ColumnDef::new(File::VideoId).big_integer())
                .col(ColumnDef::new(File::EpisodeKey).text())
                .col(ColumnDef::new(File::SidecarName).text())
                .foreign_key(
                    ForeignKey::create()
                        .from(File::Table, File::ReleaseId)
                        .to(Release::Table, Release::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(File::Table, File::VideoId)
                        .to(File::Table, File::Id)
                        .on_delete(ForeignKeyAction::SetNull),
                )
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(File::Table)
                .name("idx_file_release_rel_path")
                .col(File::ReleaseId)
                .col(File::RelPath)
                .unique()
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(File::Table)
                .name("idx_file_inode_size")
                .col(File::Inode)
                .col(File::Size)
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(File::Table)
                .name("idx_file_video")
                .col(File::VideoId)
                .to_owned(),
        )
        .await
}

/// One accepted match per release.
async fn create_matches(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(Match::Table)
                .col(
                    ColumnDef::new(Match::ReleaseId)
                        .big_integer()
                        .not_null()
                        .primary_key(),
                )
                .col(ColumnDef::new(Match::Provider).text().not_null())
                .col(ColumnDef::new(Match::ProviderId).text().not_null())
                .col(ColumnDef::new(Match::Kind).text().not_null())
                .col(ColumnDef::new(Match::Season).integer())
                .col(
                    ColumnDef::new(Match::EpisodeOffset)
                        .integer()
                        .not_null()
                        .default(0),
                )
                .col(ColumnDef::new(Match::Score).double())
                .col(ColumnDef::new(Match::Method).text().not_null())
                .col(ColumnDef::new(Match::Candidates).json().not_null())
                .col(
                    ColumnDef::new(Match::DecidedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(Match::Table, Match::ReleaseId)
                        .to(Release::Table, Release::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        )
        .await
}

/// Cached provider payloads, keyed by provider, id and kind, with the refresh
/// index the metadata timer scans.
async fn create_meta_records(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(MetaRecord::Table)
                .col(ColumnDef::new(MetaRecord::Provider).text().not_null())
                .col(ColumnDef::new(MetaRecord::ProviderId).text().not_null())
                .col(ColumnDef::new(MetaRecord::Kind).text().not_null())
                .primary_key(
                    Index::create()
                        .col(MetaRecord::Provider)
                        .col(MetaRecord::ProviderId)
                        .col(MetaRecord::Kind),
                )
                .col(ColumnDef::new(MetaRecord::Payload).json().not_null())
                .col(
                    ColumnDef::new(MetaRecord::FetchedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(MetaRecord::RefreshAfter)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(MetaRecord::Table)
                .name("idx_meta_record_refresh_after")
                .col(MetaRecord::RefreshAfter)
                .to_owned(),
        )
        .await
}

/// The output manifest, keyed by path.
async fn create_manifest(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(Manifest::Table)
                .col(
                    ColumnDef::new(Manifest::Path)
                        .text()
                        .not_null()
                        .primary_key(),
                )
                .col(ColumnDef::new(Manifest::EntryKind).text().not_null())
                .col(ColumnDef::new(Manifest::TargetOrHash).text())
                .col(ColumnDef::new(Manifest::ReleaseId).big_integer())
                .foreign_key(
                    ForeignKey::create()
                        .from(Manifest::Table, Manifest::ReleaseId)
                        .to(Release::Table, Release::Id)
                        .on_delete(ForeignKeyAction::SetNull),
                )
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(Manifest::Table)
                .name("idx_manifest_release")
                .col(Manifest::ReleaseId)
                .to_owned(),
        )
        .await
}

/// User overrides, unique by key.
async fn create_overrides(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(Override::Table)
                .col(
                    ColumnDef::new(Override::Id)
                        .big_integer()
                        .auto_increment()
                        .primary_key(),
                )
                .col(ColumnDef::new(Override::Key).text().not_null().unique_key())
                .col(ColumnDef::new(Override::Payload).json().not_null())
                .col(
                    ColumnDef::new(Override::UpdatedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .to_owned(),
        )
        .await
}

/// Activity history, with the time and release indexes the Activity page
/// filters on.
async fn create_events(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(Event::Table)
                .col(
                    ColumnDef::new(Event::Id)
                        .big_integer()
                        .auto_increment()
                        .primary_key(),
                )
                .col(
                    ColumnDef::new(Event::At)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(ColumnDef::new(Event::Kind).text().not_null())
                .col(ColumnDef::new(Event::ReleaseId).big_integer())
                .col(ColumnDef::new(Event::Payload).json().not_null())
                .foreign_key(
                    ForeignKey::create()
                        .from(Event::Table, Event::ReleaseId)
                        .to(Release::Table, Release::Id)
                        .on_delete(ForeignKeyAction::SetNull),
                )
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(Event::Table)
                .name("idx_event_at")
                .col(Event::At)
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(Event::Table)
                .name("idx_event_release")
                .col(Event::ReleaseId)
                .to_owned(),
        )
        .await
}

/// Trash items, with the state and purge-date indexes the trash page and the
/// sweeper read.
async fn create_trash_items(manager: &SchemaManager<'_>) -> Result<(), DbErr> {
    manager
        .create_table(
            Table::create()
                .table(TrashItem::Table)
                .col(
                    ColumnDef::new(TrashItem::Id)
                        .big_integer()
                        .auto_increment()
                        .primary_key(),
                )
                .col(
                    ColumnDef::new(TrashItem::SourceRootId)
                        .big_integer()
                        .not_null(),
                )
                .col(ColumnDef::new(TrashItem::OriginalRelPath).text().not_null())
                .col(ColumnDef::new(TrashItem::TrashPath).text().not_null())
                .col(ColumnDef::new(TrashItem::Size).big_integer().not_null())
                .col(
                    ColumnDef::new(TrashItem::FileCount)
                        .big_integer()
                        .not_null(),
                )
                .col(ColumnDef::new(TrashItem::Reason).text().not_null())
                .col(
                    ColumnDef::new(TrashItem::TrashedAt)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(
                    ColumnDef::new(TrashItem::PurgeAfter)
                        .timestamp_with_time_zone()
                        .not_null(),
                )
                .col(ColumnDef::new(TrashItem::State).text().not_null())
                .foreign_key(
                    ForeignKey::create()
                        .from(TrashItem::Table, TrashItem::SourceRootId)
                        .to(SourceRoot::Table, SourceRoot::Id)
                        .on_delete(ForeignKeyAction::Restrict),
                )
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(TrashItem::Table)
                .name("idx_trash_item_state")
                .col(TrashItem::State)
                .to_owned(),
        )
        .await?;
    manager
        .create_index(
            Index::create()
                .table(TrashItem::Table)
                .name("idx_trash_item_purge_after")
                .col(TrashItem::PurgeAfter)
                .to_owned(),
        )
        .await
}
