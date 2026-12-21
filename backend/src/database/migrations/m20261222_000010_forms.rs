//! Forms and their submissions. A form belongs to a brand and may subscribe
//! submitters to one of its lists; every submission is stored.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum Forms {
    Table,
    Id,
    BrandId,
    Name,
    ListId,
    SubscribeMode,
    FieldsDef,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum FormSubmissions {
    Table,
    Id,
    BrandId,
    FormId,
    Email,
    Name,
    Locale,
    Fields,
    Message,
    ConsentProcessing,
    ConsentMarketing,
    ConsentGivenAt,
    ConsentText,
    PageUrl,
    Referrer,
    Utm,
    Ip,
    Country,
    SubscribeListId,
    SubscriberId,
    Outcome,
    IdempotencyKey,
    CreatedAt,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Forms::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Forms::Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Forms::BrandId).integer().not_null())
                    .col(ColumnDef::new(Forms::Name).string_len(150).not_null())
                    // Null when the form subscribes nobody (or its list was deleted).
                    .col(ColumnDef::new(Forms::ListId).integer().null())
                    // `always` | `with_marketing_consent` | `never`.
                    .col(
                        ColumnDef::new(Forms::SubscribeMode)
                            .string_len(32)
                            .not_null(),
                    )
                    // JSON array of field definitions (`services::forms::FieldDef`).
                    .col(ColumnDef::new(Forms::FieldsDef).json_binary().not_null())
                    // Unix seconds.
                    .col(ColumnDef::new(Forms::CreatedAt).big_integer().not_null())
                    .col(ColumnDef::new(Forms::UpdatedAt).big_integer().not_null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_forms_brand")
                    .table(Forms::Table)
                    .col(Forms::BrandId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(FormSubmissions::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(FormSubmissions::Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(FormSubmissions::BrandId)
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(FormSubmissions::FormId).integer().not_null())
                    .col(
                        ColumnDef::new(FormSubmissions::Email)
                            .string_len(254)
                            .not_null(),
                    )
                    .col(ColumnDef::new(FormSubmissions::Name).string_len(150).null())
                    .col(
                        ColumnDef::new(FormSubmissions::Locale)
                            .string_len(35)
                            .null(),
                    )
                    // Field name → value, validated against the form's definition.
                    .col(
                        ColumnDef::new(FormSubmissions::Fields)
                            .json_binary()
                            .not_null(),
                    )
                    .col(ColumnDef::new(FormSubmissions::Message).text().null())
                    .col(
                        ColumnDef::new(FormSubmissions::ConsentProcessing)
                            .boolean()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(FormSubmissions::ConsentMarketing)
                            .boolean()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(FormSubmissions::ConsentGivenAt)
                            .big_integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(FormSubmissions::ConsentText).text().null())
                    .col(
                        ColumnDef::new(FormSubmissions::PageUrl)
                            .string_len(2000)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(FormSubmissions::Referrer)
                            .string_len(500)
                            .null(),
                    )
                    .col(ColumnDef::new(FormSubmissions::Utm).json_binary().null())
                    // Stored under the install's `IP_STORAGE` policy.
                    .col(ColumnDef::new(FormSubmissions::Ip).string_len(64).null())
                    .col(
                        ColumnDef::new(FormSubmissions::Country)
                            .string_len(2)
                            .null(),
                    )
                    // The list the submission was planned to join when it was
                    // stored; null when no subscribe was planned.
                    .col(
                        ColumnDef::new(FormSubmissions::SubscribeListId)
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(FormSubmissions::SubscriberId)
                            .integer()
                            .null(),
                    )
                    // `services::subscribers::SubscribeOutcome`, snake_case, once
                    // the subscribe step finished; `pending` / `processing` while
                    // a planned subscribe is unfinished; null when none was
                    // planned.
                    .col(
                        ColumnDef::new(FormSubmissions::Outcome)
                            .string_len(32)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(FormSubmissions::IdempotencyKey)
                            .string_len(128)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(FormSubmissions::CreatedAt)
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
                    .name("idx_form_submissions_form_created")
                    .table(FormSubmissions::Table)
                    .col(FormSubmissions::FormId)
                    .col(FormSubmissions::CreatedAt)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_form_submissions_brand_email")
                    .table(FormSubmissions::Table)
                    .col(FormSubmissions::BrandId)
                    .col(FormSubmissions::Email)
                    .to_owned(),
            )
            .await?;
        // A retry with the same key returns the stored submission. Null keys
        // are distinct in Postgres, so submissions without one never collide.
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("uq_form_submissions_idempotency")
                    .table(FormSubmissions::Table)
                    .col(FormSubmissions::FormId)
                    .col(FormSubmissions::IdempotencyKey)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(FormSubmissions::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Forms::Table).to_owned())
            .await
    }
}
