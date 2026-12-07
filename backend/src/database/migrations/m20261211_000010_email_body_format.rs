//! `body_format` on templates, campaigns and autoresponder emails: `plain`
//! (text only), `html` (HTML only) or `both` (multipart/alternative, the
//! previous behaviour and the default for existing rows). Content versions
//! record it too; NULL there means `both`.

use sea_orm_migration::prelude::*;

#[derive(DeriveIden)]
enum Template {
    Table,
}

#[derive(DeriveIden)]
enum Campaigns {
    Table,
}

#[derive(DeriveIden)]
enum AresEmails {
    Table,
}

#[derive(DeriveIden)]
enum ContentVersions {
    Table,
}

#[derive(DeriveIden)]
enum Col {
    BodyFormat,
}

fn tables() -> [DynIden; 3] {
    [
        Template::Table.into_iden(),
        Campaigns::Table.into_iden(),
        AresEmails::Table.into_iden(),
    ]
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for table in tables() {
            manager
                .alter_table(
                    Table::alter()
                        .table(table)
                        .add_column_if_not_exists(
                            ColumnDef::new(Col::BodyFormat)
                                .string_len(8)
                                .not_null()
                                .default("both"),
                        )
                        .to_owned(),
                )
                .await?;
        }
        manager
            .alter_table(
                Table::alter()
                    .table(ContentVersions::Table)
                    .add_column_if_not_exists(ColumnDef::new(Col::BodyFormat).string_len(8).null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for table in tables()
            .into_iter()
            .chain([ContentVersions::Table.into_iden()])
        {
            manager
                .alter_table(
                    Table::alter()
                        .table(table)
                        .drop_column(Col::BodyFormat)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[derive(DeriveMigrationName)]
pub struct Migration;
