//! Version history of email content (campaigns, templates, autoresponder
//! emails) for the editor's `versionHistory` provider.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum ContentVersions {
    Table,
    Id,
    OwnerKind,
    OwnerId,
    BrandId,
    CreatedAt,
    CreatedBy,
    IsAutomatic,
    Label,
    TemplateJson,
    Html,
    PlainText,
    Subject,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(ContentVersions::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(ContentVersions::Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    // `campaign` | `template` | `ares_email`.
                    .col(
                        ColumnDef::new(ContentVersions::OwnerKind)
                            .string_len(16)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(ContentVersions::OwnerId)
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(ContentVersions::BrandId)
                            .integer()
                            .not_null(),
                    )
                    // Unix seconds.
                    .col(
                        ColumnDef::new(ContentVersions::CreatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    // `login.id`; null for system writes.
                    .col(ColumnDef::new(ContentVersions::CreatedBy).integer().null())
                    // Recorded by a content save (true) or asked for (false).
                    .col(
                        ColumnDef::new(ContentVersions::IsAutomatic)
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(ContentVersions::Label)
                            .string_len(200)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(ContentVersions::TemplateJson)
                            .json_binary()
                            .null(),
                    )
                    .col(ColumnDef::new(ContentVersions::Html).text().null())
                    .col(ColumnDef::new(ContentVersions::PlainText).text().null())
                    .col(ColumnDef::new(ContentVersions::Subject).text().null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_content_versions_owner")
                    .table(ContentVersions::Table)
                    .col(ContentVersions::OwnerKind)
                    .col(ContentVersions::OwnerId)
                    .col(ContentVersions::CreatedAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(ContentVersions::Table).to_owned())
            .await
    }
}
