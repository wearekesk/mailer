//! Brands (`apps` rows): CRUD, logo, SES identity, stats and dashboard.
//!
//! Each brand has its own sender identity, SMTP settings, quota, tracking
//! preferences and sub-user restrictions; lists, campaigns, templates,
//! segments, rules and the suppression list all hang off a brand id.
//!
//! Every public operation takes the calling [`Actor`]. Reads are open to
//! everyone who can see the brand ([`authz::brand_condition`]); writes are
//! main-user only ([`Area::BrandAdmin`]).

use std::collections::{HashMap, HashSet};

use chrono::Datelike;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, JoinType, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, RelationTrait,
    TransactionTrait,
};

use crate::auth::{Actor, Area};
use crate::database::entities::{
    apps, blocked_domains, campaigns, links, lists, login, media_assets, queue, rules, seg,
    seg_cons, sessions, skipped_emails, subscribers, subscribers_seg, suppression_list, template,
    webhooks_log, zapier,
};
use crate::services::authz;
use crate::services::lists::{DailyStat, day_buckets, day_of};
use crate::services::media;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

// ── Inputs ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpSecurity {
    None,
    Ssl,
    Tls,
}

impl SmtpSecurity {
    /// Value stored in `apps.smtp_ssl` (understood by `services::mailer`).
    pub fn as_db(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Ssl => "ssl",
            Self::Tls => "tls",
        }
    }

    pub fn from_db(v: Option<&str>) -> Self {
        match v.unwrap_or("").trim().to_ascii_lowercase().as_str() {
            "ssl" => Self::Ssl,
            "tls" | "starttls" | "1" | "true" => Self::Tls,
            _ => Self::None,
        }
    }
}

/// How a brand's campaigns and autoresponders are sent
/// (`apps.send_method`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SendMethod {
    #[default]
    Smtp,
    /// SES v2 `SendEmail` API with the owner's SES credentials.
    SesApi,
}

