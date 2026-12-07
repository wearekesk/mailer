//! Campaigns: CRUD, content, audience, scheduling/sending lifecycle, test
//! sends, link checks and HTML import.
//!
//! Every public operation takes the calling [`Actor`]; ownership goes
//! through [`authz`] and the sub-user area is `campaigns:*` scopes.
//! `pub(crate)` helpers without an actor are the scheduler's hot path.
//!
//! Lifecycle (legacy Sendy columns, see [`status_of`]):
//! - DRAFT: `sent` empty, `send_date` empty/`"0"`.
//! - SCHEDULED: `sent` empty, `send_date` = UTC epoch seconds, `timezone` set.
//! - SENDING: `sent` = start epoch, `recipients < to_send`.
//! - SENT: `sent` set, `recipients >= to_send`.
//! - STOPPED: `campaign_stopped = 1`.
//!
//! Delivery bookkeeping: every subscriber handled for a campaign gets a
//! `queue` row (`sent = 1` delivered, `0` failed) so a resumed send never
//! mails anyone twice.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use chrono::{DateTime, TimeZone, Utc};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait,
    DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait,
};

use crate::auth::{Actor, Scope};
use crate::database::entities::email_format::EmailFormat;
use crate::database::entities::{
    apps, blocked_domains, campaigns, content_versions, links, lists, queue, subscribers,
    suppression_list, template, tracking_events,
};
use crate::services::attachments::{self, Owner, StoredAttachment};
use crate::services::authz;
use crate::services::content_versions::{self as cvs, Snapshot, VersionMode};
use crate::services::mailer::OutboundEmail;
use crate::services::pagination::{self, Page, PageRequest};
use crate::services::personalization::{self, Context};
use crate::services::remote_fetch;
use crate::utils::errors::{AppError, AppResult};

use campaigns::Column as Col;

// ── Status ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CampaignStatus {
    Draft,
    Scheduled,
    Sending,
    Sent,
    Stopped,
}

/// Non-empty and not the legacy `"0"` placeholder.
fn is_set(v: &Option<String>) -> bool {
    v.as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty() && s != "0")
}

fn epoch(v: &Option<String>) -> Option<i64> {
    v.as_deref()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|t| *t > 0)
}

/// Derive the lifecycle status from a campaign row.
pub fn status_of(c: &campaigns::Model) -> CampaignStatus {
    if c.campaign_stopped.unwrap_or(0) == 1 {
        return CampaignStatus::Stopped;
    }
    if is_set(&c.sent) {
        if c.recipients.unwrap_or(0) < c.to_send.unwrap_or(0) {
            CampaignStatus::Sending
        } else {
            CampaignStatus::Sent
        }
    } else if is_set(&c.send_date) {
        CampaignStatus::Scheduled
    } else {
        CampaignStatus::Draft
    }
}

/// SQL condition equivalent to `status_of(row) == status`.
pub fn status_condition(status: CampaignStatus) -> Condition {
    use sea_orm::sea_query::{Expr, ExprTrait, Func};
    let stopped = Condition::all().add(Expr::col(Col::CampaignStopped).eq(1i16));
    let not_stopped = Condition::any()
        .add(Expr::col(Col::CampaignStopped).is_null())
        .add(Expr::col(Col::CampaignStopped).ne(1i16));
    let set = |col: Col| {
        Condition::all()
            .add(Expr::col(col).is_not_null())
            .add(Expr::col(col).ne(""))
            .add(Expr::col(col).ne("0"))
    };
    let unset = |col: Col| {
        Condition::any()
            .add(Expr::col(col).is_null())
            .add(Expr::col(col).eq(""))
            .add(Expr::col(col).eq("0"))
    };
    let recipients = Func::coalesce([Expr::col(Col::Recipients), Expr::val(0)]);
    let to_send = Func::coalesce([Expr::col(Col::ToSend), Expr::val(0)]);
    // `not_stopped` is an OR group: it must be nested inside an AND, never
    // extended directly.
    let active = Condition::all().add(not_stopped);
    match status {
        CampaignStatus::Stopped => stopped,
        CampaignStatus::Sending => active
            .add(set(Col::Sent))
            .add(Expr::expr(recipients).lt(Expr::expr(to_send))),
        CampaignStatus::Sent => active
            .add(set(Col::Sent))
            .add(Expr::expr(recipients).gte(Expr::expr(to_send))),
        CampaignStatus::Scheduled => active.add(unset(Col::Sent)).add(set(Col::SendDate)),
        CampaignStatus::Draft => active.add(unset(Col::Sent)).add(unset(Col::SendDate)),
    }
}

/// Content and audience may only change before sending starts.
fn ensure_editable(c: &campaigns::Model) -> AppResult<()> {
    match status_of(c) {
        CampaignStatus::Draft | CampaignStatus::Scheduled => Ok(()),
        CampaignStatus::Sending => Err(AppError::Conflict("Campaign is being sent".into())),
        CampaignStatus::Sent => Err(AppError::Conflict("Campaign was already sent".into())),
        CampaignStatus::Stopped => Err(AppError::Conflict("Campaign was stopped".into())),
    }
}

pub fn scheduled_at(c: &campaigns::Model) -> Option<DateTime<Utc>> {
    epoch(&c.send_date).and_then(|t| Utc.timestamp_opt(t, 0).single())
}

pub fn sent_at(c: &campaigns::Model) -> Option<DateTime<Utc>> {
    epoch(&c.sent).and_then(|t| Utc.timestamp_opt(t, 0).single())
}

/// Creation time (stored in the legacy `timeout_check` column).
pub fn created_at(c: &campaigns::Model) -> Option<DateTime<Utc>> {
    epoch(&c.timeout_check).and_then(|t| Utc.timestamp_opt(t, 0).single())
}

/// Number of failed deliveries (`errors` CSV of subscriber ids).
pub fn error_count(c: &campaigns::Model) -> i32 {
    c.errors
        .as_deref()
        .map(|s| s.split(',').filter(|p| !p.trim().is_empty()).count() as i32)
        .unwrap_or(0)
}

// ── Audience ────────────────────────────────────────────────────────────────

/// Recipients selection: (lists ∪ segments) − excluded lists − excluded
/// segments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Audience {
    pub lists: Vec<i32>,
    pub excluded_lists: Vec<i32>,
    pub segments: Vec<i32>,
    pub excluded_segments: Vec<i32>,
}

pub fn parse_ids(raw: Option<&str>) -> Vec<i32> {
    let set: BTreeSet<i32> = raw
        .unwrap_or("")
        .split(',')
        .filter_map(|s| s.trim().parse::<i32>().ok())
        .filter(|i| *i > 0)
        .collect();
    set.into_iter().collect()
}

pub fn ids_csv(ids: &[i32]) -> Option<String> {
    if ids.is_empty() {
        None
    } else {
        Some(ids.iter().map(i32::to_string).collect::<Vec<_>>().join(","))
    }
}

impl Audience {
    pub fn of(c: &campaigns::Model) -> Self {
        let lists = if is_set(&c.lists) {
            c.lists.as_deref()
        } else {
            c.to_send_lists.as_deref()
        };
        Self {
            lists: parse_ids(lists),
            excluded_lists: parse_ids(c.lists_excl.as_deref()),
            segments: parse_ids(c.segs.as_deref()),
            excluded_segments: parse_ids(c.segs_excl.as_deref()),
        }
    }

    /// Sorted, de-duplicated, positive ids only.
    pub fn normalized(self) -> Self {
        let n = |v: Vec<i32>| {
            v.into_iter()
                .filter(|i| *i > 0)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        };
        Self {
            lists: n(self.lists),
            excluded_lists: n(self.excluded_lists),
            segments: n(self.segments),
            excluded_segments: n(self.excluded_segments),
        }
    }

    pub fn has_targets(&self) -> bool {
        !self.lists.is_empty() || !self.segments.is_empty()
    }

    fn apply(&self, a: &mut campaigns::ActiveModel) {
        a.lists = Set(ids_csv(&self.lists));
        a.to_send_lists = Set(ids_csv(&self.lists));
        a.lists_excl = Set(ids_csv(&self.excluded_lists));
        a.segs = Set(ids_csv(&self.segments));
        a.segs_excl = Set(ids_csv(&self.excluded_segments));
    }
}

/// Every id must belong to `brand_id` (foreign/unknown ids → NOT_FOUND).
async fn validate_audience<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    a: &Audience,
) -> AppResult<()> {
    let all_lists: Vec<i32> = a.lists.iter().chain(&a.excluded_lists).copied().collect();
    let all_segs: Vec<i32> = a
        .segments
        .iter()
        .chain(&a.excluded_segments)
        .copied()
        .collect();
    authz::lists_in_brand(db, brand_id, &all_lists).await?;
    authz::segments_in_brand(db, brand_id, &all_segs).await?;
    Ok(())
}

/// Subscriber ids matching a segment (delegates to the segments service).
pub(crate) async fn segment_members(db: &DatabaseConnection, seg_id: i32) -> AppResult<Vec<i32>> {
    let Some(seg) = crate::database::entities::seg::Entity::find_by_id(seg_id)
        .one(db)
        .await?
    else {
        return Ok(Vec::new());
    };
    crate::services::segments::get_matching_subscriber_ids(db, seg_id, seg.list.unwrap_or(0)).await
}

