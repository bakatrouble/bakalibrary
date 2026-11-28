//! Versioned SQL migrations, run at startup.
//!
//! [`Migrator::up`] applies every pending migration in order; SeaORM tracks
//! them in `seaql_migrations`, so restarts are no-ops. One migration per
//! file, named `m<date>_<seq>_<name>.rs` after its `MigrationName`, in the
//! order listed in [`Migrator::migrations`]. A migration file is exempt from
//! the 400-line cap. Never edit a migration that has run: add a new file.

mod m20261128_000001_init;

use sea_orm_migration::prelude::*;

/// The migration set.
pub(crate) struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(m20261128_000001_init::Migration)]
    }
}