impl SendMethod {
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Smtp => crate::services::mailer::SEND_METHOD_SMTP,
            Self::SesApi => crate::services::mailer::SEND_METHOD_SES,
        }
    }

    pub fn of(brand: &apps::Model) -> Self {
        if brand.send_method == crate::services::mailer::SEND_METHOD_SES {
            Self::SesApi
        } else {
            Self::Smtp
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SmtpInput {
    pub host: Option<String>,
    pub port: Option<i32>,
    /// `None` keeps the stored value.
    pub security: Option<SmtpSecurity>,
    pub username: Option<String>,
    /// `None` keeps the stored password; `Some("")` clears it.
    pub password: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restrictions {
    pub campaigns_only: bool,
    pub templates_only: bool,
    pub lists_only: bool,
}

/// Brand settings. Optional booleans/sections left `None` keep their stored
/// value on update (defaults on create); optional strings are written as
/// given (`None` clears).
#[derive(Debug, Clone, Default)]
pub struct BrandInput {
    pub name: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub query_string: Option<String>,
    pub track_opens: Option<bool>,
    pub track_clicks: Option<bool>,
    pub default_double_opt_in: Option<bool>,
    pub hide_lists_from_preferences: Option<bool>,
    pub allowed_attachments: Option<String>,
    pub test_email_prefix: Option<String>,
    pub gdpr_only: Option<bool>,
    pub gdpr_only_autoresponders: Option<bool>,
    pub gdpr_options: Option<bool>,
    pub recaptcha_site_key: Option<String>,
    /// `None` keeps the stored secret; `Some("")` clears it.
    pub recaptcha_secret_key: Option<String>,
    pub custom_domain: Option<String>,
    pub custom_domain_protocol: Option<String>,
    pub custom_domain_enabled: Option<bool>,
    pub smtp: Option<SmtpInput>,
    /// `None` keeps the stored method (SMTP on create).
    pub send_method: Option<SendMethod>,
    /// `None` = unlimited.
    pub allocated_quota: Option<i32>,
    pub restrictions: Option<Restrictions>,
}

fn nonempty(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn flag(b: bool) -> Option<i16> {
    Some(b as i16)
}

fn validate_email_opt(field: &str, v: Option<String>) -> AppResult<Option<String>> {
    match nonempty(v) {
        Some(e) if !crate::services::subscribers::is_valid_email(&e) => {
            Err(AppError::validation(field, "Enter a valid email address"))
        }
        other => Ok(other),
    }
}

fn validate_input(input: &BrandInput) -> AppResult<String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::validation("name", "Brand name is required"));
    }
    if name.len() > 100 {
        return Err(AppError::validation("name", "Brand name is too long"));
    }
    if let Some(q) = input.allocated_quota
        && q < -1
    {
        return Err(AppError::validation(
            "allocatedQuota",
            "Quota must be positive (or empty for unlimited)",
        ));
    }
    if let Some(p) = input.smtp.as_ref().and_then(|s| s.port)
        && !(1..=65535).contains(&p)
    {
        return Err(AppError::validation("smtp.port", "Port must be 1–65535"));
    }
    if let Some(proto) = nonempty(input.custom_domain_protocol.clone())
        && !matches!(proto.as_str(), "http" | "https")
    {
        return Err(AppError::validation(
            "customDomainProtocol",
            "Use http or https",
        ));
    }
    Ok(name.to_string())
}

/// Apply `input` onto `a` (shared by create and update).
fn apply(a: &mut apps::ActiveModel, input: BrandInput, name: String) -> AppResult<()> {
    a.app_name = Set(Some(name));
    a.from_name = Set(nonempty(input.from_name));
    a.from_email = Set(validate_email_opt("fromEmail", input.from_email)?);
    a.reply_to = Set(validate_email_opt("replyTo", input.reply_to)?);
    a.query_string =
        Set(nonempty(input.query_string).map(|q| q.trim_start_matches('?').to_string()));
    if let Some(v) = input.track_opens {
        a.opens_tracking = Set(flag(v));
    }
    if let Some(v) = input.track_clicks {
        a.links_tracking = Set(flag(v));
    }
    if let Some(v) = input.default_double_opt_in {
        a.opt_in = Set(flag(v));
    }
    if let Some(v) = input.hide_lists_from_preferences {
        a.hide_lists = Set(flag(v));
    }
    a.allowed_attachments = Set(nonempty(input.allowed_attachments));
    a.test_email_prefix = Set(nonempty(input.test_email_prefix));
    if let Some(v) = input.gdpr_only {
        a.gdpr_only = Set(flag(v));
    }
    if let Some(v) = input.gdpr_only_autoresponders {
        a.gdpr_only_ar = Set(flag(v));
    }
    if let Some(v) = input.gdpr_options {
        a.gdpr_options = Set(flag(v));
    }
    a.recaptcha_sitekey = Set(nonempty(input.recaptcha_site_key));
    if let Some(secret) = input.recaptcha_secret_key {
        a.recaptcha_secretkey = Set(nonempty(Some(secret)));
    }
    a.custom_domain = Set(nonempty(input.custom_domain));
    a.custom_domain_protocol = Set(nonempty(input.custom_domain_protocol));
    if let Some(v) = input.custom_domain_enabled {
        a.custom_domain_enabled = Set(flag(v));
    }
    if let Some(smtp) = input.smtp {
        a.smtp_host = Set(nonempty(smtp.host));
        a.smtp_port = Set(smtp.port.map(|p| p.to_string()));
        if let Some(sec) = smtp.security {
            a.smtp_ssl = Set(Some(sec.as_db().to_string()));
        }
        a.smtp_username = Set(nonempty(smtp.username));
        if let Some(pw) = smtp.password {
            a.smtp_password = Set(if pw.is_empty() { None } else { Some(pw) });
        }
    }
    if let Some(m) = input.send_method {
        a.send_method = Set(m.as_db().to_string());
    }
    let quota = input.allocated_quota.filter(|q| *q >= 0).unwrap_or(-1);
    let had_quota =
        matches!(&a.allocated_quota, sea_orm::ActiveValue::Unchanged(Some(q)) if *q >= 0);
    a.allocated_quota = Set(Some(quota));
    if quota >= 0 && !had_quota {
        // Start a monthly cycle today.
        let (day, month, year) = next_reset_from(chrono::Utc::now().date_naive());
        a.day_of_reset = Set(Some(day));
        a.month_of_next_reset = Set(Some(month.to_string()));
        a.year_of_next_reset = Set(Some(year.to_string()));
    }
    if let Some(r) = input.restrictions {
        a.campaigns_only = Set(flag(r.campaigns_only));
        a.templates_only = Set(flag(r.templates_only));
        a.lists_only = Set(flag(r.lists_only));
    }
    Ok(())
}

/// SES API sending needs the owner's SES credentials.
async fn check_send_method<C: ConnectionTrait>(
    db: &C,
    owner_id: Option<i32>,
    method: Option<SendMethod>,
) -> AppResult<()> {
    if method == Some(SendMethod::SesApi)
        && crate::services::ses_events::credentials(db, owner_id)
            .await?
            .is_none()
    {
        return Err(AppError::validation(
            "sendMethod",
            "Add your Amazon SES credentials in account settings before sending through the SES API",
        ));
    }
    Ok(())
}

/// `(day_of_reset, month, year)` of the next monthly reset after `today`.
pub fn next_reset_from(today: chrono::NaiveDate) -> (i32, u32, i32) {
    let (y, m) = if today.month() == 12 {
        (today.year() + 1, 1)
    } else {
        (today.year(), today.month() + 1)
    };
    (today.day() as i32, m, y)
}

// ── Queries ──────────────────────────────────────────────────────────────────

/// Brands visible to `actor`, ordered by id.
pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<apps::Model>> {
    let mut select = apps::Entity::find()
        .filter(authz::brand_condition(actor))
        .order_by_asc(apps::Column::Id);
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        use sea_orm::sea_query::{Expr, extension::postgres::PgExpr};
        select = select.filter(
            Expr::col((apps::Entity, apps::Column::AppName))
                .ilike(crate::services::lists::like_contains(q)),
        );
    }
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<apps::Model> {
    authz::brand(db, actor, id).await
}

// ── Mutations ────────────────────────────────────────────────────────────────

pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: BrandInput,
) -> AppResult<apps::Model> {
    actor.require(Area::BrandAdmin)?;
    if actor.is_system() {
        return Err(AppError::Forbidden);
    }
    let name = validate_input(&input)?;
    check_send_method(db, Some(actor.owner_id), input.send_method).await?;
    let mut a = apps::ActiveModel {
        user_id: Set(Some(actor.owner_id)),
        send_method: Set(SendMethod::Smtp.as_db().to_string()),
        app_key: Set(Some(crate::utils::crypto::random_alphanumeric(30))),
        current_quota: Set(Some(0)),
        opens_tracking: Set(Some(1)),
        links_tracking: Set(Some(1)),
        opt_in: Set(Some(0)),
        hide_lists: Set(Some(0)),
        gdpr_only: Set(Some(0)),
        gdpr_only_ar: Set(Some(0)),
        gdpr_options: Set(Some(0)),
        custom_domain_enabled: Set(Some(0)),
        campaigns_only: Set(Some(0)),
        templates_only: Set(Some(0)),
        lists_only: Set(Some(0)),
        smtp_ssl: Set(Some(String::new())),
        ..Default::default()
    };
    apply(&mut a, input, name)?;
    Ok(a.insert(db).await?)
}

pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    input: BrandInput,
) -> AppResult<apps::Model> {
    actor.require(Area::BrandAdmin)?;
    let row = authz::brand(db, actor, id).await?;
    let name = validate_input(&input)?;
    check_send_method(db, row.user_id, input.send_method).await?;
    let mut a: apps::ActiveModel = row.into();
    apply(&mut a, input, name)?;
    Ok(a.update(db).await?)
}

/// Copy the brand's settings (not its lists or content) as "<name> (copy)".
pub async fn duplicate<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<apps::Model> {
    actor.require(Area::BrandAdmin)?;
    let row = authz::brand(db, actor, id).await?;
    let name = row.app_name.clone().unwrap_or_default();
    let mut a: apps::ActiveModel = row.into();
    a.id = sea_orm::ActiveValue::NotSet;
    a.app_name = Set(Some(format!("{name} (copy)")));
    a.app_key = Set(Some(crate::utils::crypto::random_alphanumeric(30)));
    a.current_quota = Set(Some(0));
    // The logo file belongs to the original brand.
    a.brand_logo_filename = Set(None);
    Ok(a.insert(db).await?)
}

/// Delete a brand and everything under it, atomically. Uploaded files are
/// removed after the commit.
pub async fn delete(
    db: &DatabaseConnection,
    actor: &Actor,
    uploads_dir: &str,
    id: i32,
) -> AppResult<()> {
    actor.require(Area::BrandAdmin)?;
    let brand = authz::brand(db, actor, id).await?;
    let txn = db.begin().await?;

    let list_ids: Vec<i32> = lists::Entity::find()
        .select_only()
        .column(lists::Column::Id)
        .filter(lists::Column::App.eq(id))
        .into_tuple()
        .all(&txn)
        .await?;
    crate::services::lists::delete_lists_in(&txn, &list_ids).await?;

    // Brand-level segments not tied to a (remaining) list.
    let seg_ids: Vec<i32> = seg::Entity::find()
        .select_only()
        .column(seg::Column::Id)
        .filter(seg::Column::App.eq(id))
        .into_tuple()
        .all(&txn)
        .await?;
    if !seg_ids.is_empty() {
        seg_cons::Entity::delete_many()
            .filter(seg_cons::Column::SegId.is_in(seg_ids.clone()))
            .exec(&txn)
            .await?;
        subscribers_seg::Entity::delete_many()
            .filter(subscribers_seg::Column::SegId.is_in(seg_ids.clone()))
            .exec(&txn)
            .await?;
        seg::Entity::delete_many()
            .filter(seg::Column::Id.is_in(seg_ids))
            .exec(&txn)
            .await?;
    }

    // Campaigns with their links and queue.
    let campaign_ids: Vec<i32> = campaigns::Entity::find()
        .select_only()
        .column(campaigns::Column::Id)
        .filter(campaigns::Column::App.eq(id))
        .into_tuple()
        .all(&txn)
        .await?;
    if !campaign_ids.is_empty() {
        links::Entity::delete_many()
            .filter(links::Column::CampaignId.is_in(campaign_ids.clone()))
            .exec(&txn)
            .await?;
        queue::Entity::delete_many()
            .filter(queue::Column::CampaignId.is_in(campaign_ids.clone()))
            .exec(&txn)
            .await?;
        campaigns::Entity::delete_many()
            .filter(campaigns::Column::Id.is_in(campaign_ids))
            .exec(&txn)
            .await?;
    }

    template::Entity::delete_many()
        .filter(template::Column::App.eq(id))
        .exec(&txn)
        .await?;

    let rule_cond = sea_orm::Condition::any()
        .add(rules::Column::Brand.eq(id))
        .add(rules::Column::App.eq(id));
    let rule_ids: Vec<i32> = rules::Entity::find()
        .select_only()
        .column(rules::Column::Id)
        .filter(rule_cond.clone())
        .into_tuple()
        .all(&txn)
        .await?;
    if !rule_ids.is_empty() {
        webhooks_log::Entity::delete_many()
            .filter(webhooks_log::Column::Rule.is_in(rule_ids))
            .exec(&txn)
            .await?;
    }
    rules::Entity::delete_many()
        .filter(rule_cond)
        .exec(&txn)
        .await?;

    suppression_list::Entity::delete_many()
        .filter(suppression_list::Column::App.eq(id))
        .exec(&txn)
        .await?;
    blocked_domains::Entity::delete_many()
        .filter(blocked_domains::Column::App.eq(id))
        .exec(&txn)
        .await?;
    skipped_emails::Entity::delete_many()
        .filter(skipped_emails::Column::App.eq(id))
        .exec(&txn)
        .await?;
    zapier::Entity::delete_many()
        .filter(zapier::Column::App.eq(id))
        .exec(&txn)
        .await?;

    // Sub-users of this brand and their sessions.
    let sub_users: Vec<i32> = login::Entity::find()
        .select_only()
        .column(login::Column::Id)
        .filter(login::Column::App.eq(id))
        .filter(login::Column::TiedTo.is_not_null())
        .into_tuple()
        .all(&txn)
        .await?;
    if !sub_users.is_empty() {
        sessions::Entity::delete_many()
            .filter(sessions::Column::UserId.is_in(sub_users.clone()))
            .exec(&txn)
            .await?;
        login::Entity::delete_many()
            .filter(login::Column::Id.is_in(sub_users))
            .exec(&txn)
            .await?;
    }

    let media: Vec<String> = media_assets::Entity::find()
        .select_only()
        .column(media_assets::Column::StoredName)
        .filter(media_assets::Column::App.eq(id))
        .into_tuple()
        .all(&txn)
        .await?;
    media_assets::Entity::delete_many()
        .filter(media_assets::Column::App.eq(id))
        .exec(&txn)
        .await?;

    apps::Entity::delete_by_id(id).exec(&txn).await?;
    txn.commit().await?;

    for name in media {
        media::remove(uploads_dir, "media", &name).await;
    }
    if let Some(logo) = brand.brand_logo_filename.filter(|s| !s.is_empty()) {
        media::remove(uploads_dir, "logos", &logo).await;
    }
    Ok(())
}

