//! `rules.form`: the form a `form_submitted` rule is limited to (NULL for
//! every form of the brand, and for every other trigger).

use sea_orm_migration::prelude::*;

#[derive(DeriveIden)]
enum Rules {
    Table,
    Form,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Rules::Table)
                    .add_column_if_not_exists(ColumnDef::new(Rules::Form).integer().null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Rules::Table)
                    .drop_column(Rules::Form)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveMigrationName)]
pub struct Migration;
