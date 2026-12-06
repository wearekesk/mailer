//! Per-brand captcha provider for signup forms: reCAPTCHA or Cloudflare
//! Turnstile. The former reCAPTCHA key columns become provider-neutral.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum Apps {
    Table,
    CaptchaProvider,
    RecaptchaSitekey,
    RecaptchaSecretkey,
    CaptchaSiteKey,
    CaptchaSecretKey,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    // NULL = legacy: reCAPTCHA when a secret is stored.
                    .add_column_if_not_exists(
                        ColumnDef::new(Apps::CaptchaProvider).string_len(16).null(),
                    )
                    .to_owned(),
            )
            .await?;
        // Keys are shared by both providers.
        for (from, to) in [
            (Apps::RecaptchaSitekey, Apps::CaptchaSiteKey),
            (Apps::RecaptchaSecretkey, Apps::CaptchaSecretKey),
        ] {
            manager
                .alter_table(
                    Table::alter()
                        .table(Apps::Table)
                        .rename_column(from, to)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for (from, to) in [
            (Apps::CaptchaSiteKey, Apps::RecaptchaSitekey),
            (Apps::CaptchaSecretKey, Apps::RecaptchaSecretkey),
        ] {
            manager
                .alter_table(
                    Table::alter()
                        .table(Apps::Table)
                        .rename_column(from, to)
                        .to_owned(),
                )
                .await?;
        }
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    .drop_column(Apps::CaptchaProvider)
                    .to_owned(),
            )
            .await
    }
}