// ── Logo ─────────────────────────────────────────────────────────────────────

pub fn logo_url(brand: &apps::Model) -> Option<String> {
    brand
        .brand_logo_filename
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|f| format!("/uploads/logos/{f}"))
}

pub async fn set_logo<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads_dir: &str,
    id: i32,
    bytes: &[u8],
) -> AppResult<apps::Model> {
    actor.require(Area::BrandAdmin)?;
    let row = authz::brand(db, actor, id).await?;
    let kind = media::validate_image("file", bytes)?;
    let name = media::store(uploads_dir, "logos", kind, bytes).await?;
    let old = row.brand_logo_filename.clone();
    let mut a: apps::ActiveModel = row.into();
    a.brand_logo_filename = Set(Some(name));
    let updated = a.update(db).await?;
    if let Some(old) = old.filter(|s| !s.is_empty()) {
        media::remove(uploads_dir, "logos", &old).await;
    }
    Ok(updated)
}

pub async fn delete_logo<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads_dir: &str,
    id: i32,
) -> AppResult<apps::Model> {
    actor.require(Area::BrandAdmin)?;
    let row = authz::brand(db, actor, id).await?;
    let old = row.brand_logo_filename.clone();
    let mut a: apps::ActiveModel = row.into();
    a.brand_logo_filename = Set(None);
    let updated = a.update(db).await?;
    if let Some(old) = old.filter(|s| !s.is_empty()) {
        media::remove(uploads_dir, "logos", &old).await;
    }
    Ok(updated)
}

