//! Brand media library (images uploaded through the email editor).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum MediaAssets {
    Table,
    Id,
    App,
    StoredName,
    Filename,
    MimeType,
    Size,
    Width,
    Height,
    Alt,
    CreatedAt,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(MediaAssets::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(MediaAssets::Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(MediaAssets::App).integer().not_null())
                    // Random file name on disk under `<UPLOADS_DIR>/media/`.
                    .col(
                        ColumnDef::new(MediaAssets::StoredName)
                            .string_len(128)
                            .not_null(),
                    )
                    // Original (sanitized) upload name, for display.
                    .col(
                        ColumnDef::new(MediaAssets::Filename)
                            .string_len(255)
                            .not_null(),
                    )
                    .col(ColumnDef::new(MediaAssets::MimeType).string_len(100).null())
                    .col(ColumnDef::new(MediaAssets::Size).integer().null())
                    .col(ColumnDef::new(MediaAssets::Width).integer().null())
                    .col(ColumnDef::new(MediaAssets::Height).integer().null())
                    .col(ColumnDef::new(MediaAssets::Alt).string_len(500).null())
                    .col(
                        ColumnDef::new(MediaAssets::CreatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_media_assets_app")
                    .table(MediaAssets::Table)
                    .col(MediaAssets::App)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(MediaAssets::Table).to_owned())
            .await
    }
}
