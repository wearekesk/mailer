//! The thank-you and goodbye subjects of a list become `text`, like the
//! confirmation subject already is. They were `varchar(100)`, which refused a
//! subject that picks its language with Liquid (`{% case subscriber.locale %}`)
//! as an internal database error.
//!
//! `down` keeps `text`: rows may already hold subjects longer than 100
//! characters, and narrowing the column would fail or cut them.

use sea_orm_migration::prelude::*;

#[derive(DeriveIden)]
enum Lists {
    Table,
    ThankyouSubject,
    GoodbyeSubject,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Lists::Table)
                    .modify_column(ColumnDef::new(Lists::ThankyouSubject).text().null())
                    .modify_column(ColumnDef::new(Lists::GoodbyeSubject).text().null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

#[derive(DeriveMigrationName)]
pub struct Migration;