// ── Quota ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quota {
    pub allocated: Option<i32>,
    pub used: i32,
    pub reset_day: Option<i32>,
    pub next_reset_at: Option<chrono::DateTime<chrono::Utc>>,
}

fn month_number(s: &str) -> Option<u32> {
    let s = s.trim();
    if let Ok(n) = s.parse::<u32>() {
        return (1..=12).contains(&n).then_some(n);
    }
    let names = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let lower = s.to_ascii_lowercase();
    names
        .iter()
        .position(|m| lower.starts_with(m))
        .map(|i| i as u32 + 1)
}

pub fn quota(brand: &apps::Model) -> Quota {
    let allocated = brand.allocated_quota.filter(|q| *q >= 0);
    let reset_day = allocated
        .and(brand.day_of_reset)
        .filter(|d| (1..=31).contains(d));
    let next_reset_at = reset_day.and_then(|day| {
        let month = month_number(brand.month_of_next_reset.as_deref()?)?;
        let year: i32 = brand.year_of_next_reset.as_deref()?.trim().parse().ok()?;
        // Clamp to the month's last day (e.g. day 31 in February).
        (0..4)
            .find_map(|back| {
                chrono::NaiveDate::from_ymd_opt(year, month, (day as u32).saturating_sub(back))
            })
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|d| d.and_utc())
    });
    Quota {
        allocated,
        used: brand.current_quota.unwrap_or(0),
        reset_day,
        next_reset_at,
    }
}

