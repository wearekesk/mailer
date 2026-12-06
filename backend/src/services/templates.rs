//! Email templates (per brand).
//!
//! Every public operation takes the calling [`Actor`]; ownership is enforced
//! through [`authz`] and the sub-user area via [`Area::Templates`].

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder,
};

use crate::auth::{Actor, Area};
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
    actor.require(Area::Templates)?;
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
    actor.require(Area::Templates)?;
    authz::template(db, actor, id).await
}

pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: TemplateInput,
) -> AppResult<template::Model> {
    actor.require(Area::Templates)?;
    authz::brand(db, actor, brand_id).await?;
    let name = validate_name(&input.name)?;
    crate::services::personalization::validate_email(
        input.html_text.as_deref(),
        input.plain_text.as_deref(),
        None,
    )?;
    Ok(template::ActiveModel {
        user_id: Set(Some(actor.owner_id)),
        app: Set(Some(brand_id)),
        template_name: Set(Some(name)),
        plain_text: Set(input
            .html_text
            .as_deref()
            .map(|h| crate::services::plain_text::or_generate(input.plain_text.clone(), h))),
        html_text: Set(input.html_text),
        template_json: Set(input.template_json),
        from_name: Set(input.from_name),
        from_email: Set(input.from_email),
        reply_to: Set(input.reply_to),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    patch: TemplatePatch,
) -> AppResult<template::Model> {
    actor.require(Area::Templates)?;
    let row = authz::template(db, actor, id).await?;
    crate::services::personalization::validate_email(
        patch.html_text.as_deref(),
        patch.plain_text.as_deref(),
        None,
    )?;
    let mut active: template::ActiveModel = row.into();
    if let Some(name) = patch.name {
        active.template_name = Set(Some(validate_name(&name)?));
    }
    if let Some(v) = patch.html_text.clone() {
        active.html_text = Set(Some(v));
    }
    if let Some(html) = patch.html_text.as_deref() {
        active.plain_text = Set(Some(crate::services::plain_text::or_generate(
            patch.plain_text.clone(),
            html,
        )));
    } else if let Some(v) = patch.plain_text {
        active.plain_text = Set(Some(v));
    }
    if let Some(v) = patch.template_json {
        active.template_json = Set(Some(v));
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
    Ok(active.update(db).await?)
}

pub async fn delete<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Area::Templates)?;
    authz::template(db, actor, id).await?;
    template::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

/// Copy a template as "<name> (copy)".
pub async fn duplicate<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<template::Model> {
    actor.require(Area::Templates)?;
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
    actor.require(Area::Templates)?;
    actor.require(Area::Campaigns)?;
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