/// Resolve the deduplicated recipients `(subscriber id, email)` of an
/// audience: active + confirmed subscribers of the included lists or
/// segments, minus anyone (by email) on an excluded list/segment, minus the
/// brand's suppression list and blocked domains. Sorted by id; for an email
/// present on several lists the lowest id wins.
pub(crate) async fn resolve_recipients(
    db: &DatabaseConnection,
    brand: &apps::Model,
    a: &Audience,
) -> AppResult<Vec<(i32, String)>> {
    use sea_orm::sea_query::{Expr, ExprTrait, Query};
    use subscribers::Column as S;

    if !a.has_targets() {
        return Ok(Vec::new());
    }

    let mut segment_ids: HashSet<i32> = HashSet::new();
    for seg in &a.segments {
        segment_ids.extend(segment_members(db, *seg).await?);
    }
    let mut include = Condition::any();
    if !a.lists.is_empty() {
        include = include.add(Expr::col(S::List).is_in(a.lists.iter().copied()));
    }
    if !segment_ids.is_empty() {
        include = include.add(Expr::col(S::Id).is_in(segment_ids.iter().copied()));
    }
    if a.lists.is_empty() && segment_ids.is_empty() {
        return Ok(Vec::new());
    }

    let active = |col: S| {
        Condition::any()
            .add(Expr::col(col).is_null())
            .add(Expr::col(col).eq(0i16))
    };
    let mut query = subscribers::Entity::find()
        .select_only()
        .column(S::Id)
        .column(S::Email)
        .filter(include)
        .filter(active(S::Unsubscribed))
        .filter(active(S::Bounced))
        .filter(active(S::Complaint))
        .filter(Expr::col(S::Confirmed).eq(1i16))
        .filter(Expr::col(S::Email).is_not_null())
        .filter(
            Expr::col(S::Email).not_in_subquery(
                Query::select()
                    .column(suppression_list::Column::Email)
                    .from(suppression_list::Entity)
                    .and_where(Expr::col(suppression_list::Column::App).eq(brand.id))
                    .and_where(Expr::col(suppression_list::Column::Email).is_not_null())
                    .to_owned(),
            ),
        );
    if !a.excluded_lists.is_empty() {
        query = query.filter(
            Expr::col(S::Email).not_in_subquery(
                Query::select()
                    .column(S::Email)
                    .from(subscribers::Entity)
                    .and_where(Expr::col(S::List).is_in(a.excluded_lists.iter().copied()))
                    .and_where(Expr::col(S::Email).is_not_null())
                    .to_owned(),
            ),
        );
    }
    if brand.gdpr_only.unwrap_or(0) == 1 {
        query = query.filter(Expr::col(S::Gdpr).eq(1i16));
    }
    let rows: Vec<(i32, Option<String>)> = query.order_by_asc(S::Id).into_tuple().all(db).await?;

    // Excluded segments: drop every email matched by one of them.
    let mut excluded_emails: HashSet<String> = HashSet::new();
    for seg in &a.excluded_segments {
        let ids = segment_members(db, *seg).await?;
        for chunk in ids.chunks(5_000) {
            let emails: Vec<Option<String>> = subscribers::Entity::find()
                .select_only()
                .column(S::Email)
                .filter(S::Id.is_in(chunk.iter().copied()))
                .into_tuple()
                .all(db)
                .await?;
            excluded_emails.extend(emails.into_iter().flatten().map(|e| e.to_lowercase()));
        }
    }

    let blocked: Vec<Option<String>> = blocked_domains::Entity::find()
        .select_only()
        .column(blocked_domains::Column::Domain)
        .filter(blocked_domains::Column::App.eq(brand.id))
        .into_tuple()
        .all(db)
        .await?;
    let blocked: HashSet<String> = blocked
        .into_iter()
        .flatten()
        .map(|d| d.trim().trim_start_matches('@').to_lowercase())
        .filter(|d| !d.is_empty())
        .collect();

    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(rows.len());
    for (id, email) in rows {
        let Some(email) = email
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
        else {
            continue;
        };
        let lower = email.to_lowercase();
        if excluded_emails.contains(&lower) {
            continue;
        }
        if let Some((_, domain)) = lower.rsplit_once('@')
            && blocked.contains(domain)
        {
            continue;
        }
        if seen.insert(lower) {
            out.push((id, email));
        }
    }
    Ok(out)
}

// ── Inputs ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct CreateCampaign {
    pub title: String,
    pub subject: String,
    pub from_name: String,
    pub from_email: String,
    pub reply_to: String,
    pub label: Option<String>,
    /// Start from this template's content (must be in the same brand).
    pub template_id: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct CampaignDetails {
    pub title: String,
    pub subject: String,
    pub from_name: String,
    pub from_email: String,
    pub reply_to: String,
    pub label: Option<String>,
    pub query_string: Option<String>,
    pub track_opens: bool,
    pub track_clicks: bool,
}

/// Email body as stored by the editor.
#[derive(Debug, Clone, Default)]
pub struct EmailContent {
    pub template_json: Option<serde_json::Value>,
    pub html: String,
    pub plain_text: Option<String>,
    pub format: EmailFormat,
}

// ── Validation helpers ──────────────────────────────────────────────────────

pub fn is_valid_email(s: &str) -> bool {
    let s = s.trim();
    if s.len() > 254 || s.chars().any(|c| c.is_whitespace() || c == '<' || c == '>') {
        return false;
    }
    match s.rsplit_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !domain.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !local.contains('@')
        }
        None => false,
    }
}

fn required(field: &str, v: &str, max: usize) -> AppResult<String> {
    let v = v.trim();
    if v.is_empty() {
        return Err(AppError::validation(field, "This field is required"));
    }
    if v.chars().count() > max {
        return Err(AppError::validation(
            field,
            format!("Must be at most {max} characters"),
        ));
    }
    Ok(v.to_string())
}

fn email_field(field: &str, v: &str) -> AppResult<String> {
    let v = required(field, v, 254)?;
    if !is_valid_email(&v) {
        return Err(AppError::validation(field, "Enter a valid email address"));
    }
    Ok(v)
}

fn opt_trim(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

// ── Queries ─────────────────────────────────────────────────────────────────

pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    status: Option<CampaignStatus>,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<campaigns::Model>> {
    actor.require(Scope::CampaignsRead)?;
    authz::brand(db, actor, brand_id).await?;
    let mut select = campaigns::Entity::find()
        .filter(Col::App.eq(brand_id))
        .order_by_desc(Col::Id);
    if let Some(s) = status {
        select = select.filter(status_condition(s));
    }
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        select = select.filter(
            Condition::any()
                .add(Col::Title.contains(q))
                .add(Col::Subject.contains(q))
                .add(Col::Label.contains(q)),
        );
    }
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsRead)?;
    authz::campaign(db, actor, id).await
}

/// Lightweight row read for live progress (authorization done once by the
/// caller beforehand).
pub(crate) async fn reload<C: ConnectionTrait>(db: &C, id: i32) -> AppResult<campaigns::Model> {
    campaigns::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found(format!("campaign {id}")))
}

/// Recipient estimate for an audience.
pub async fn audience_size(
    db: &DatabaseConnection,
    actor: &Actor,
    brand_id: i32,
    audience: Audience,
) -> AppResult<i64> {
    actor.require(Scope::CampaignsRead)?;
    let brand = authz::brand(db, actor, brand_id).await?;
    let a = audience.normalized();
    validate_audience(db, brand_id, &a).await?;
    Ok(resolve_recipients(db, &brand, &a).await?.len() as i64)
}

/// Lists of a campaign's audience (`excluded = true` for exclusions).
pub async fn audience_lists<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    excluded: bool,
    page: PageRequest,
) -> AppResult<Page<crate::database::entities::lists::Model>> {
    use crate::database::entities::lists;
    actor.require(Scope::CampaignsRead)?;
    let c = authz::campaign(db, actor, id).await?;
    let a = Audience::of(&c);
    let ids = if excluded { a.excluded_lists } else { a.lists };
    let select = lists::Entity::find()
        .filter(lists::Column::Id.is_in(ids))
        .filter(lists::Column::App.eq(c.app.unwrap_or_default()))
        .order_by_asc(lists::Column::Id);
    pagination::fetch(db, select, page).await
}

/// Segments of a campaign's audience (`excluded = true` for exclusions).
pub async fn audience_segments<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    excluded: bool,
    page: PageRequest,
) -> AppResult<Page<crate::database::entities::seg::Model>> {
    use crate::database::entities::seg;
    actor.require(Scope::CampaignsRead)?;
    let c = authz::campaign(db, actor, id).await?;
    let a = Audience::of(&c);
    let ids = if excluded {
        a.excluded_segments
    } else {
        a.segments
    };
    let select = seg::Entity::find()
        .filter(seg::Column::Id.is_in(ids))
        .filter(seg::Column::App.eq(c.app.unwrap_or_default()))
        .order_by_asc(seg::Column::Id);
    pagination::fetch(db, select, page).await
}

// ── Mutations ───────────────────────────────────────────────────────────────

pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: CreateCampaign,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsWrite)?;
    let brand = authz::brand(db, actor, brand_id).await?;
    let title = required("title", &input.title, 255)?;
    let subject = required("subject", &input.subject, 500)?;
    personalization::validate("subject", &subject)?;
    let from_name = required("fromName", &input.from_name, 100)?;
    let from_email = email_field("fromEmail", &input.from_email)?;
    let reply_to = email_field("replyTo", &input.reply_to)?;

    let tpl: Option<template::Model> = match input.template_id {
        Some(tid) => {
            let t = authz::template(db, actor, tid).await?;
            if t.app != Some(brand_id) {
                return Err(AppError::not_found(format!("template {tid}")));
            }
            Some(t)
        }
        None => None,
    };

    Ok(campaigns::ActiveModel {
        user_id: Set(Some(brand.user_id.unwrap_or(actor.owner_id))),
        app: Set(Some(brand_id)),
        title: Set(Some(title)),
        label: Set(opt_trim(input.label)),
        subject: Set(Some(subject)),
        from_name: Set(Some(from_name)),
        from_email: Set(Some(from_email)),
        reply_to: Set(Some(reply_to)),
        html_text: Set(tpl.as_ref().and_then(|t| t.html_text.clone())),
        plain_text: Set(tpl.as_ref().and_then(|t| t.plain_text.clone())),
        body_format: Set(tpl.as_ref().map(|t| t.body_format).unwrap_or_default()),
        template_json: Set(tpl.and_then(|t| t.template_json)),
        query_string: Set(brand.query_string.clone()),
        opens_tracking: Set(Some(brand.opens_tracking.unwrap_or(1))),
        links_tracking: Set(Some(brand.links_tracking.unwrap_or(1))),
        wysiwyg: Set(Some(1)),
        recipients: Set(Some(0)),
        to_send: Set(Some(0)),
        campaign_stopped: Set(Some(0)),
        ignore_checks: Set(Some(0)),
        timeout_check: Set(Some(Utc::now().timestamp().to_string())),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    d: CampaignDetails,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsWrite)?;
    let row = authz::campaign(db, actor, id).await?;
    ensure_editable(&row)?;
    let mut a: campaigns::ActiveModel = row.into();
    a.title = Set(Some(required("title", &d.title, 255)?));
    let subject = required("subject", &d.subject, 500)?;
    personalization::validate("subject", &subject)?;
    a.subject = Set(Some(subject));
    a.from_name = Set(Some(required("fromName", &d.from_name, 100)?));
    a.from_email = Set(Some(email_field("fromEmail", &d.from_email)?));
    a.reply_to = Set(Some(email_field("replyTo", &d.reply_to)?));
    a.label = Set(opt_trim(d.label));
    a.query_string = Set(opt_trim(d.query_string).map(|q| q.trim_start_matches('?').to_string()));
    a.opens_tracking = Set(Some(d.track_opens as i16));
    a.links_tracking = Set(Some(d.track_clicks as i16));
    Ok(a.update(db).await?)
}

pub async fn update_content(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    content: EmailContent,
) -> AppResult<campaigns::Model> {
    Ok(
        update_content_with(db, actor, id, content, VersionMode::Auto)
            .await?
            .0,
    )
}

/// Save content and record a version (`mode`) in one transaction.
pub async fn update_content_with(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    content: EmailContent,
    mode: VersionMode,
) -> AppResult<(campaigns::Model, content_versions::Model)> {
    actor.require(Scope::CampaignsWrite)?;
    let row = authz::campaign(db, actor, id).await?;
    ensure_editable(&row)?;
    let body = crate::services::email_content::merge(
        content.format,
        Some(content.html),
        content.plain_text,
        row.html_text.as_deref(),
        row.plain_text.as_deref(),
    )?;
    let mut a: campaigns::ActiveModel = row.into();
    a.body_format = Set(content.format);
    if let Some(v) = body.html {
        a.html_text = Set(Some(v));
    }
    if let Some(v) = body.plain {
        a.plain_text = Set(Some(v));
    }
    if body.replace_design {
        a.template_json = Set(content.template_json);
    }
    // Edited content must be re-checked.
    a.ignore_checks = Set(Some(0));
    let txn = db.begin().await?;
    let row = a.update(&txn).await?;
    let version = crate::services::content_versions::record(
        &txn,
        actor,
        cvs::Owner::campaign(row.id),
        row.app.unwrap_or_default(),
        Snapshot {
            template_json: row.template_json.clone(),
            html: row.html_text.clone(),
            plain_text: row.plain_text.clone(),
            subject: row.subject.clone(),
            format: row.body_format,
        },
        mode,
    )
    .await?;
    txn.commit().await?;
    Ok((row, version))
}

pub async fn update_audience<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    audience: Audience,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsWrite)?;
    let row = authz::campaign(db, actor, id).await?;
    ensure_editable(&row)?;
    let audience = audience.normalized();
    validate_audience(db, row.app.unwrap_or_default(), &audience).await?;
    let mut a: campaigns::ActiveModel = row.into();
    audience.apply(&mut a);
    Ok(a.update(db).await?)
}

pub async fn dismiss_link_checks<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsWrite)?;
    let row = authz::campaign(db, actor, id).await?;
    let mut a: campaigns::ActiveModel = row.into();
    a.ignore_checks = Set(Some(1));
    Ok(a.update(db).await?)
}

/// Copy a campaign (content, settings, audience, attachments) as a draft.
pub async fn duplicate(
    db: &DatabaseConnection,
    actor: &Actor,
    uploads: &Path,
    id: i32,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsWrite)?;
    let c = authz::campaign(db, actor, id).await?;
    let copy = campaigns::ActiveModel {
        user_id: Set(c.user_id),
        app: Set(c.app),
        from_name: Set(c.from_name.clone()),
        from_email: Set(c.from_email.clone()),
        reply_to: Set(c.reply_to.clone()),
        title: Set(Some(format!(
            "{} (copy)",
            c.title.clone().unwrap_or_default()
        ))),
        label: Set(c.label.clone()),
        subject: Set(c.subject.clone()),
        plain_text: Set(c.plain_text.clone()),
        html_text: Set(c.html_text.clone()),
        template_json: Set(c.template_json.clone()),
        body_format: Set(c.body_format),
        query_string: Set(c.query_string.clone()),
        wysiwyg: Set(c.wysiwyg),
        lists: Set(c.lists.clone().filter(|_| is_set(&c.lists))),
        to_send_lists: Set(c.lists.clone().filter(|_| is_set(&c.lists))),
        lists_excl: Set(c.lists_excl.clone()),
        segs: Set(c.segs.clone()),
        segs_excl: Set(c.segs_excl.clone()),
        opens_tracking: Set(c.opens_tracking),
        links_tracking: Set(c.links_tracking),
        web_version_lang: Set(c.web_version_lang.clone()),
        recipients: Set(Some(0)),
        to_send: Set(Some(0)),
        campaign_stopped: Set(Some(0)),
        ignore_checks: Set(Some(0)),
        timeout_check: Set(Some(Utc::now().timestamp().to_string())),
        ..Default::default()
    }
    .insert(db)
    .await?;
    if let Err(e) =
        attachments::copy_all(uploads, Owner::Campaign(c.id), Owner::Campaign(copy.id)).await
    {
        tracing::warn!(error = %e, campaign = c.id, "failed to copy attachments");
    }
    Ok(copy)
}

/// Delete a campaign with its links, queue and tracking events (one
/// transaction), then its attachments. A campaign that is currently sending
/// must be stopped first.
pub async fn delete(
    db: &DatabaseConnection,
    actor: &Actor,
    uploads: &Path,
    id: i32,
) -> AppResult<()> {
    actor.require(Scope::CampaignsWrite)?;
    let row = authz::campaign(db, actor, id).await?;
    if status_of(&row) == CampaignStatus::Sending {
        return Err(AppError::Conflict(
            "Stop the campaign before deleting it".into(),
        ));
    }
    let txn = db.begin().await?;
    links::Entity::delete_many()
        .filter(links::Column::CampaignId.eq(id))
        .exec(&txn)
        .await?;
    queue::Entity::delete_many()
        .filter(queue::Column::CampaignId.eq(id))
        .exec(&txn)
        .await?;
    tracking_events::Entity::delete_many()
        .filter(tracking_events::Column::CampaignId.eq(id))
        .exec(&txn)
        .await?;
    crate::services::content_versions::delete_for(&txn, cvs::Owner::campaign(id)).await?;
    campaigns::Entity::delete_by_id(id).exec(&txn).await?;
    txn.commit().await?;
    attachments::delete_all(uploads, Owner::Campaign(id)).await;
    Ok(())
}