// ── Stats & dashboard ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrandStats {
    pub list_count: i64,
    pub subscriber_count: i64,
    pub campaign_count: i64,
    pub sent_last_30_days: i64,
}

fn active_subscribers() -> sea_orm::Condition {
    sea_orm::Condition::all()
        .add(subscribers::Column::Confirmed.eq(1i16))
        .add(subscribers::Column::Unsubscribed.eq(0i16))
        .add(subscribers::Column::Bounced.eq(0i16))
        .add(subscribers::Column::Complaint.eq(0i16))
}

async fn active_subscriber_count<C: ConnectionTrait>(db: &C, brand_id: i32) -> AppResult<i64> {
    Ok(subscribers::Entity::find()
        .join(JoinType::InnerJoin, subscribers::Relation::Lists.def())
        .filter(lists::Column::App.eq(brand_id))
        .filter(active_subscribers())
        .count(db)
        .await? as i64)
}

/// Sent campaigns of a brand with a `sent` timestamp ≥ `cutoff`.
async fn sent_campaigns_since<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    cutoff: i64,
) -> AppResult<Vec<(campaigns::Model, i64)>> {
    let rows = campaigns::Entity::find()
        .filter(campaigns::Column::App.eq(brand_id))
        .filter(campaigns::Column::Sent.is_not_null())
        .filter(campaigns::Column::Sent.ne(""))
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|c| {
            let ts = c.sent.as_deref()?.trim().parse::<i64>().ok()?;
            (ts >= cutoff).then_some((c, ts))
        })
        .collect())
}

pub async fn stats<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand: &apps::Model,
) -> AppResult<BrandStats> {
    authz::brand(db, actor, brand.id).await?;
    let list_count = lists::Entity::find()
        .filter(lists::Column::App.eq(brand.id))
        .count(db)
        .await? as i64;
    let campaign_count = campaigns::Entity::find()
        .filter(campaigns::Column::App.eq(brand.id))
        .count(db)
        .await? as i64;
    let cutoff = chrono::Utc::now().timestamp() - 30 * 86_400;
    let sent_last_30_days = sent_campaigns_since(db, brand.id, cutoff)
        .await?
        .iter()
        .map(|(c, _)| c.recipients.unwrap_or(0) as i64)
        .sum();
    Ok(BrandStats {
        list_count,
        subscriber_count: active_subscriber_count(db, brand.id).await?,
        campaign_count,
        sent_last_30_days,
    })
}

#[derive(Debug, Clone, Default)]
pub struct Dashboard {
    pub total_subscribers: i64,
    pub subscriber_delta: i64,
    pub campaigns_sent: i64,
    pub recipients: i64,
    pub avg_open_rate: f64,
    pub avg_click_rate: f64,
    pub series: Vec<DailyStat>,
}

/// Unique subscriber ids in a `campaigns.opens` blob (`sid:country,…`).
pub fn unique_openers(opens: &str) -> HashSet<i32> {
    opens
        .split(',')
        .filter_map(|e| e.split(':').next()?.trim().parse().ok())
        .collect()
}

