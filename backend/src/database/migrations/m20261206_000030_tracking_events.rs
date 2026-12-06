//! Timestamped open/click events: the single source of open/click data
//! (the legacy Sendy CSV columns are backfilled into it and dropped by
//! `m20261208_000060_retire_legacy_csv`). Each event carries the
//! User-Agent classification (`device`, `client`), the machine-traffic
//! flags (`is_bot`, `is_mpp`) and the geolocation of the client IP
//! (`country`, `region`, `city`; never for machine traffic).
//!
//! `ares_email_sends` records which subscriber received which autoresponder
//! email (the legacy `subscribers.last_ares` high-water mark breaks when a
//! later email has a shorter delay than an earlier one).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum TrackingEvents {
    Table,
    Id,
    CampaignId,
    AresEmailId,
    SubscriberId,
    LinkId,
    Kind,
    CreatedAt,
    Device,
    Client,
    IsBot,
    IsMpp,
    Country,
    Region,
    City,
}

#[derive(DeriveIden)]
enum AresEmailSends {
    Table,
    AresEmailId,
    SubscriberId,
    SentAt,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(TrackingEvents::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(TrackingEvents::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(TrackingEvents::CampaignId).integer().null())
                    .col(ColumnDef::new(TrackingEvents::AresEmailId).integer().null())
                    .col(
                        ColumnDef::new(TrackingEvents::SubscriberId)
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(TrackingEvents::LinkId).integer().null())
                    // 1 = open, 2 = click
                    .col(
                        ColumnDef::new(TrackingEvents::Kind)
                            .small_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(TrackingEvents::CreatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    // desktop | mobile | tablet | unknown
                    .col(ColumnDef::new(TrackingEvents::Device).string_len(16).null())
                    .col(ColumnDef::new(TrackingEvents::Client).string_len(64).null())
                    .col(
                        ColumnDef::new(TrackingEvents::IsBot)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(TrackingEvents::IsMpp)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    // ISO 3166-1 alpha-2
                    .col(ColumnDef::new(TrackingEvents::Country).string_len(2).null())
                    .col(
                        ColumnDef::new(TrackingEvents::Region)
                            .string_len(128)
                            .null(),
                    )
                    .col(ColumnDef::new(TrackingEvents::City).string_len(128).null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_tracking_events_campaign")
                    .table(TrackingEvents::Table)
                    .col(TrackingEvents::CampaignId)
                    .col(TrackingEvents::CreatedAt)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_tracking_events_ares_email")
                    .table(TrackingEvents::Table)
                    .col(TrackingEvents::AresEmailId)
                    .col(TrackingEvents::CreatedAt)
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(AresEmailSends::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(AresEmailSends::AresEmailId)
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(AresEmailSends::SubscriberId)
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(AresEmailSends::SentAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(AresEmailSends::AresEmailId)
                            .col(AresEmailSends::SubscriberId),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(AresEmailSends::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(TrackingEvents::Table).to_owned())
            .await
    }
}