/// Parse a user-entered send time. Accepts RFC 3339 (`2026-12-24T09:00:00Z`,
/// with offset) or a naive local time (`2026-12-24T09:00[:SS]` or with a
/// space) interpreted in `tz`. Ambiguous local times (DST fall-back) take
/// the earlier instant; non-existent ones (DST gap) are rejected.
pub fn parse_send_at(raw: &str, tz: chrono_tz::Tz) -> AppResult<DateTime<Utc>> {
    let raw = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Ok(dt.with_timezone(&Utc));
    }
    let naive = [
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %H:%M:%S",
    ]
    .iter()
    .find_map(|f| chrono::NaiveDateTime::parse_from_str(raw, f).ok())
    .ok_or_else(|| AppError::validation("sendAt", "Enter a valid date and time"))?;
    match tz.from_local_datetime(&naive) {
        chrono::LocalResult::Single(d) => Ok(d.with_timezone(&Utc)),
        chrono::LocalResult::Ambiguous(a, _) => Ok(a.with_timezone(&Utc)),
        chrono::LocalResult::None => Err(AppError::validation(
            "sendAt",
            "This time does not exist in the selected timezone (daylight saving change)",
        )),
    }
}

pub fn parse_timezone(raw: &str) -> AppResult<chrono_tz::Tz> {
    raw.trim()
        .parse::<chrono_tz::Tz>()
        .map_err(|_| AppError::validation("timezone", "Unknown timezone"))
}

/// A schedule must be in the future (one minute of clock-skew slack) and
/// within five years.
pub fn validate_send_at(at: DateTime<Utc>, now: DateTime<Utc>) -> AppResult<()> {
    if at < now - chrono::Duration::seconds(60) {
        return Err(AppError::validation(
            "sendAt",
            "The send time is in the past",
        ));
    }
    if at > now + chrono::Duration::days(5 * 366) {
        return Err(AppError::validation(
            "sendAt",
            "The send time is too far in the future",
        ));
    }
    Ok(())
}

pub async fn schedule(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    audience: Audience,
    send_at: DateTime<Utc>,
    timezone: &str,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsSend)?;
    let row = authz::campaign(db, actor, id).await?;
    ensure_editable(&row)?;
    let tz = parse_timezone(timezone)?;
    validate_send_at(send_at, Utc::now())?;
    let audience = audience.normalized();
    if !audience.has_targets() {
        return Err(AppError::validation(
            "listIds",
            "Choose at least one list or segment",
        ));
    }
    validate_audience(db, row.app.unwrap_or_default(), &audience).await?;
    ensure_content(&row)?;
    let mut a: campaigns::ActiveModel = row.into();
    audience.apply(&mut a);
    a.send_date = Set(Some(send_at.timestamp().to_string()));
    a.timezone = Set(Some(tz.name().to_string()));
    let updated = a.update(db).await?;
    crate::services::scheduler::wake();
    Ok(updated)
}

pub async fn unschedule<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsSend)?;
    let row = authz::campaign(db, actor, id).await?;
    if status_of(&row) != CampaignStatus::Scheduled {
        return Err(AppError::Conflict("Campaign is not scheduled".into()));
    }
    let mut a: campaigns::ActiveModel = row.into();
    a.send_date = Set(None);
    a.timezone = Set(None);
    Ok(a.update(db).await?)
}

fn ensure_content(c: &campaigns::Model) -> AppResult<()> {
    use crate::services::email_content::{has_body, missing_body};
    if !has_body(
        c.body_format,
        c.html_text.as_deref(),
        c.plain_text.as_deref(),
    ) {
        return Err(missing_body(c.body_format, "The campaign"));
    }
    if c.subject.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(AppError::validation(
            "subject",
            "The campaign has no subject",
        ));
    }
    Ok(())
}

/// Charge `to_send` against the brand's monthly quota, or fail with a
/// VALIDATION error when it would exceed it. Atomic: the check and the
/// increment are one conditional UPDATE.
pub(crate) async fn charge_quota<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    to_send: i32,
) -> AppResult<()> {
    use sea_orm::sea_query::{Expr, ExprTrait, Func};

    // Check and charge the quota in one conditional UPDATE, so concurrent
    // sends can't both pass the check. Unlimited brands (NULL or negative
    // quota) match no row and aren't charged.
    let used_expr = || {
        Expr::expr(Func::coalesce([
            Expr::col(apps::Column::CurrentQuota),
            Expr::val(0),
        ]))
    };
    let charged = apps::Entity::update_many()
        .col_expr(apps::Column::CurrentQuota, used_expr().add(to_send))
        .filter(apps::Column::Id.eq(brand_id))
        .filter(apps::Column::AllocatedQuota.gte(0))
        .filter(
            used_expr()
                .add(to_send)
                .lte(Expr::col(apps::Column::AllocatedQuota)),
        )
        .exec(db)
        .await?
        .rows_affected
        == 1;
    if !charged {
        let fresh = apps::Entity::find_by_id(brand_id)
            .one(db)
            .await?
            .ok_or_else(|| AppError::not_found("brand"))?;
        let allocated = fresh.allocated_quota.unwrap_or(-1);
        if allocated >= 0 {
            let used = fresh.current_quota.unwrap_or(0);
            return Err(AppError::validation(
                "listIds",
                format!(
                    "Sending to {to_send} recipients exceeds the brand's monthly quota ({} left)",
                    std::cmp::max(allocated - used, 0)
                ),
            ));
        }
    }
    Ok(())
}

/// Claim a DRAFT/SCHEDULED campaign for sending: atomically flip it to
/// SENDING with `to_send` recipients and charge the brand quota, in one
/// transaction. Returns `Conflict` if another caller started it first.
pub(crate) async fn begin_send(
    db: &DatabaseConnection,
    campaign: &campaigns::Model,
    brand: &apps::Model,
    audience: &Audience,
    to_send: i32,
    keep_schedule: bool,
) -> AppResult<()> {
    use sea_orm::sea_query::Expr;

    let now = Utc::now().timestamp();
    let txn = db.begin().await?;

    charge_quota(&txn, brand.id, to_send).await?;

    let mut update = campaigns::Entity::update_many()
        .col_expr(Col::Sent, Expr::value(now.to_string()))
        .col_expr(Col::ToSend, Expr::value(to_send))
        .col_expr(Col::Recipients, Expr::value(0))
        .col_expr(Col::QuotaDeducted, Expr::value(to_send))
        .col_expr(Col::Errors, Expr::value(Option::<String>::None))
        .col_expr(Col::Lists, Expr::value(ids_csv(&audience.lists)))
        .col_expr(Col::ToSendLists, Expr::value(ids_csv(&audience.lists)))
        .col_expr(
            Col::ListsExcl,
            Expr::value(ids_csv(&audience.excluded_lists)),
        )
        .col_expr(Col::Segs, Expr::value(ids_csv(&audience.segments)))
        .col_expr(
            Col::SegsExcl,
            Expr::value(ids_csv(&audience.excluded_segments)),
        );
    if !keep_schedule {
        update = update
            .col_expr(Col::SendDate, Expr::value(Option::<String>::None))
            .col_expr(Col::Timezone, Expr::value(Option::<String>::None));
    }
    let res = update
        .filter(Col::Id.eq(campaign.id))
        .filter(
            Condition::any()
                .add(status_condition(CampaignStatus::Draft))
                .add(status_condition(CampaignStatus::Scheduled)),
        )
        .exec(&txn)
        .await?;
    if res.rows_affected != 1 {
        txn.rollback().await?;
        return Err(AppError::Conflict("Campaign was already sent".into()));
    }
    txn.commit().await?;
    Ok(())
}

/// Send to `audience` right away (the scheduler picks it up immediately).
pub async fn send_now(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    audience: Audience,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsSend)?;
    let row = authz::campaign(db, actor, id).await?;
    ensure_editable(&row)?;
    ensure_content(&row)?;
    let brand_id = row.app.unwrap_or_default();
    let brand = authz::brand(db, actor, brand_id).await?;
    let audience = audience.normalized();
    if !audience.has_targets() {
        return Err(AppError::validation(
            "listIds",
            "Choose at least one list or segment",
        ));
    }
    validate_audience(db, brand_id, &audience).await?;
    let n = resolve_recipients(db, &brand, &audience).await?.len() as i32;
    if n == 0 {
        return Err(AppError::validation(
            "listIds",
            "The audience has no active subscribers",
        ));
    }
    begin_send(db, &row, &brand, &audience, n, false).await?;
    crate::services::scheduler::wake();
    reload(db, id).await
}

/// Stop a campaign that is currently sending.
pub async fn stop<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<campaigns::Model> {
    actor.require(Scope::CampaignsSend)?;
    let row = authz::campaign(db, actor, id).await?;
    if status_of(&row) != CampaignStatus::Sending {
        return Err(AppError::Conflict("Campaign is not sending".into()));
    }
    campaigns::Entity::update_many()
        .col_expr(Col::CampaignStopped, sea_orm::sea_query::Expr::value(1i16))
        .filter(Col::Id.eq(id))
        .exec(db)
        .await?;
    reload(db, id).await
}

/// Save the campaign's content as a new template of the same brand.
pub async fn save_as_template(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    name: &str,
) -> AppResult<template::Model> {
    actor.require_all(&[Scope::CampaignsRead, Scope::TemplatesWrite])?;
    let c = authz::campaign(db, actor, id).await?;
    crate::services::templates::create(
        db,
        actor,
        c.app.unwrap_or_default(),
        crate::services::templates::TemplateInput {
            name: name.to_string(),
            html_text: c.html_text,
            plain_text: c.plain_text,
            template_json: c.template_json,
            format: c.body_format,
            from_name: c.from_name,
            from_email: c.from_email,
            reply_to: c.reply_to,
        },
    )
    .await
}