/// Brand KPIs over the last `days` days. Sends, opens and clicks are
/// attributed to the day the campaign was sent (per-event timestamps are
/// not stored).
pub async fn dashboard<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand: &apps::Model,
    days: i64,
) -> AppResult<Dashboard> {
    authz::brand(db, actor, brand.id).await?;
    let today = chrono::Utc::now().date_naive();
    let mut buckets = day_buckets(days, today);
    let first = *buckets.keys().next().expect("non-empty");
    let cutoff = first
        .and_hms_opt(0, 0, 0)
        .map(|d| d.and_utc().timestamp())
        .unwrap_or_default();

    let list_ids: Vec<i32> = lists::Entity::find()
        .select_only()
        .column(lists::Column::Id)
        .filter(lists::Column::App.eq(brand.id))
        .into_tuple()
        .all(db)
        .await?;
    crate::services::lists::add_growth(db, &list_ids, cutoff, &mut buckets).await?;

    let sent = sent_campaigns_since(db, brand.id, cutoff).await?;
    let ids: Vec<i32> = sent.iter().map(|(c, _)| c.id).collect();
    let mut clickers: HashMap<i32, HashSet<i32>> = HashMap::new();
    if !ids.is_empty() {
        let rows: Vec<(Option<i32>, Option<String>)> = links::Entity::find()
            .select_only()
            .column(links::Column::CampaignId)
            .column(links::Column::Clicks)
            .filter(links::Column::CampaignId.is_in(ids))
            .into_tuple()
            .all(db)
            .await?;
        for (cid, clicks) in rows {
            let Some(cid) = cid else { continue };
            let set = clickers.entry(cid).or_default();
            for s in clicks.as_deref().unwrap_or("").split(',') {
                if let Ok(sid) = s.trim().parse::<i32>() {
                    set.insert(sid);
                }
            }
        }
    }

    let mut recipients = 0i64;
    let (mut open_rates, mut click_rates) = (Vec::new(), Vec::new());
    for (c, ts) in &sent {
        let r = c.recipients.unwrap_or(0) as i64;
        let opens = unique_openers(c.opens.as_deref().unwrap_or("")).len() as i64;
        let clicks = clickers.get(&c.id).map(|s| s.len()).unwrap_or(0) as i64;
        recipients += r;
        if r > 0 {
            open_rates.push((opens as f64 / r as f64).min(1.0));
            click_rates.push((clicks as f64 / r as f64).min(1.0));
        }
        if let Some(b) = day_of(*ts).and_then(|d| buckets.get_mut(&d)) {
            b.sent += r;
            b.opens += opens;
            b.clicks += clicks;
        }
    }
    let avg = |v: &[f64]| {
        if v.is_empty() {
            0.0
        } else {
            v.iter().sum::<f64>() / v.len() as f64
        }
    };
    let series: Vec<DailyStat> = buckets.into_values().collect();
    let subscriber_delta = series.iter().map(|d| d.subscribed - d.unsubscribed).sum();
    Ok(Dashboard {
        total_subscribers: active_subscriber_count(db, brand.id).await?,
        subscriber_delta,
        campaigns_sent: sent.len() as i64,
        recipients,
        avg_open_rate: avg(&open_rates),
        avg_click_rate: avg(&click_rates),
        series,
    })
}

// ── SES identity ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SesIdentityStatus {
    NotConfigured,
    Pending,
    Success,
    Failed,
    TemporaryFailure,
}

/// SES credentials of the brand owner, if configured.
async fn ses_credentials<C: ConnectionTrait>(
    db: &C,
    brand: &apps::Model,
) -> AppResult<Option<(String, String, String)>> {
    let Some(owner) = brand.user_id else {
        return Ok(None);
    };
    let Some(user) = login::Entity::find_by_id(owner).one(db).await? else {
        return Ok(None);
    };
    let key = user.s3_key.filter(|s| !s.trim().is_empty());
    let secret = user.s3_secret.filter(|s| !s.trim().is_empty());
    Ok(match (key, secret) {
        (Some(k), Some(s)) => Some((
            k,
            s,
            crate::services::ses::region_from_endpoint(user.ses_endpoint.as_deref().unwrap_or("")),
        )),
        _ => None,
    })
}

