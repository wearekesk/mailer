//! Email templates (per brand).
//!
//! Every public operation takes the calling [`Actor`]; ownership is enforced
//! through [`authz`] and the sub-user area via `templates:*` scopes.

use sea_orm::DatabaseConnection;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder, TransactionTrait,
};

use crate::database::entities::content_versions;
use crate::database::entities::email_format::EmailFormat;
use crate::services::content_versions::{Owner, Snapshot, VersionMode};
use crate::services::email_content;

use crate::auth::{Actor, Scope};
use crate::database::entities::{campaigns, template};
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

/// Full template content. `template_json` is the Templatical document; the
/// compiled `html_text` is what gets sent.
#[derive(Debug, Clone, Default)]
pub struct TemplateInput {
    pub name: String,
    pub html_text: Option<String>,
    pub plain_text: Option<String>,
    pub template_json: Option<serde_json::Value>,
    pub format: EmailFormat,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
}

/// Partial update: `None` leaves the field unchanged.
#[derive(Debug, Clone, Default)]
pub struct TemplatePatch {
    pub name: Option<String>,
    pub html_text: Option<String>,
    pub plain_text: Option<String>,
    pub template_json: Option<serde_json::Value>,
    pub format: Option<EmailFormat>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
}

fn validate_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::validation("name", "Template name is required"));
    }
    if name.len() > 100 {
        return Err(AppError::validation("name", "Template name is too long"));
    }
    Ok(name.to_string())
}

pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<template::Model>> {
    actor.require(Scope::TemplatesRead)?;
    authz::brand(db, actor, brand_id).await?;
    let mut select = template::Entity::find()
        .filter(template::Column::App.eq(brand_id))
        .order_by_desc(template::Column::Id);
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        select = select.filter(template::Column::TemplateName.contains(q));
    }
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<template::Model> {
    actor.require(Scope::TemplatesRead)?;
    authz::template(db, actor, id).await
}

fn snapshot(t: &template::Model) -> Snapshot {
    Snapshot {
        template_json: t.template_json.clone(),
        html: t.html_text.clone(),
        plain_text: t.plain_text.clone(),
        subject: None,
        format: t.body_format,
    }
}

pub async fn create(
    db: &DatabaseConnection,
    actor: &Actor,
    brand_id: i32,
    input: TemplateInput,
) -> AppResult<template::Model> {
    actor.require(Scope::TemplatesWrite)?;
    authz::brand(db, actor, brand_id).await?;
    let name = validate_name(&input.name)?;
    let has_content =
        input.html_text.is_some() || input.plain_text.is_some() || input.template_json.is_some();
    let body = if has_content {
        email_content::prepare(input.format, input.html_text, input.plain_text)?
    } else {
        email_content::Prepared {
            html: None,
            plain: None,
            replace_design: true,
        }
    };
    let txn = db.begin().await?;
    let row = template::ActiveModel {
        user_id: Set(Some(actor.owner_id)),
        app: Set(Some(brand_id)),
        template_name: Set(Some(name)),
        plain_text: Set(body.plain),
        html_text: Set(body.html),
        template_json: Set(input.template_json),
        body_format: Set(input.format),
        from_name: Set(input.from_name),
        from_email: Set(input.from_email),
        reply_to: Set(input.reply_to),
        ..Default::default()
    }
    .insert(&txn)
    .await?;
    if has_content {
        crate::services::content_versions::record(
            &txn,
            actor,
            Owner::template(row.id),
            brand_id,
            snapshot(&row),
            VersionMode::Auto,
        )
        .await?;
    }
    txn.commit().await?;
    Ok(row)
}

pub async fn update(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    patch: TemplatePatch,
) -> AppResult<template::Model> {
    Ok(update_with(db, actor, id, patch, VersionMode::Auto)
        .await?
        .0)
}