// ── Attachments ─────────────────────────────────────────────────────────────

pub async fn attachments<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
) -> AppResult<Vec<StoredAttachment>> {
    actor.require(Scope::CampaignsRead)?;
    authz::campaign(db, actor, id).await?;
    Ok(attachments::list(uploads, Owner::Campaign(id)).await)
}

/// Validate an upload against the brand's allowed extensions and limits.
pub(crate) async fn check_attachment(
    brand: &apps::Model,
    uploads: &Path,
    owner: Owner,
    filename: &str,
    bytes: &[u8],
) -> AppResult<()> {
    if filename.trim().is_empty() {
        return Err(AppError::validation("file", "The file needs a name"));
    }
    if bytes.is_empty() {
        return Err(AppError::validation("file", "The file is empty"));
    }
    if bytes.len() > attachments::MAX_ATTACHMENT_BYTES {
        return Err(AppError::validation("file", "The file is larger than 5 MB"));
    }
    if !attachments::extension_allowed(brand.allowed_attachments.as_deref(), filename) {
        return Err(AppError::validation(
            "file",
            format!(
                "This file type is not allowed (allowed: {})",
                brand.allowed_attachments.as_deref().unwrap_or("")
            ),
        ));
    }
    let existing = attachments::list(uploads, owner).await;
    let safe = attachments::sanitize_filename(filename);
    if existing.len() >= attachments::MAX_ATTACHMENTS
        && !existing.iter().any(|a| a.filename == safe)
    {
        return Err(AppError::validation(
            "file",
            format!("At most {} attachments", attachments::MAX_ATTACHMENTS),
        ));
    }
    Ok(())
}

pub async fn upload_attachment<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
    filename: &str,
    bytes: &[u8],
) -> AppResult<Vec<StoredAttachment>> {
    actor.require(Scope::CampaignsWrite)?;
    let c = authz::campaign(db, actor, id).await?;
    ensure_editable(&c)?;
    let brand = authz::brand(db, actor, c.app.unwrap_or_default()).await?;
    let owner = Owner::Campaign(id);
    check_attachment(&brand, uploads, owner, filename, bytes).await?;
    attachments::save(uploads, owner, filename, bytes).await?;
    Ok(attachments::list(uploads, owner).await)
}

pub async fn delete_attachment<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
    filename: &str,
) -> AppResult<Vec<StoredAttachment>> {
    actor.require(Scope::CampaignsWrite)?;
    let c = authz::campaign(db, actor, id).await?;
    ensure_editable(&c)?;
    let owner = Owner::Campaign(id);
    attachments::delete(uploads, owner, filename).await?;
    Ok(attachments::list(uploads, owner).await)
}

/// Read one attachment for download.
pub async fn read_attachment<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
    filename: &str,
) -> AppResult<(Vec<u8>, String)> {
    actor.require(Scope::CampaignsRead)?;
    authz::campaign(db, actor, id).await?;
    attachments::read(uploads, Owner::Campaign(id), filename)
        .await
        .ok_or_else(|| AppError::not_found("attachment"))
}

// ── Import ──────────────────────────────────────────────────────────────────

/// Fetch remote HTML for import (SSRF-guarded).
pub async fn fetch_html_from_url<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    url: &str,
) -> AppResult<String> {
    actor.require(Scope::CampaignsWrite)?;
    authz::brand(db, actor, brand_id).await?;
    remote_fetch::fetch_html_for_import(url, "url").await
}

/// Decode an uploaded `.html` file.
pub fn read_html_upload(actor: &Actor, bytes: &[u8]) -> AppResult<String> {
    actor.require(Scope::CampaignsWrite)?;
    if bytes.len() > remote_fetch::MAX_BODY_BYTES {
        return Err(AppError::validation("file", "The file is larger than 5 MB"));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| AppError::validation("file", "The file is not UTF-8 text"))?;
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Err(AppError::validation("file", "The file is empty"));
    }
    Ok(text.to_string())
}

/// Compile MJML to HTML with mrml.
pub fn compile_mjml(actor: &Actor, mjml: &str) -> AppResult<String> {
    let _ = actor;
    if mjml.len() > remote_fetch::MAX_BODY_BYTES {
        return Err(AppError::validation("mjml", "The document is too large"));
    }
    let parsed = mrml::parse(mjml).map_err(|e| AppError::validation("mjml", e.to_string()))?;
    let opts = mrml::prelude::render::RenderOptions::default();
    parsed
        .element
        .render(&opts)
        .map_err(|e| AppError::validation("mjml", e.to_string()))
}

// ── Link checks ─────────────────────────────────────────────────────────────

/// Every distinct `href` in `html`, in document order.
pub fn extract_links(html: &str) -> Vec<String> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r#"(?i)href\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("valid regex")
    });
    let mut seen = HashSet::new();
    re.captures_iter(html)
        .filter_map(|c| c.get(1).or_else(|| c.get(2)))
        .map(|m| html_escape::decode_html_entities(m.as_str().trim()).into_owned())
        .filter(|h| seen.insert(h.clone()))
        .collect()
}

/// Links that need no network check: personalization tags, anchors,
/// `mailto:`/`tel:`/`sms:`.
fn is_skippable_link(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    (href.contains('[') && href.contains(']'))
        || (lower.starts_with('#') && href.len() > 1)
        || lower.starts_with("mailto:")
        || lower.starts_with("tel:")
        || lower.starts_with("sms:")
}

/// Syntactically suspicious hrefs: empty, `#`, or not absolute http(s).
pub fn check_broken_links(html: &str) -> Vec<String> {
    extract_links(html)
        .into_iter()
        .filter(|h| !is_skippable_link(h))
        .filter(|h| {
            let l = h.to_ascii_lowercase();
            !(l.starts_with("http://") || l.starts_with("https://"))
        })
        .take(50)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    Ok,
    Broken,
    Unreachable,
}

#[derive(Debug, Clone)]
pub struct LinkCheck {
    pub url: String,
    pub state: LinkState,
    pub http_status: Option<u16>,
}

pub fn classify_status(status: u16) -> LinkState {
    if (200..400).contains(&status) || status == 401 || status == 429 {
        LinkState::Ok
    } else {
        LinkState::Broken
    }
}

/// Check every link of the campaign: malformed links are BROKEN, http(s)
/// links are probed (SSRF-guarded, max 50, 8 concurrent).
pub async fn check_links<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<Vec<LinkCheck>> {
    use async_graphql::futures_util::{StreamExt, stream};

    actor.require(Scope::CampaignsRead)?;
    let c = authz::campaign(db, actor, id).await?;
    // Links of every part the format sends, HTML first, de-duplicated.
    let mut links: Vec<String> = Vec::new();
    if c.body_format.has_html() {
        links.extend(extract_links(c.html_text.as_deref().unwrap_or_default()));
    }
    if c.body_format.has_text() {
        // The text actually sent (generated from the HTML when none is stored).
        let (_, text) = crate::services::email_content::sendable(
            c.body_format,
            c.html_text.as_deref(),
            c.plain_text.as_deref(),
        );
        links.extend(
            crate::services::plain_text::find_urls(&text)
                .into_iter()
                .map(|r| text[r].to_string()),
        );
    }
    let mut seen = std::collections::HashSet::new();
    let links: Vec<String> = links
        .into_iter()
        .filter(|h| !is_skippable_link(h) && seen.insert(h.clone()))
        .take(50)
        .collect();
    let timeout = std::time::Duration::from_secs(8);
    let checks = stream::iter(links)
        .map(|url| async move {
            let l = url.to_ascii_lowercase();
            if !(l.starts_with("http://") || l.starts_with("https://")) {
                return LinkCheck {
                    url,
                    state: LinkState::Broken,
                    http_status: None,
                };
            }
            match remote_fetch::probe(&url, timeout).await {
                Ok(status) => LinkCheck {
                    state: classify_status(status),
                    http_status: Some(status),
                    url,
                },
                Err(remote_fetch::FetchError::Scheme | remote_fetch::FetchError::InvalidUrl) => {
                    LinkCheck {
                        url,
                        state: LinkState::Broken,
                        http_status: None,
                    }
                }
                Err(_) => LinkCheck {
                    url,
                    state: LinkState::Unreachable,
                    http_status: None,
                },
            }
        })
        .buffered(8)
        .collect::<Vec<_>>()
        .await;
    Ok(checks)
}

// ── Test sends ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct TestEmail {
    pub brand_id: i32,
    pub recipients: Vec<String>,
    pub subject: String,
    pub html: String,
    pub plain_text: Option<String>,
    pub format: EmailFormat,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub campaign_id: Option<i32>,
    pub ares_email_id: Option<i32>,
    pub list_id: Option<i32>,
}

pub const MAX_TEST_RECIPIENTS: usize = 5;

/// Validate and normalise test recipients (1..=5 valid, de-duplicated).
pub fn test_recipients(raw: &[String]) -> AppResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for r in raw {
        for part in r.split([',', ';']) {
            let e = part.trim();
            if e.is_empty() {
                continue;
            }
            if !is_valid_email(e) {
                return Err(AppError::validation(
                    "recipients",
                    format!("Invalid email address: {e}"),
                ));
            }
            if !out.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                out.push(e.to_string());
            }
        }
    }
    if out.is_empty() {
        return Err(AppError::validation(
            "recipients",
            "Add at least one recipient",
        ));
    }
    if out.len() > MAX_TEST_RECIPIENTS {
        return Err(AppError::validation(
            "recipients",
            format!("At most {MAX_TEST_RECIPIENTS} recipients"),
        ));
    }
    Ok(out)
}