pub async fn ses_identity_status<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand: &apps::Model,
) -> AppResult<SesIdentityStatus> {
    use crate::services::ses::VerificationStatus as V;
    authz::brand(db, actor, brand.id).await?;
    let Some(email) = brand.from_email.clone().filter(|e| !e.is_empty()) else {
        return Ok(SesIdentityStatus::NotConfigured);
    };
    let Some((key, secret, region)) = ses_credentials(db, brand).await? else {
        return Ok(SesIdentityStatus::NotConfigured);
    };
    Ok(
        match crate::services::ses::verification_status(&key, &secret, &region, &email).await {
            Ok(V::Verified) => SesIdentityStatus::Success,
            Ok(V::Pending | V::NotStarted) => SesIdentityStatus::Pending,
            Ok(V::Failed) => SesIdentityStatus::Failed,
            Ok(V::TemporaryFailure) => SesIdentityStatus::TemporaryFailure,
            Ok(V::NotFound) | Err(_) => SesIdentityStatus::NotConfigured,
        },
    )
}

/// Ask SES to verify the brand's from-address, then report its status.
pub async fn verify_ses_identity<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<SesIdentityStatus> {
    actor.require(Area::BrandAdmin)?;
    let brand = authz::brand(db, actor, id).await?;
    let Some(email) = brand.from_email.clone().filter(|e| !e.is_empty()) else {
        return Err(AppError::validation(
            "fromEmail",
            "Set a from email before verifying it with SES",
        ));
    };
    let Some((key, secret, region)) = ses_credentials(db, &brand).await? else {
        return Err(AppError::Conflict(
            "Add your Amazon SES credentials in account settings first".into(),
        ));
    };
    crate::services::ses::verify_identity(&key, &secret, &region, &email).await?;
    ses_identity_status(db, actor, &brand).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smtp_security_round_trip() {
        for s in [SmtpSecurity::None, SmtpSecurity::Ssl, SmtpSecurity::Tls] {
            assert_eq!(SmtpSecurity::from_db(Some(s.as_db())), s);
        }
        assert_eq!(SmtpSecurity::from_db(Some("STARTTLS")), SmtpSecurity::Tls);
        assert_eq!(SmtpSecurity::from_db(None), SmtpSecurity::None);
    }

    #[test]
    fn quota_reporting() {
        let b = apps::Model {
            allocated_quota: Some(-1),
            current_quota: Some(5),
            ..Default::default()
        };
        let q = quota(&b);
        assert_eq!(q.allocated, None);
        assert_eq!(q.used, 5);
        assert!(q.next_reset_at.is_none());

        let b = apps::Model {
            allocated_quota: Some(1000),
            day_of_reset: Some(31),
            month_of_next_reset: Some("Feb".into()),
            year_of_next_reset: Some("2027".into()),
            ..Default::default()
        };
        let q = quota(&b);
        assert_eq!(q.allocated, Some(1000));
        assert_eq!(
            q.next_reset_at.unwrap().date_naive(),
            chrono::NaiveDate::from_ymd_opt(2027, 2, 28).unwrap()
        );
    }

    #[test]
    fn next_reset_wraps_year() {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        assert_eq!(next_reset_from(d), (15, 1, 2027));
    }

    #[test]
    fn openers_are_unique() {
        assert_eq!(unique_openers("1:US,2:FR,1:US,,x").len(), 2);
    }

    #[test]
    fn validation() {
        let ok = BrandInput {
            name: "Acme".into(),
            ..Default::default()
        };
        assert!(validate_input(&ok).is_ok());
        let bad = BrandInput {
            name: " ".into(),
            ..Default::default()
        };
        assert!(validate_input(&bad).is_err());
        let bad = BrandInput {
            name: "x".into(),
            smtp: Some(SmtpInput {
                port: Some(70000),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(matches!(
            validate_input(&bad),
            Err(AppError::Validation { field, .. }) if field == "smtp.port"
        ));
    }
}