/// Update a template; when the patch carries content a version (`mode`) is
/// recorded in the same transaction.
pub async fn update_with(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    patch: TemplatePatch,
    mode: VersionMode,
) -> AppResult<(template::Model, Option<content_versions::Model>)> {
    actor.require(Scope::TemplatesWrite)?;
    let row = authz::template(db, actor, id).await?;
    let has_content = patch.html_text.is_some()
        || patch.plain_text.is_some()
        || patch.template_json.is_some()
        || patch.format.is_some();
    let format = patch.format.unwrap_or(row.body_format);
    let body = if has_content {
        Some(email_content::merge(
            format,
            patch.html_text,
            patch.plain_text,
            row.html_text.as_deref(),
            row.plain_text.as_deref(),
        )?)
    } else {
        None
    };
    let mut active: template::ActiveModel = row.into();
    if let Some(name) = patch.name {
        active.template_name = Set(Some(validate_name(&name)?));
    }
    if let Some(body) = body {
        active.body_format = Set(format);
        if let Some(v) = body.html {
            active.html_text = Set(Some(v));
        }
        if let Some(v) = body.plain {
            active.plain_text = Set(Some(v));
        }
        if body.replace_design
            && let Some(v) = patch.template_json
        {
            active.template_json = Set(Some(v));
        }
    }
    if let Some(v) = patch.from_name {
        active.from_name = Set(Some(v));
    }
    if let Some(v) = patch.from_email {
        active.from_email = Set(Some(v));
    }
    if let Some(v) = patch.reply_to {
        active.reply_to = Set(Some(v));
    }
    let txn = db.begin().await?;
    let row = active.update(&txn).await?;
    let version = if has_content {
        Some(
            crate::services::content_versions::record(
                &txn,
                actor,
                Owner::template(row.id),
                row.app.unwrap_or_default(),
                snapshot(&row),
                mode,
            )
            .await?,
        )
    } else {
        None
    };
    txn.commit().await?;
    Ok((row, version))
}

pub async fn delete<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Scope::TemplatesWrite)?;
    authz::template(db, actor, id).await?;
    template::Entity::delete_by_id(id).exec(db).await?;
    crate::services::content_versions::delete_for(db, Owner::template(id)).await?;
    Ok(())
}

/// Copy a template as "<name> (copy)".
pub async fn duplicate<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<template::Model> {
    actor.require(Scope::TemplatesWrite)?;
    let t = authz::template(db, actor, id).await?;
    let mut active: template::ActiveModel = t.clone().into();
    active.id = sea_orm::ActiveValue::NotSet;
    active.user_id = Set(Some(actor.owner_id));
    active.template_name = Set(Some(format!(
        "{} (copy)",
        t.template_name.unwrap_or_default()
    )));
    Ok(active.insert(db).await?)
}

/// Create a draft campaign pre-filled from a template ("Use template").
pub async fn create_campaign_from<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    template_id: i32,
) -> AppResult<campaigns::Model> {
    actor.require_all(&[Scope::TemplatesRead, Scope::CampaignsWrite])?;
    let t = authz::template(db, actor, template_id).await?;
    let brand = authz::brand(db, actor, t.app.unwrap_or_default()).await?;
    let name = t.template_name.clone().unwrap_or_default();
    Ok(campaigns::ActiveModel {
        user_id: Set(Some(actor.owner_id)),
        app: Set(Some(brand.id)),
        title: Set(Some(name.clone())),
        subject: Set(Some(name)),
        from_name: Set(t.from_name.or(brand.from_name)),
        from_email: Set(t.from_email.or(brand.from_email)),
        reply_to: Set(t.reply_to.or(brand.reply_to)),
        html_text: Set(t.html_text),
        plain_text: Set(t.plain_text),
        template_json: Set(t.template_json),
        body_format: Set(t.body_format),
        query_string: Set(brand.query_string),
        opens_tracking: Set(brand.opens_tracking.or(Some(1))),
        links_tracking: Set(brand.links_tracking.or(Some(1))),
        wysiwyg: Set(Some(1)),
        timeout_check: Set(Some(chrono::Utc::now().timestamp().to_string())),
        ..Default::default()
    }
    .insert(db)
    .await?)
}
