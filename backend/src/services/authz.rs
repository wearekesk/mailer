//! Ownership checks: resolve an entity id to its owning brand and verify the
//! [`Actor`] may access that brand.
//!
//! Every function returns the loaded row on success. Rows the caller does not
//! own are reported as `NotFound` (never `Forbidden`) so ids can't be probed.
//! Scopes (`campaigns:write` …) are checked separately by the calling
//! operation via [`Actor::require`]: out-of-scope brands are NOT_FOUND,
//! missing scopes FORBIDDEN.

use sea_orm::{ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter};

use crate::auth::{Actor, BrandScope};
use crate::database::entities::{
    apps, ares, ares_emails, blocked_domains, campaigns, forms, lists, login, rules, seg, seg_cons,
    subscribers, suppression_list, template,
};
use crate::utils::errors::{AppError, AppResult};

/// Condition restricting `apps` rows to those visible to `actor`.
pub fn brand_condition(actor: &Actor) -> Condition {
    match &actor.scope {
        BrandScope::All => Condition::all(),
        BrandScope::Owned => Condition::all().add(apps::Column::UserId.eq(actor.owner_id)),
        BrandScope::Some(ids) => Condition::all()
            .add(apps::Column::Id.is_in(ids.iter().copied()))
            .add(apps::Column::UserId.eq(actor.owner_id)),
    }
}

/// Ids of every brand visible to `actor` (`None` = unrestricted).
pub async fn visible_brand_ids<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
) -> AppResult<Option<Vec<i32>>> {
    if actor.scope == BrandScope::All {
        return Ok(None);
    }
    let rows = apps::Entity::find()
        .filter(brand_condition(actor))
        .all(db)
        .await?;
    Ok(Some(rows.into_iter().map(|b| b.id).collect()))
}

/// NotFound for `kind`. The raw row id is only logged (debug), never put in
/// the client-visible message.
fn nf(kind: &str, id: impl std::fmt::Display) -> AppError {
    tracing::debug!(kind, %id, "not found or not owned");
    AppError::NotFound(kind.to_string())
}

/// Load brand `brand_id` if `actor` may access it.
pub async fn brand<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
) -> AppResult<apps::Model> {
    let row = apps::Entity::find_by_id(brand_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("brand", brand_id))?;
    if actor.owns_brand(&row) {
        Ok(row)
    } else {
        Err(nf("brand", brand_id))
    }
}

async fn brand_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: Option<i32>,
    kind: &str,
    id: i32,
) -> AppResult<apps::Model> {
    let bid = brand_id.ok_or_else(|| nf(kind, id))?;
    brand(db, actor, bid).await.map_err(|_| nf(kind, id))
}

pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
) -> AppResult<lists::Model> {
    let row = lists::Entity::find_by_id(list_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("list", list_id))?;
    brand_of(db, actor, row.app, "list", list_id).await?;
    Ok(row)
}

/// Verify every id in `list_ids` is a list of `brand_id` (e.g. a campaign's
/// audience). Unknown or foreign ids are rejected.
pub async fn lists_in_brand<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    list_ids: &[i32],
) -> AppResult<()> {
    if list_ids.is_empty() {
        return Ok(());
    }
    let found = lists::Entity::find()
        .filter(lists::Column::Id.is_in(list_ids.iter().copied()))
        .filter(lists::Column::App.eq(brand_id))
        .all(db)
        .await?;
    for id in list_ids {
        if !found.iter().any(|l| l.id == *id) {
            return Err(nf("list", id));
        }
    }
    Ok(())
}

/// Verify every id in `segment_ids` is a segment of `brand_id`.
pub async fn segments_in_brand<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    segment_ids: &[i32],
) -> AppResult<()> {
    if segment_ids.is_empty() {
        return Ok(());
    }
    let found = seg::Entity::find()
        .filter(seg::Column::Id.is_in(segment_ids.iter().copied()))
        .filter(seg::Column::App.eq(brand_id))
        .all(db)
        .await?;
    for id in segment_ids {
        if !found.iter().any(|s| s.id == *id) {
            return Err(nf("segment", id));
        }
    }
    Ok(())
}