/// Send a personalised test email through the brand's mailer.
pub async fn send_test_email(
    db: &DatabaseConnection,
    actor: &Actor,
    uploads: &Path,
    app_url: &str,
    t: TestEmail,
) -> AppResult<()> {
    // Sends real email (to test addresses): editing rights on the source.
    if t.ares_email_id.is_some() {
        actor.require(Scope::AutorespondersWrite)?;
    } else {
        actor.require(Scope::CampaignsWrite)?;
    }
    let brand = authz::brand(db, actor, t.brand_id).await?;
    let recipients = test_recipients(&t.recipients)?;
    if !crate::services::email_content::has_body(t.format, Some(&t.html), t.plain_text.as_deref()) {
        return Err(crate::services::email_content::missing_body(
            t.format,
            "The email",
        ));
    }

    let mut from_name = opt_trim(t.from_name).or(brand.from_name.clone());
    let mut from_email = opt_trim(t.from_email).or(brand.from_email.clone());
    let mut reply_to = opt_trim(t.reply_to);
    let mut files = Vec::new();
    let mut campaign_id = 0;
    let mut title = String::new();
    let mut audience_lists: Vec<i32> = Vec::new();

    if let Some(cid) = t.campaign_id {
        let c = authz::campaign(db, actor, cid).await?;
        if c.app != Some(brand.id) {
            return Err(AppError::not_found(format!("campaign {cid}")));
        }
        from_name = c.from_name.clone().or(from_name);
        from_email = c.from_email.clone().or(from_email);
        reply_to = c.reply_to.clone().or(reply_to);
        files = attachments::load(uploads, Owner::Campaign(cid)).await;
        campaign_id = cid;
        title = c.title.clone().unwrap_or_default();
        audience_lists = Audience::of(&c).lists;
    }
    if let Some(eid) = t.ares_email_id {
        let (e, _, list) = authz::autoresponder_email(db, actor, eid).await?;
        if list.app != Some(brand.id) {
            return Err(AppError::not_found(format!("autoresponder email {eid}")));
        }
        from_name = e.from_name.clone().or(from_name);
        from_email = e.from_email.clone().or(from_email);
        reply_to = e.reply_to.clone().or(reply_to);
        files = attachments::load(uploads, Owner::AresEmail(eid)).await;
        audience_lists = vec![list.id];
    }

    let from_email = from_email
        .filter(|e| is_valid_email(e))
        .ok_or_else(|| AppError::validation("fromEmail", "Set a valid sender address"))?;
    let reply_to = reply_to.unwrap_or_else(|| from_email.clone());

    // Personalisation source: per recipient, their subscriber row on the
    // given list (or the campaign's audience lists / the autoresponder's
    // list); sample data otherwise.
    let lists = test_lists(db, actor, &brand, t.list_id, &audience_lists).await?;
    let (html, plain) =
        crate::services::email_content::sendable(t.format, Some(&t.html), t.plain_text.as_deref());
    personalization::validate_email(
        t.format.has_html().then_some(html.as_str()),
        t.format.has_text().then_some(plain.as_str()),
        Some(&t.subject),
    )?;

    let prefix = brand
        .test_email_prefix
        .clone()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| "[TEST]".to_string());
    let mailer = crate::services::scheduler::mailer_for(db, Some(&brand)).await;
    let subject_tpl = personalization::Prepared::new(&t.subject);
    let html_tpl = personalization::Prepared::new(&html);
    let plain_tpl = personalization::Prepared::new(&plain);
    let mut segments =
        personalization::SegmentCache::for_bodies(&[&subject_tpl, &html_tpl, &plain_tpl]);
    for to in recipients {
        let found = test_subscriber(db, &to, &lists).await?;
        let (sub, list) = match &found {
            Some((s, l)) => (s.clone(), Some(l)),
            None => (
                personalization::sample_subscriber(
                    Some(&to),
                    lists
                        .first()
                        .and_then(|l| l.custom_fields.as_deref())
                        .unwrap_or(""),
                ),
                lists.first(),
            ),
        };
        let list_id = list.map_or(0, |l| l.id);
        let segs = if found.is_some() {
            segments.segments_of(db, list_id, sub.id).await
        } else {
            Vec::new()
        };
        let mut ctx = Context::build(
            &sub,
            list_id,
            campaign_id,
            list.and_then(|l| l.custom_fields.as_deref()).unwrap_or(""),
            app_url,
        )
        .with_brand(brand.app_name.clone().unwrap_or_default())
        .with_list(list.and_then(|l| l.name.clone()).unwrap_or_default())
        .with_segments(segs);
        let subject = personalization::render_text(&subject_tpl, &ctx);
        ctx = ctx.with_campaign(subject.clone(), title.clone());
        // Same headers as a real send, so tests show what recipients get.
        let headers = ctx
            .list_unsubscribe_headers(&crate::services::embed::effective_base_url(&brand, app_url));
        let email = OutboundEmail {
            from_name: from_name.clone().unwrap_or_default(),
            from_email: from_email.clone(),
            to_email: to.clone(),
            to_name: None,
            reply_to: reply_to.clone(),
            subject: format!("{} {}", prefix.trim(), subject),
            html: personalization::render_prepared(&html_tpl, &ctx),
            plain: personalization::render_text(&plain_tpl, &ctx),
            attachments: files.clone(),
            headers,
            format: t.format,
            ..Default::default()
        };
        mailer.send(email).await.map_err(|e| {
            tracing::warn!(error = %e, "test send failed");
            AppError::BadRequest(format!("Sending failed: {e}"))
        })?;
    }
    Ok(())
}

/// Lists whose subscribers personalise a test send: `list_id` when given
/// (checked to belong to the brand), else the campaign's audience lists or
/// the autoresponder's list (restricted to the brand).
async fn test_lists(
    db: &DatabaseConnection,
    actor: &Actor,
    brand: &apps::Model,
    list_id: Option<i32>,
    fallback: &[i32],
) -> AppResult<Vec<lists::Model>> {
    if let Some(lid) = list_id {
        let list = authz::list(db, actor, lid).await?;
        if list.app != Some(brand.id) {
            return Err(AppError::not_found(format!("list {lid}")));
        }
        return Ok(vec![list]);
    }
    if fallback.is_empty() {
        return Ok(Vec::new());
    }
    Ok(lists::Entity::find()
        .filter(lists::Column::Id.is_in(fallback.iter().copied()))
        .filter(lists::Column::App.eq(brand.id))
        .order_by_asc(lists::Column::Id)
        .all(db)
        .await?)
}

/// The subscriber row of `email` on the first of `lists` that has one.
async fn test_subscriber(
    db: &DatabaseConnection,
    email: &str,
    lists: &[lists::Model],
) -> AppResult<Option<(subscribers::Model, lists::Model)>> {
    if lists.is_empty() {
        return Ok(None);
    }
    let rows = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(email))
        .filter(subscribers::Column::List.is_in(lists.iter().map(|l| l.id)))
        .order_by_asc(subscribers::Column::Id)
        .all(db)
        .await?;
    Ok(lists.iter().find_map(|l| {
        rows.iter()
            .find(|s| s.list == Some(l.id))
            .map(|s| (s.clone(), l.clone()))
    }))
}

// ── Web version ─────────────────────────────────────────────────────────────

/// Public "view in browser" page (`/w/:campaign/:subscriber`), personalised
/// for the subscriber. Token-gated rather than actor-checked: the opaque
/// tokens come from the email itself. Drafts and scheduled campaigns are
/// never shown; a subscriber outside the campaign's brand (or token `0`)
/// gets a generic rendering.
pub async fn web_version(
    db: &DatabaseConnection,
    app_url: &str,
    campaign_id: i32,
    subscriber_id: i32,
) -> AppResult<String> {
    use crate::database::entities::lists;
    let c = reload(db, campaign_id).await?;
    if matches!(
        status_of(&c),
        CampaignStatus::Draft | CampaignStatus::Scheduled
    ) {
        return Err(AppError::not_found(format!("campaign {campaign_id}")));
    }
    let mut sub = None;
    let mut list_fields = String::new();
    let mut list_name = String::new();
    if subscriber_id > 0
        && let Some(s) = subscribers::Entity::find_by_id(subscriber_id)
            .one(db)
            .await?
        && let Some(l) = lists::Entity::find_by_id(s.list.unwrap_or_default())
            .one(db)
            .await?
        && l.app == c.app
    {
        list_fields = l.custom_fields.unwrap_or_default();
        list_name = l.name.unwrap_or_default();
        sub = Some(s);
    }
    let segments = match &sub {
        Some(s) => {
            personalization::SegmentCache::enabled()
                .segments_of(db, s.list.unwrap_or(0), s.id)
                .await
        }
        None => Vec::new(),
    };
    let brand_name = match c.app {
        Some(id) => crate::database::entities::apps::Entity::find_by_id(id)
            .one(db)
            .await?
            .and_then(|b| b.app_name),
        None => None,
    };
    let sub = sub.unwrap_or_else(|| crate::services::preview::dummy_subscriber("", ""));
    let ctx = Context::build(&sub, sub.list.unwrap_or(0), c.id, &list_fields, app_url)
        .with_brand(brand_name.unwrap_or_default())
        .with_list(list_name)
        .with_segments(segments);
    let ctx = ctx.clone().with_campaign(
        personalization::render(c.subject.as_deref().unwrap_or(""), &ctx),
        c.title.clone().unwrap_or_default(),
    );
    if !c.body_format.has_html() {
        let text = c.plain_text.unwrap_or_default();
        return Ok(crate::services::plain_text::to_web_html(
            &personalization::render_text(&personalization::Prepared::new(&text), &ctx),
        ));
    }
    let html = c
        .html_text
        .filter(|h| !h.trim().is_empty())
        .unwrap_or_else(|| "<p>No content.</p>".into());
    Ok(personalization::render(&html, &ctx))
}

