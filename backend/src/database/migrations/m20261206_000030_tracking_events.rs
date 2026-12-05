//! Timestamped open/click events. The legacy CSV columns
//! (`campaigns.opens`, `links.clicks`) carry no time information, so the
//! report timeline is built from this table.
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
