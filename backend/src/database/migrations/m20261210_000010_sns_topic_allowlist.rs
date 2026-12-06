//! `apps.ses_topic_arn`: the SNS topic created by the brand's SES event
//! setup. Only notifications and subscription confirmations from known
//! topics (these, plus `SNS_TOPIC_ARNS`) are accepted by the SNS webhooks.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum Apps {
    Table,
    SesTopicArn,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    .add_column_if_not_exists(
                        ColumnDef::new(Apps::SesTopicArn).string_len(256).null(),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_apps_ses_topic_arn")
                    .table(Apps::Table)
                    .col(Apps::SesTopicArn)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(
                Index::drop()
                    .if_exists()
                    .name("idx_apps_ses_topic_arn")
                    .table(Apps::Table)
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    .drop_column(Apps::SesTopicArn)
                    .to_owned(),
            )
            .await
    }
}