// ── CSV export ──────────────────────────────────────────────────────────────

/// Every campaign of a brand (for the `/files/brands/{id}/campaigns.csv`
/// export), newest first.
pub async fn export_brand_csv<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
) -> AppResult<Vec<u8>> {
    actor.require(Scope::CampaignsRead)?;
    authz::brand(db, actor, brand_id).await?;
    let rows = campaigns::Entity::find()
        .filter(Col::App.eq(brand_id))
        .order_by_desc(Col::Id)
        .all(db)
        .await?;
    let mut w = crate::utils::csv::SafeWriter::new();
    w.record([
        "title",
        "subject",
        "status",
        "sent_at",
        "recipients",
        "unique_opens",
        "unique_clicks",
    ])?;
    for c in rows {
        let s = crate::services::reports::quick_stats(db, &c).await?;
        w.record([
            c.title.clone().unwrap_or_default(),
            c.subject.clone().unwrap_or_default(),
            format!("{:?}", status_of(&c)).to_uppercase(),
            sent_at(&c).map(|d| d.to_rfc3339()).unwrap_or_default(),
            c.recipients.unwrap_or(0).to_string(),
            s.unique_opens.to_string(),
            s.unique_clicks.to_string(),
        ])?;
    }
    w.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camp() -> campaigns::Model {
        campaigns::Model {
            id: 1,
            user_id: None,
            app: Some(1),
            from_name: None,
            from_email: None,
            reply_to: None,
            title: None,
            label: None,
            subject: None,
            plain_text: None,
            html_text: None,
            body_format: EmailFormat::Both,
            query_string: None,
            sent: None,
            to_send: None,
            to_send_lists: None,
            recipients: None,

            errors: None,
            wysiwyg: None,
            timeout_check: None,
            lists: None,
            lists_excl: None,
            segs: None,
            segs_excl: None,
            timezone: None,
            send_date: None,
            bounce_setup: None,
            complaint_setup: None,
            opens_tracking: None,
            links_tracking: None,
            quota_deducted: None,
            web_version_lang: None,
            campaign_stopped: None,
            ignore_checks: None,
            template_json: None,
        }
    }

    #[test]
    fn status_derivation() {
        let mut c = camp();
        assert_eq!(status_of(&c), CampaignStatus::Draft);
        c.sent = Some(String::new());
        c.send_date = Some("0".into());
        assert_eq!(status_of(&c), CampaignStatus::Draft);
        c.send_date = Some("1893456000".into());
        c.timezone = Some("Europe/Paris".into());
        assert_eq!(status_of(&c), CampaignStatus::Scheduled);
        c.sent = Some("1893456000".into());
        c.to_send = Some(10);
        c.recipients = Some(3);
        assert_eq!(status_of(&c), CampaignStatus::Sending);
        c.recipients = Some(10);
        assert_eq!(status_of(&c), CampaignStatus::Sent);
        c.to_send = None;
        c.recipients = None;
        assert_eq!(status_of(&c), CampaignStatus::Sent);
        c.campaign_stopped = Some(1);
        assert_eq!(status_of(&c), CampaignStatus::Stopped);
    }

    #[test]
    fn editable_only_before_sending() {
        let mut c = camp();
        assert!(ensure_editable(&c).is_ok());
        c.send_date = Some("1893456000".into());
        assert!(ensure_editable(&c).is_ok());
        c.sent = Some("1893456000".into());
        c.to_send = Some(5);
        assert!(matches!(ensure_editable(&c), Err(AppError::Conflict(_))));
        c.recipients = Some(5);
        assert!(matches!(ensure_editable(&c), Err(AppError::Conflict(_))));
    }

    #[test]
    fn status_condition_compiles_to_sql() {
        use sea_orm::{DbBackend, QueryTrait};
        for s in [
            CampaignStatus::Draft,
            CampaignStatus::Scheduled,
            CampaignStatus::Sending,
            CampaignStatus::Sent,
            CampaignStatus::Stopped,
        ] {
            let sql = campaigns::Entity::find()
                .filter(status_condition(s))
                .build(DbBackend::Postgres)
                .to_string();
            assert!(sql.contains("WHERE"), "{s:?}: {sql}");
        }
        let sql = campaigns::Entity::find()
            .filter(status_condition(CampaignStatus::Sending))
            .build(DbBackend::Postgres)
            .to_string();
        let where_clause = sql.split(" WHERE ").nth(1).unwrap();
        assert_eq!(
            where_clause,
            "(\"campaign_stopped\" IS NULL OR \"campaign_stopped\" <> 1) \
             AND (\"sent\" IS NOT NULL AND \"sent\" <> '' AND \"sent\" <> '0') \
             AND COALESCE(\"recipients\", 0) < COALESCE(\"to_send\", 0)"
        );
        let sql = campaigns::Entity::find()
            .filter(status_condition(CampaignStatus::Draft))
            .build(DbBackend::Postgres)
            .to_string();
        assert_eq!(
            sql.split(" WHERE ").nth(1).unwrap(),
            "(\"campaign_stopped\" IS NULL OR \"campaign_stopped\" <> 1) \
             AND (\"sent\" IS NULL OR \"sent\" = '' OR \"sent\" = '0') \
             AND (\"send_date\" IS NULL OR \"send_date\" = '' OR \"send_date\" = '0')"
        );
    }

    #[test]
    fn audience_roundtrip() {
        let mut c = camp();
        c.lists = Some("3,1,1,x,0".into());
        c.segs_excl = Some("9".into());
        let a = Audience::of(&c);
        assert_eq!(a.lists, vec![1, 3]);
        assert_eq!(a.excluded_segments, vec![9]);
        assert!(a.has_targets());
        assert_eq!(ids_csv(&a.lists).as_deref(), Some("1,3"));
        assert_eq!(ids_csv(&[]), None);
        let n = Audience {
            lists: vec![2, 2, -1, 1],
            ..Default::default()
        }
        .normalized();
        assert_eq!(n.lists, vec![1, 2]);
        // Legacy rows kept the audience only in `to_send_lists`.
        let mut c = camp();
        c.to_send_lists = Some("4".into());
        assert_eq!(Audience::of(&c).lists, vec![4]);
    }

    #[test]
    fn schedule_time_parsing() {
        let paris: chrono_tz::Tz = "Europe/Paris".parse().unwrap();
        let utc = chrono_tz::UTC;
        assert_eq!(
            parse_send_at("2026-12-24T09:00:00Z", paris)
                .unwrap()
                .to_rfc3339(),
            "2026-12-24T09:00:00+00:00"
        );
        assert_eq!(
            parse_send_at("2026-12-24T09:00:00+02:00", utc)
                .unwrap()
                .to_rfc3339(),
            "2026-12-24T07:00:00+00:00"
        );
        // Naive local time in winter (UTC+1).
        assert_eq!(
            parse_send_at("2026-12-24T09:00", paris)
                .unwrap()
                .to_rfc3339(),
            "2026-12-24T08:00:00+00:00"
        );
        assert_eq!(
            parse_send_at("2026-07-01 09:00:30", paris)
                .unwrap()
                .to_rfc3339(),
            "2026-07-01T07:00:30+00:00"
        );
        // DST gap: 2026-03-29 02:30 doesn't exist in Paris.
        assert!(parse_send_at("2026-03-29T02:30", paris).is_err());
        // DST overlap: earlier instant (UTC+2).
        assert_eq!(
            parse_send_at("2026-10-25T02:30", paris)
                .unwrap()
                .to_rfc3339(),
            "2026-10-25T00:30:00+00:00"
        );
        assert!(parse_send_at("tomorrow", paris).is_err());
        assert!(parse_timezone("Mars/Olympus").is_err());
        assert_eq!(parse_timezone(" Asia/Tokyo ").unwrap().name(), "Asia/Tokyo");

        let now = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        assert!(validate_send_at(now + chrono::Duration::hours(1), now).is_ok());
        assert!(validate_send_at(now - chrono::Duration::seconds(30), now).is_ok());
        assert!(validate_send_at(now - chrono::Duration::hours(1), now).is_err());
        assert!(validate_send_at(now + chrono::Duration::days(3000), now).is_err());
    }

    #[test]
    fn email_validation() {
        assert!(is_valid_email("a@b.co"));
        assert!(is_valid_email(" first.last+tag@sub.example.com "));
        assert!(!is_valid_email("nope"));
        assert!(!is_valid_email("a@b"));
        assert!(!is_valid_email("a b@c.com"));
        assert!(!is_valid_email("@c.com"));
        assert!(!is_valid_email("a@.com"));
        assert!(
            test_recipients(&["a@b.co, c@d.co".into(), "A@B.co".into()])
                .unwrap()
                .len()
                == 2
        );
        assert!(test_recipients(&[]).is_err());
        assert!(test_recipients(&["x".into()]).is_err());
        let six: Vec<String> = (0..6).map(|i| format!("u{i}@x.io")).collect();
        assert!(test_recipients(&six).is_err());
    }

    #[test]
    fn link_extraction_and_classification() {
        let html = r##"<a href="https://a.com/x?a=1&amp;b=2">A</a>
            <a href='http://b.com'>B</a><a href="https://a.com/x?a=1&amp;b=2">dup</a>
            <a href="[unsubscribe]">u</a><a href="#top">t</a><a href="#">bad</a>
            <a href="">empty</a><a href="www.c.com">c</a><a href="mailto:x@y.z">m</a>"##;
        let links = extract_links(html);
        assert_eq!(links[0], "https://a.com/x?a=1&b=2");
        assert_eq!(links.len(), 8);
        let broken = check_broken_links(html);
        assert_eq!(
            broken,
            vec!["#".to_string(), "".to_string(), "www.c.com".to_string()]
        );
        assert_eq!(classify_status(200), LinkState::Ok);
        assert_eq!(classify_status(301), LinkState::Ok);
        assert_eq!(classify_status(404), LinkState::Broken);
        assert_eq!(classify_status(500), LinkState::Broken);
    }

    #[test]
    fn read_upload_and_mjml() {
        let a = Actor::system();
        assert_eq!(
            read_html_upload(&a, "\u{feff}<p>x</p>".as_bytes()).unwrap(),
            "<p>x</p>"
        );
        assert!(read_html_upload(&a, b"").is_err());
        assert!(read_html_upload(&a, &[0xff, 0xfe, 0x00]).is_err());
        let html = compile_mjml(
            &a,
            "<mjml><mj-body><mj-section><mj-column><mj-text>Hi</mj-text></mj-column></mj-section></mj-body></mjml>",
        )
        .unwrap();
        assert!(html.contains("Hi"));
        assert!(compile_mjml(&a, "<mjml><mj-body><mj-nope>").is_err());
    }
}

