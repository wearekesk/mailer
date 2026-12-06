//! Granular permissions.
//!
//! - `api_keys`: named, hashed keys with per-key brands and scopes. Every
//!   existing `login.api_key` becomes a key named "Default" (all brands, all
//!   scopes, still narrowed to its user's own access), so it keeps working.
//! - `login.team_brand_ids` / `login.team_scopes` for team members, filled
//!   from the old single-brand pin (`login.app`) and the brand's
//!   `campaigns_only` / `templates_only` / `lists_only` flags.
//! - Drops `login.api_key`, `login.api_key_prev`, `login.app` and the three
//!   brand flags.

use sea_orm::{ConnectionTrait, Value};
use sea_orm_migration::prelude::*;
use sha2::{Digest, Sha256};

use crate::auth::scopes::ScopeSet;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden)]
enum ApiKeys {
    Table,
    Id,
    OwnerUserId,
    CreatedBy,
    Name,
    KeyPrefix,
    KeyHash,
    BrandIds,
    Scopes,
    ExpiresAt,
    LastUsedAt,
    CreatedAt,
    RevokedAt,
}

#[derive(DeriveIden)]
enum Login {
    Table,
    Id,
    TiedTo,
    App,
    ApiKey,
    ApiKeyPrev,
    TeamBrandIds,
    TeamScopes,
}

#[derive(DeriveIden)]
enum Apps {
    Table,
    Id,
    CampaignsOnly,
    TemplatesOnly,
    ListsOnly,
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(ApiKeys::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(ApiKeys::Id)
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(ApiKeys::OwnerUserId).integer().not_null())
                    .col(ColumnDef::new(ApiKeys::CreatedBy).integer().not_null())
                    .col(ColumnDef::new(ApiKeys::Name).string_len(100).not_null())
                    .col(ColumnDef::new(ApiKeys::KeyPrefix).string_len(16).not_null())
                    .col(
                        ColumnDef::new(ApiKeys::KeyHash)
                            .string_len(64)
                            .not_null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(ApiKeys::BrandIds).json_binary().null())
                    .col(ColumnDef::new(ApiKeys::Scopes).json_binary().not_null())
                    .col(ColumnDef::new(ApiKeys::ExpiresAt).big_integer().null())
                    .col(ColumnDef::new(ApiKeys::LastUsedAt).big_integer().null())
                    .col(ColumnDef::new(ApiKeys::CreatedAt).big_integer().not_null())
                    .col(ColumnDef::new(ApiKeys::RevokedAt).big_integer().null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .if_not_exists()
                    .name("idx_api_keys_owner")
                    .table(ApiKeys::Table)
                    .col(ApiKeys::OwnerUserId)
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Login::Table)
                    .add_column_if_not_exists(
                        ColumnDef::new(Login::TeamBrandIds).json_binary().null(),
                    )
                    .add_column_if_not_exists(
                        ColumnDef::new(Login::TeamScopes).json_binary().null(),
                    )
                    .to_owned(),
            )
            .await?;

        migrate_data(manager.get_connection()).await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Login::Table)
                    .drop_column(Login::ApiKey)
                    .drop_column(Login::ApiKeyPrev)
                    .drop_column(Login::App)
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    .drop_column(Apps::CampaignsOnly)
                    .drop_column(Apps::TemplatesOnly)
                    .drop_column(Apps::ListsOnly)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Restores the columns (empty); keys and team scopes are not converted
        // back.
        manager
            .alter_table(
                Table::alter()
                    .table(Apps::Table)
                    .add_column(ColumnDef::new(Apps::CampaignsOnly).small_integer().null())
                    .add_column(ColumnDef::new(Apps::TemplatesOnly).small_integer().null())
                    .add_column(ColumnDef::new(Apps::ListsOnly).small_integer().null())
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Login::Table)
                    .add_column(ColumnDef::new(Login::ApiKey).string_len(100).null())
                    .add_column(ColumnDef::new(Login::ApiKeyPrev).text().null())
                    .add_column(ColumnDef::new(Login::App).integer().null())
                    .drop_column(Login::TeamBrandIds)
                    .drop_column(Login::TeamScopes)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(Table::drop().table(ApiKeys::Table).to_owned())
            .await
    }
}

/// Hex SHA-256 of an API key (same as `services::api_keys::hash_key`).
fn hash_key(key: &str) -> String {
    hex::encode(Sha256::digest(key.as_bytes()))
}

async fn migrate_data<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    // Brand restriction flags.
    let mut flags = std::collections::HashMap::new();
    let rows = db
        .query_all(
            &Query::select()
                .columns([
                    Apps::Id,
                    Apps::CampaignsOnly,
                    Apps::TemplatesOnly,
                    Apps::ListsOnly,
                ])
                .from(Apps::Table)
                .to_owned(),
        )
        .await?;
    for r in rows {
        let id: i32 = r.try_get("", "id")?;
        let on = |c: &str| -> Result<bool, DbErr> {
            Ok(r.try_get::<Option<i16>>("", c)?.unwrap_or(0) == 1)
        };
        flags.insert(
            id,
            ScopeSet::from_legacy_restriction(
                on("campaigns_only")?,
                on("templates_only")?,
                on("lists_only")?,
            ),
        );
    }

    let now = chrono::Utc::now().timestamp();
    let users = db
        .query_all(
            &Query::select()
                .columns([Login::Id, Login::TiedTo, Login::App, Login::ApiKey])
                .from(Login::Table)
                .to_owned(),
        )
        .await?;
    for u in users {
        let id: i32 = u.try_get("", "id")?;
        let tied_to: Option<i32> = u.try_get("", "tied_to")?;
        let app: Option<i32> = u.try_get("", "app")?;
        let api_key: Option<String> = u.try_get("", "api_key")?;

        if tied_to.is_some() {
            let brands: Vec<i32> = app.into_iter().collect();
            let scopes = app
                .and_then(|b| flags.get(&b).copied())
                .unwrap_or_else(|| ScopeSet::from_legacy_restriction(false, false, false));
            db.execute(
                &Query::update()
                    .table(Login::Table)
                    .value(Login::TeamBrandIds, serde_json::json!(brands))
                    .value(Login::TeamScopes, scopes.to_json())
                    .and_where(Expr::col(Login::Id).eq(id))
                    .to_owned(),
            )
            .await?;
        }

        if let Some(key) = api_key
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
        {
            db.execute(
                &Query::insert()
                    .into_table(ApiKeys::Table)
                    .columns([
                        ApiKeys::OwnerUserId,
                        ApiKeys::CreatedBy,
                        ApiKeys::Name,
                        ApiKeys::KeyPrefix,
                        ApiKeys::KeyHash,
                        ApiKeys::BrandIds,
                        ApiKeys::Scopes,
                        ApiKeys::CreatedAt,
                    ])
                    .values_panic([
                        tied_to.unwrap_or(id).into(),
                        id.into(),
                        "Default".into(),
                        key.chars().take(8).collect::<String>().into(),
                        hash_key(&key).into(),
                        Value::Json(None).into(),
                        ScopeSet::all().to_json().into(),
                        now.into(),
                    ])
                    .on_conflict(OnConflict::column(ApiKeys::KeyHash).do_nothing().to_owned())
                    .to_owned(),
            )
            .await?;
        }
    }
    Ok(())
}
