//! Delivery tracking and analytics.
//!
//! - `apps.send_method` (`smtp` | `ses`) and `apps.ses_configuration_set`.
//! - `deliveries`: one row per message handed to the provider, carrying the
//!   provider message id and the latest SES event status (per-campaign
//!   bounce/complaint/delivery attribution).
//! - `tracking_events`: User-Agent classification (`device`, `client`) and
//!   machine-traffic flags (`is_bot`, `is_mpp`).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum Apps {
    Table,
    SendMethod,
    SesConfigurationSet,
}

#[derive(DeriveIden)]
enum Deliveries {
    Table,
    Id,
    CampaignId,
    AresEmailId,
    SubscriberId,
    BrandId,
    ProviderMessageId,
    Status,
    BounceType,
    Detail,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum TrackingEvents {
    Table,
    Device,
    Client,
    IsBot,
    IsMpp,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    .add_column_if_not_exists(
                        ColumnDef::new(Apps::SendMethod)
                            .string_len(8)
                            .not_null()
                            .default("smtp"),
                    )
                    .add_column_if_not_exists(
                        ColumnDef::new(Apps::SesConfigurationSet)
                            .string_len(64)
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(Deliveries::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Deliveries::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Deliveries::CampaignId).integer().null())
                    .col(ColumnDef::new(Deliveries::AresEmailId).integer().null())
                    .col(
                        ColumnDef::new(Deliveries::SubscriberId)
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Deliveries::BrandId).integer().not_null())
                    .col(
                        ColumnDef::new(Deliveries::ProviderMessageId)
                            .string_len(255)
                            .null(),
                    )
                    // sent | delivered | bounced | complained | rejected
                    .col(
                        ColumnDef::new(Deliveries::Status)
                            .string_len(16)
                            .not_null()
                            .default("sent"),
                    )
                    // hard | soft (bounced rows only)
                    .col(ColumnDef::new(Deliveries::BounceType).string_len(8).null())
                    .col(ColumnDef::new(Deliveries::Detail).text().null())
                    .col(
                        ColumnDef::new(Deliveries::CreatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Deliveries::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;
        for (name, cols) in [
            (
                "idx_deliveries_provider_message_id",
                vec![Deliveries::ProviderMessageId],
            ),
            (
                "idx_deliveries_campaign",
                vec![
                    Deliveries::CampaignId,
                    Deliveries::Status,
                    Deliveries::SubscriberId,
                ],
            ),
            (
                "idx_deliveries_ares_email",
                vec![
                    Deliveries::AresEmailId,
                    Deliveries::Status,
                    Deliveries::SubscriberId,
                ],
            ),
        ] {
            let mut idx = Index::create();
            idx.if_not_exists().name(name).table(Deliveries::Table);
            for c in cols {
                idx.col(c);
            }
            manager.create_index(idx.to_owned()).await?;
        }

        manager
            .alter_table(
                Table::alter()
                    .table(TrackingEvents::Table)
                    .add_column_if_not_exists(
                        ColumnDef::new(TrackingEvents::Device).string_len(16).null(),
                    )
                    .add_column_if_not_exists(
                        ColumnDef::new(TrackingEvents::Client).string_len(64).null(),
                    )
                    .add_column_if_not_exists(
                        ColumnDef::new(TrackingEvents::IsBot)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .add_column_if_not_exists(
                        ColumnDef::new(TrackingEvents::IsMpp)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(TrackingEvents::Table)
                    .drop_column(TrackingEvents::Device)
                    .drop_column(TrackingEvents::Client)
                    .drop_column(TrackingEvents::IsBot)
                    .drop_column(TrackingEvents::IsMpp)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(Table::drop().table(Deliveries::Table).to_owned())
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    .drop_column(Apps::SendMethod)
                    .drop_column(Apps::SesConfigurationSet)
                    .to_owned(),
            )
            .await
    }
}