#[cfg(test)]
mod quota_tests {
    use super::*;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set};

    /// Concurrent sends can't overdraw the quota. Needs
    /// `MAILER_TEST_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_quota_charge_is_atomic() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let brand = |quota: i32| apps::ActiveModel {
            app_name: Set(Some("Quota".into())),
            allocated_quota: Set(Some(quota)),
            current_quota: Set(Some(0)),
            ..Default::default()
        };
        let limited = brand(10).insert(&db).await.unwrap();
        let results = futures_join(
            (0..8)
                .map(|_| {
                    let db = db.clone();
                    tokio::spawn(async move { charge_quota(&db, limited.id, 3).await })
                })
                .collect(),
        )
        .await;
        let ok = results.iter().filter(|r| r.is_ok()).count();
        assert_eq!(ok, 3, "{results:?}");
        assert!(
            results
                .iter()
                .filter_map(|r| r.as_ref().err())
                .all(|e| matches!(e, AppError::Validation { .. }))
        );
        let fresh = apps::Entity::find_by_id(limited.id)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(fresh.current_quota, Some(9));

        // Unlimited brands are never refused (nor charged).
        let unlimited = brand(-1).insert(&db).await.unwrap();
        charge_quota(&db, unlimited.id, 1_000_000).await.unwrap();
        for id in [limited.id, unlimited.id] {
            apps::Entity::delete_by_id(id).exec(&db).await.unwrap();
        }
    }

    async fn futures_join(
        handles: Vec<tokio::task::JoinHandle<AppResult<()>>>,
    ) -> Vec<AppResult<()>> {
        let mut out = Vec::new();
        for h in handles {
            out.push(h.await.unwrap());
        }
        out
    }
}

#[cfg(test)]
mod format_db_tests {
    use super::*;
    use crate::auth::{ActorKind, BrandScope, ScopeSet};
    use crate::database::entities::{links, login};
    use crate::services::content_versions as cv;
    use crate::services::personalization::{self as p, LinkCache};
    use crate::services::templates::{self as tpl, TemplateInput};
    use sea_orm::{ActiveModelTrait, ActiveValue::Set};

    /// Body formats end to end against Postgres. Needs
    /// `MAILER_TEST_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_body_format_flows_and_shared_links() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let user = login::ActiveModel {
            name: Set(Some("Fmt".into())),
            username: Set(Some(format!(
                "fmt-{}@example.com",
                Utc::now().timestamp_nanos_opt().unwrap_or_default()
            ))),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let actor = Actor {
            user_id: user.id,
            owner_id: user.id,
            kind: ActorKind::ApiKey,
            scope: BrandScope::Owned,
            scopes: ScopeSet::all(),
            account_owner: true,
        };
        let brand = apps::ActiveModel {
            user_id: Set(Some(user.id)),
            app_name: Set(Some("Formats".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();

        // Rows written without a format read as `both` (migration default).
        let legacy = campaigns::ActiveModel {
            app: Set(Some(brand.id)),
            html_text: Set(Some("<p>Hi</p>".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        assert_eq!(legacy.body_format, EmailFormat::Both);

        // Template (plain) → campaign → duplicate keep the format.
        let t = tpl::create(
            &db,
            &actor,
            brand.id,
            TemplateInput {
                name: "Plain".into(),
                plain_text: Some("Hello https://a.test/post".into()),
                format: EmailFormat::Plain,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(t.body_format, EmailFormat::Plain);
        assert_eq!(t.html_text, None);
        let c = create(
            &db,
            &actor,
            brand.id,
            CreateCampaign {
                title: "T".into(),
                subject: "S".into(),
                from_name: "F".into(),
                from_email: "f@example.com".into(),
                reply_to: "f@example.com".into(),
                template_id: Some(t.id),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(c.body_format, EmailFormat::Plain);
        ensure_content(&c).unwrap();
        let copy = duplicate(&db, &actor, &std::env::temp_dir(), c.id)
            .await
            .unwrap();
        assert_eq!(copy.body_format, EmailFormat::Plain);

        // A plain campaign without text isn't ready.
        let (empty, _) = update_content_with(
            &db,
            &actor,
            copy.id,
            EmailContent {
                plain_text: Some("  ".into()),
                format: EmailFormat::Plain,
                ..Default::default()
            },
            cv::VersionMode::Auto,
        )
        .await
        .unwrap();
        assert!(ensure_content(&empty).is_err());

        // Switching to `both` keeps going; restoring the plain version
        // brings the format back.
        let (_, plain_version) = update_content_with(
            &db,
            &actor,
            c.id,
            EmailContent {
                plain_text: Some("Hello again".into()),
                format: EmailFormat::Plain,
                ..Default::default()
            },
            cv::VersionMode::Explicit { label: None },
        )
        .await
        .unwrap();
        let (both, _) = update_content_with(
            &db,
            &actor,
            c.id,
            EmailContent {
                html: "<p>Designed</p>".into(),
                format: EmailFormat::Both,
                ..Default::default()
            },
            cv::VersionMode::Explicit { label: None },
        )
        .await
        .unwrap();
        assert_eq!(both.body_format, EmailFormat::Both);
        assert_eq!(both.plain_text.as_deref(), Some("Designed"));
        cv::restore(&db, &actor, plain_version.id).await.unwrap();
        let restored = authz::campaign(&db, &actor, c.id).await.unwrap();
        assert_eq!(restored.body_format, EmailFormat::Plain);
        assert_eq!(restored.plain_text.as_deref(), Some("Hello again"));
        // The design stays stored for switching back.
        assert_eq!(restored.html_text.as_deref(), Some("<p>Designed</p>"));

        // The same URL in the HTML and text parts is one tracked link.
        let ctx = p::Context {
            subscriber_id: 1,
            campaign_id: c.id,
            app_url: "https://m.example".into(),
            ..Default::default()
        };
        let mut cache = LinkCache::default();
        let html = p::rewrite_links_for_send(
            &db,
            r#"<a href="https://a.test/post">Read</a>"#,
            &ctx,
            &mut cache,
        )
        .await
        .unwrap();
        let text_src = "Read https://a.test/post.";
        let text = p::rewrite_text_links(
            &db,
            text_src,
            &ctx,
            &p::text_link_targets(text_src),
            &mut cache,
        )
        .await
        .unwrap();
        let rows = links::Entity::find()
            .filter(links::Column::CampaignId.eq(c.id))
            .all(&db)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        let tracked = text
            .strip_prefix("Read ")
            .and_then(|t| t.strip_suffix('.'))
            .unwrap();
        assert!(tracked.starts_with("https://m.example/t/"), "{text}");
        assert!(html.contains(&format!(r#"href="{tracked}""#)), "{html}");
    }
}