/// Returns the subscriber and its list.
pub async fn subscriber<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    subscriber_id: i32,
) -> AppResult<(subscribers::Model, lists::Model)> {
    let row = subscribers::Entity::find_by_id(subscriber_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("subscriber", subscriber_id))?;
    let list_id = row.list.ok_or_else(|| nf("subscriber", subscriber_id))?;
    let l = list(db, actor, list_id)
        .await
        .map_err(|_| nf("subscriber", subscriber_id))?;
    Ok((row, l))
}

pub async fn campaign<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    campaign_id: i32,
) -> AppResult<campaigns::Model> {
    let row = campaigns::Entity::find_by_id(campaign_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("campaign", campaign_id))?;
    brand_of(db, actor, row.app, "campaign", campaign_id).await?;
    Ok(row)
}

pub async fn template<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    template_id: i32,
) -> AppResult<template::Model> {
    let row = template::Entity::find_by_id(template_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("template", template_id))?;
    brand_of(db, actor, row.app, "template", template_id).await?;
    Ok(row)
}

pub async fn segment<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    segment_id: i32,
) -> AppResult<seg::Model> {
    let row = seg::Entity::find_by_id(segment_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("segment", segment_id))?;
    brand_of(db, actor, row.app, "segment", segment_id).await?;
    Ok(row)
}

/// Returns the condition and its segment.
pub async fn segment_condition<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    condition_id: i32,
) -> AppResult<(seg_cons::Model, seg::Model)> {
    let row = seg_cons::Entity::find_by_id(condition_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("segment condition", condition_id))?;
    let seg_id = row
        .seg_id
        .ok_or_else(|| nf("segment condition", condition_id))?;
    let s = segment(db, actor, seg_id)
        .await
        .map_err(|_| nf("segment condition", condition_id))?;
    Ok((row, s))
}

pub async fn rule<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    rule_id: i32,
) -> AppResult<rules::Model> {
    let row = rules::Entity::find_by_id(rule_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("rule", rule_id))?;
    brand_of(db, actor, row.brand.or(row.app), "rule", rule_id).await?;
    Ok(row)
}

pub async fn form<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    form_id: i32,
) -> AppResult<forms::Model> {
    let row = forms::Entity::find_by_id(form_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("form", form_id))?;
    brand_of(db, actor, Some(row.brand_id), "form", form_id).await?;
    Ok(row)
}

/// Returns the autoresponder and its list.
pub async fn autoresponder<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    ares_id: i32,
) -> AppResult<(ares::Model, lists::Model)> {
    let row = ares::Entity::find_by_id(ares_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("autoresponder", ares_id))?;
    let list_id = row.list.ok_or_else(|| nf("autoresponder", ares_id))?;
    let l = list(db, actor, list_id)
        .await
        .map_err(|_| nf("autoresponder", ares_id))?;
    Ok((row, l))
}

/// Returns the email, its autoresponder and the list.
pub async fn autoresponder_email<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    email_id: i32,
) -> AppResult<(ares_emails::Model, ares::Model, lists::Model)> {
    let row = ares_emails::Entity::find_by_id(email_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("autoresponder email", email_id))?;
    let ares_id = row
        .ares_id
        .ok_or_else(|| nf("autoresponder email", email_id))?;
    let (a, l) = autoresponder(db, actor, ares_id)
        .await
        .map_err(|_| nf("autoresponder email", email_id))?;
    Ok((row, a, l))
}

pub async fn suppression<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<suppression_list::Model> {
    let row = suppression_list::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| nf("suppressed email", id))?;
    brand_of(db, actor, row.app, "suppressed email", id).await?;
    Ok(row)
}

pub async fn blocked_domain<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<blocked_domains::Model> {
    let row = blocked_domains::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| nf("blocked domain", id))?;
    brand_of(db, actor, row.app, "blocked domain", id).await?;
    Ok(row)
}

/// A sub-user of a brand the actor administers (main users only).
pub async fn sub_user<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    user_id: i32,
) -> AppResult<login::Model> {
    actor.require(crate::auth::Scope::TeamRead)?;
    let row = login::Entity::find_by_id(user_id)
        .one(db)
        .await?
        .ok_or_else(|| nf("user", user_id))?;
    if row.tied_to.is_none() || (!actor.is_system() && row.tied_to != Some(actor.owner_id)) {
        return Err(nf("user", user_id));
    }
    Ok(row)
}
