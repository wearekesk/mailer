//! Background sender for campaigns and autoresponders.
//!
//! Spawned by `main`. Every [`TICK_INTERVAL`] (or immediately after
//! [`wake`]):
//!
//! 1. Acquires the cron lock by atomically flipping `login.cron` 0 → 1 on the
//!    main account (`UPDATE … WHERE cron = 0`; held only when exactly one row
//!    changed), so concurrent instances never double-send.
//! 2. Starts due scheduled campaigns ([`campaigns::begin_send`]).
//! 3. Sends batches of every SENDING campaign within a time budget. Each
//!    handled subscriber gets a `queue` row, so a resumed send skips them;
//!    `campaign_stopped` is honoured mid-batch.
//! 4. Sends due autoresponder emails (deduplicated via `ares_email_sends`).
//! 5. Releases the lock. About once an hour it also purges expired sessions.
//!
//! Brands without SMTP use the fallback mailer passed to [`spawn`].
//! Everything here runs as the system; the hot path uses `pub(crate)`
//! helpers of the services instead of the actor-checked API.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait,
    DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};
use tokio::sync::Notify;

use crate::auth::Actor;
use crate::database::entities::email_format::EmailFormat;
use crate::database::entities::{
    apps, ares, ares_email_sends, ares_emails, campaigns, lists, login, queue, subscribers,
};
use crate::services::campaigns::{self as camp, Audience, CampaignStatus};
use crate::services::deliveries;
use crate::services::mailer::{
    EmailProvider, OutboundEmail, SEND_METHOD_SES, SesApiMailer, SmtpConfig, SmtpMailer, StubMailer,
};
use crate::services::personalization::{self, Context, LinkCache, Prepared, SegmentCache};
use crate::services::reports::ReportSource;
use crate::services::{attachments, autoresponders, lists as lists_svc};
use crate::utils::config::Config;
use crate::utils::errors::{AppError, AppResult};

const TICK_INTERVAL: Duration = Duration::from_secs(15);
/// Max time spent sending per tick (the lock is held meanwhile).
const TICK_BUDGET: Duration = Duration::from_secs(12);
const SEND_BATCH: usize = 200;
const AR_BATCH: u64 = 200;
const SESSION_PURGE_EVERY: Duration = Duration::from_secs(3600);
/// How often idle rate-limiter keys are dropped.
const RATE_LIMIT_SWEEP_EVERY: Duration = Duration::from_secs(5 * 60);
/// Custom-field-date autoresponders fire within this window after their
/// due time (so a long outage doesn't send stale birthday mails).
const DATE_WINDOW_SECS: i64 = 86_400;

static FALLBACK: OnceLock<Arc<dyn EmailProvider>> = OnceLock::new();
static WAKE: LazyLock<Notify> = LazyLock::new(Notify::new);

/// Nudge the scheduler to run a tick now (after send-now / schedule).
pub fn wake() {
    WAKE.notify_one();
}

/// The brand's SMTP mailer, or the fallback mailer when the brand has no
/// (working) SMTP configuration. Ignores the brand's sending method; use
/// [`mailer_for`] to honour SES API sending.
pub fn brand_mailer(brand: Option<&apps::Model>) -> Arc<dyn EmailProvider> {
    if let Some(cfg) = brand.and_then(SmtpConfig::from_brand) {
        match SmtpMailer::new(&cfg) {
            Ok(m) => {
                return Arc::new(m.with_ses_configuration_set(
                    brand.and_then(|b| b.ses_configuration_set.clone()),
                ));
            }
            Err(e) => {
                tracing::warn!(error = ?e, brand = brand.map(|b| b.id), "SMTP init failed; using fallback mailer")
            }
        }
    }
    FALLBACK
        .get()
        .cloned()
        .unwrap_or_else(|| Arc::new(StubMailer))
}

/// The brand's mailer honouring its sending method: the SES v2 API (with
/// the owner's SES credentials and the brand's configuration set) when
/// `send_method = 'ses'`, else [`brand_mailer`].
pub async fn mailer_for<C: ConnectionTrait>(
    db: &C,
    brand: Option<&apps::Model>,
) -> Arc<dyn EmailProvider> {
    if let Some(b) = brand.filter(|b| b.send_method == SEND_METHOD_SES) {
        match crate::services::ses_events::credentials(db, b.user_id).await {
            Ok(Some(creds)) => {
                return Arc::new(SesApiMailer::new(
                    creds.sesv2(),
                    b.ses_configuration_set.clone(),
                ));
            }
            Ok(None) => {
                tracing::warn!(
                    brand = b.id,
                    "SES API sending without SES credentials; using SMTP"
                )
            }
            Err(e) => tracing::warn!(error = %e, brand = b.id, "SES credential lookup failed"),
        }
    }
    brand_mailer(brand)
}

/// Spawn the scheduler loop.
pub fn spawn(
    db: DatabaseConnection,
    config: Arc<Config>,
    fallback_mailer: Arc<dyn EmailProvider>,
) -> tokio::task::JoinHandle<()> {
    let _ = FALLBACK.set(fallback_mailer);
    crate::services::geo_update::spawn();
    tokio::spawn(async move {
        tracing::info!("Scheduler started (tick = {:?})", TICK_INTERVAL);
        // A crash mid-tick leaves the lock set; this binary is the only
        // scheduler of its database, so clear it on boot.
        if let Err(e) = release_lock(&db).await {
            tracing::warn!(error = %e, "could not clear the cron lock on startup");
        }
        let mut last_purge: Option<Instant> = None;
        let mut last_limiter_sweep = Instant::now();
        loop {
            if last_limiter_sweep.elapsed() >= RATE_LIMIT_SWEEP_EVERY {
                // Drop idle rate-limit keys so the maps stay bounded.
                crate::services::rate_limit::retain_recent();
                last_limiter_sweep = Instant::now();
            }
            if last_purge.is_none_or(|t| t.elapsed() >= SESSION_PURGE_EVERY) {
                match crate::auth::sessions::purge_expired(&db).await {
                    Ok(n) if n > 0 => tracing::info!(purged = n, "expired sessions purged"),
                    Ok(_) => {}
                    Err(e) => tracing::warn!(error = %e, "session purge failed"),
                }
                last_purge = Some(Instant::now());
            }
            if let Err(e) = tick(&db, &config).await {
                tracing::error!(error = ?e, "scheduler tick failed");
            }
            tokio::select! {
                _ = tokio::time::sleep(TICK_INTERVAL) => {}
                _ = WAKE.notified() => {}
            }
        }
    })
}

async fn tick(db: &DatabaseConnection, config: &Config) -> AppResult<()> {
    let Some(lock_id) = try_acquire_lock(db).await? else {
        return Ok(());
    };
    let result = process(db, config).await;
    unlock(db, lock_id).await?;
    result
}

async fn lock_row(db: &DatabaseConnection) -> AppResult<Option<i32>> {
    Ok(login::Entity::find()
        .select_only()
        .column(login::Column::Id)
        .filter(login::Column::TiedTo.is_null())
        .order_by_asc(login::Column::Id)
        .into_tuple::<i32>()
        .one(db)
        .await?)
}

/// Atomically take the lock; `Some(row id)` when held.
async fn try_acquire_lock(db: &DatabaseConnection) -> AppResult<Option<i32>> {
    use sea_orm::sea_query::Expr;
    let Some(id) = lock_row(db).await? else {
        return Ok(None);
    };
    let res = login::Entity::update_many()
        .col_expr(login::Column::Cron, Expr::value(1i16))
        .filter(login::Column::Id.eq(id))
        .filter(
            Condition::any()
                .add(login::Column::Cron.eq(0i16))
                .add(login::Column::Cron.is_null()),
        )
        .exec(db)
        .await?;
    Ok((res.rows_affected == 1).then_some(id))
}

async fn unlock<C: ConnectionTrait>(db: &C, id: i32) -> AppResult<()> {
    use sea_orm::sea_query::Expr;
    login::Entity::update_many()
        .col_expr(login::Column::Cron, Expr::value(0i16))
        .filter(login::Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

async fn release_lock(db: &DatabaseConnection) -> AppResult<()> {
    if let Some(id) = lock_row(db).await? {
        unlock(db, id).await?;
    }
    Ok(())
}

/// Force-release a stuck lock (main users only).
pub async fn reset_lock(db: &DatabaseConnection, actor: &Actor) -> AppResult<()> {
    actor.require_session()?;
    actor.require_main_user()?;
    release_lock(db).await?;
    wake();
    Ok(())
}

async fn process(db: &DatabaseConnection, config: &Config) -> AppResult<()> {
    let deadline = Instant::now() + TICK_BUDGET;
    let now = Utc::now().timestamp();

    // 1. Start due scheduled campaigns.
    let scheduled = campaigns::Entity::find()
        .filter(camp::status_condition(CampaignStatus::Scheduled))
        .order_by_asc(campaigns::Column::Id)
        .all(db)
        .await?;
    for c in scheduled {
        if camp::scheduled_at(&c).is_some_and(|t| t.timestamp() <= now)
            && let Err(e) = start_scheduled(db, &c).await
        {
            tracing::error!(campaign = c.id, error = ?e, "failed to start scheduled campaign");
        }
    }

    // 2. Send batches.
    let sending = campaigns::Entity::find()
        .filter(camp::status_condition(CampaignStatus::Sending))
        .order_by_asc(campaigns::Column::Id)
        .all(db)
        .await?;
    for c in sending {
        if Instant::now() >= deadline {
            break;
        }
        if let Err(e) = send_batch(db, config, &c, deadline).await {
            tracing::error!(campaign = c.id, error = ?e, "campaign batch failed");
        }
    }

    // 3. Autoresponders.
    if Instant::now() < deadline
        && let Err(e) = process_autoresponders(db, config, deadline).await
    {
        tracing::error!(error = ?e, "autoresponder tick failed");
    }
    Ok(())
}

async fn start_scheduled(db: &DatabaseConnection, c: &campaigns::Model) -> AppResult<()> {
    let Some(brand) = apps::Entity::find_by_id(c.app.unwrap_or_default())
        .one(db)
        .await?
    else {
        return Ok(());
    };
    let audience = Audience::of(c);
    let n = camp::resolve_recipients(db, &brand, &audience).await?.len() as i32;
    match camp::begin_send(db, c, &brand, &audience, n, true).await {
        Ok(()) => {
            tracing::info!(
                campaign = c.id,
                recipients = n,
                "scheduled campaign started"
            );
            Ok(())
        }
        Err(AppError::Validation { message, .. }) => {
            // e.g. over quota: stop rather than retry every tick.
            tracing::warn!(campaign = c.id, %message, "scheduled campaign cannot start; stopping");
            stop_now(db, c.id).await
        }
        Err(AppError::Conflict(_)) => Ok(()),
        Err(e) => Err(e),
    }
}

async fn stop_now<C: ConnectionTrait>(db: &C, id: i32) -> AppResult<()> {
    use sea_orm::sea_query::Expr;
    campaigns::Entity::update_many()
        .col_expr(campaigns::Column::CampaignStopped, Expr::value(1i16))
        .filter(campaigns::Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

async fn is_stopped<C: ConnectionTrait>(db: &C, id: i32) -> bool {
    matches!(
        campaigns::Entity::find_by_id(id).one(db).await,
        Ok(Some(c)) if c.campaign_stopped.unwrap_or(0) == 1
    )
}

/// Pre-loaded lists (custom-field schema, name).
async fn load_lists<C: ConnectionTrait>(
    db: &C,
    list_ids: &HashSet<i32>,
) -> AppResult<HashMap<i32, lists::Model>> {
    Ok(lists::Entity::find()
        .filter(lists::Column::Id.is_in(list_ids.iter().copied()))
        .all(db)
        .await?
        .into_iter()
        .map(|l| (l.id, l))
        .collect())
}

/// Subject, HTML and plain text of one email, with Liquid parsed once for
/// the whole send loop. Parts the format doesn't send are empty.
struct Bodies {
    format: EmailFormat,
    subject: Prepared,
    html: Prepared,
    plain: Prepared,
    /// Literal URLs of the text part, click-tracked like HTML links.
    text_links: HashSet<String>,
}

impl Bodies {
    fn new(subject: &str, format: EmailFormat, html: Option<&str>, plain: Option<&str>) -> Self {
        let (html, plain) = crate::services::email_content::sendable(format, html, plain);
        Self {
            format,
            subject: Prepared::new(subject),
            html: Prepared::new(&html),
            text_links: personalization::text_link_targets(&plain),
            plain: Prepared::new(&plain),
        }
    }

    fn segment_cache(&self) -> SegmentCache {
        SegmentCache::for_bodies(&[&self.subject, &self.html, &self.plain])
    }
}

/// Render one recipient's message (tags, then tracked links + pixel). The
/// subject is rendered first so `campaign.subject` in the body is the
/// personalised subject. Opens are only tracked when there is an HTML part.
async fn render_for(
    db: &DatabaseConnection,
    mut ctx: Context,
    bodies: &Bodies,
    track_links: bool,
    track_opens: bool,
    links: &mut LinkCache,
) -> (String, String, String) {
    let subject = personalization::render_text(&bodies.subject, &ctx);
    if let Some((s, _)) = ctx.campaign.as_mut() {
        s.clone_from(&subject);
    }
    let ctx = &ctx;
    let mut out_html = String::new();
    if bodies.format.has_html() {
        out_html = personalization::render_prepared(&bodies.html, ctx);
        if track_links {
            match personalization::rewrite_links_for_send(db, &out_html, ctx, links).await {
                Ok(h) => out_html = h,
                Err(e) => {
                    tracing::warn!(error = ?e, "link rewrite failed; sending untracked links")
                }
            }
        }
        if track_opens && bodies.format.tracks_opens() {
            out_html = personalization::insert_open_pixel(&out_html, ctx);
        }
    }
    let mut out_text = String::new();
    if bodies.format.has_text() {
        out_text = personalization::render_text(&bodies.plain, ctx);
        if track_links {
            match personalization::rewrite_text_links(db, &out_text, ctx, &bodies.text_links, links)
                .await
            {
                Ok(t) => out_text = t,
                Err(e) => {
                    tracing::warn!(error = ?e, "text link rewrite failed; sending untracked links")
                }
            }
        }
    }
    (subject, out_html, out_text)
}

async fn send_batch(
    db: &DatabaseConnection,
    config: &Config,
    c: &campaigns::Model,
    deadline: Instant,
) -> AppResult<()> {
    use sea_orm::sea_query::{Expr, ExprTrait, Func};

    let brand = apps::Entity::find_by_id(c.app.unwrap_or_default())
        .one(db)
        .await?;
    let Some(brand) = brand else {
        return stop_now(db, c.id).await;
    };
    let audience = Audience::of(c);
    let all = camp::resolve_recipients(db, &brand, &audience).await?;
    let done: HashSet<i32> = queue::Entity::find()
        .select_only()
        .column(queue::Column::SubscriberId)
        .filter(queue::Column::CampaignId.eq(c.id))
        .into_tuple::<Option<i32>>()
        .all(db)
        .await?
        .into_iter()
        .flatten()
        .collect();
    if done.is_empty() {
        let _ =
            crate::services::rules::dispatch_campaign(db, brand.id, c, "campaign_sending").await;
    }
    let remaining: Vec<i32> = all
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| !done.contains(id))
        .collect();

    let mailer = mailer_for(db, Some(&brand)).await;
    let files = attachments::load(
        std::path::Path::new(&config.uploads_dir),
        attachments::Owner::Campaign(c.id),
    )
    .await;
    let subject = c.subject.clone().unwrap_or_default();
    let from_email = c.from_email.clone().unwrap_or_default();
    let reply_to = c
        .reply_to
        .clone()
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| from_email.clone());
    let track_links = c.links_tracking.unwrap_or(1) != 0;
    let track_opens = c.opens_tracking.unwrap_or(1) != 0;
    let bodies = Bodies::new(
        &subject,
        c.body_format,
        c.html_text.as_deref(),
        c.plain_text.as_deref(),
    );
    let mut segments = bodies.segment_cache();
    let mut links = LinkCache::default();
    let brand_name = brand.app_name.clone().unwrap_or_default();
    let public_base = crate::services::embed::effective_base_url(&brand, &config.app_url);
    let title = c.title.clone().unwrap_or_default();

    let mut processed = 0usize;
    let mut failed: Vec<i32> = Vec::new();
    'outer: for chunk in remaining.chunks(SEND_BATCH) {
        let subs = subscribers::Entity::find()
            .filter(subscribers::Column::Id.is_in(chunk.iter().copied()))
            .order_by_asc(subscribers::Column::Id)
            .all(db)
            .await?;
        let lists = load_lists(db, &subs.iter().filter_map(|s| s.list).collect()).await?;
        for sub in subs {
            if Instant::now() >= deadline {
                break 'outer;
            }
            if processed.is_multiple_of(20) && is_stopped(db, c.id).await {
                tracing::info!(campaign = c.id, "campaign stopped mid-send");
                break 'outer;
            }
            processed += 1;
            let list_id = sub.list.unwrap_or(0);
            let list = lists.get(&list_id);
            let ctx = Context::build(
                &sub,
                list_id,
                c.id,
                list.and_then(|l| l.custom_fields.as_deref()).unwrap_or(""),
                &config.app_url,
            )
            .with_brand(brand_name.clone())
            .with_list(list.and_then(|l| l.name.clone()).unwrap_or_default())
            .with_campaign(subject.clone(), title.clone())
            .with_segments(segments.segments_of(db, list_id, sub.id).await);
            let headers = ctx.list_unsubscribe_headers(&public_base);
            let (s, h, p) =
                render_for(db, ctx, &bodies, track_links, track_opens, &mut links).await;
            let result = mailer
                .send(OutboundEmail {
                    from_name: c.from_name.clone().unwrap_or_default(),
                    from_email: from_email.clone(),
                    to_email: sub.email.clone().unwrap_or_default(),
                    to_name: sub.name.clone(),
                    reply_to: reply_to.clone(),
                    subject: s,
                    html: h,
                    plain: p,
                    attachments: files.clone(),
                    tags: deliveries::message_tags(ReportSource::Campaign(c.id), brand.id, sub.id),
                    headers,
                    format: c.body_format,
                    inline_images: Vec::new(),
                })
                .await;
            let ok = match result {
                Ok(message_id) => {
                    deliveries::record_sent(
                        db,
                        ReportSource::Campaign(c.id),
                        sub.id,
                        brand.id,
                        Some(message_id),
                    )
                    .await;
                    true
                }
                Err(e) => {
                    tracing::warn!(error = ?e, campaign = c.id, subscriber = sub.id, "send failed");
                    failed.push(sub.id);
                    false
                }
            };
            queue::ActiveModel {
                campaign_id: Set(Some(c.id)),
                subscriber_id: Set(Some(sub.id)),
                sent: Set(Some(ok as i16)),
                ..Default::default()
            }
            .insert(db)
            .await?;
            if ok {
                subscribers::Entity::update_many()
                    .col_expr(subscribers::Column::LastCampaign, Expr::value(c.id))
                    .filter(subscribers::Column::Id.eq(sub.id))
                    .exec(db)
                    .await?;
                campaigns::Entity::update_many()
                    .col_expr(
                        campaigns::Column::Recipients,
                        Expr::expr(Func::coalesce([
                            Expr::col(campaigns::Column::Recipients),
                            Expr::val(0),
                        ]))
                        .add(1),
                    )
                    .filter(campaigns::Column::Id.eq(c.id))
                    .exec(db)
                    .await?;
            }
        }
    }

    let fresh = camp::reload(db, c.id).await?;
    if !failed.is_empty() {
        let mut errors: Vec<String> = fresh
            .errors
            .as_deref()
            .unwrap_or("")
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        errors.extend(failed.iter().map(i32::to_string));
        let mut a: campaigns::ActiveModel = fresh.clone().into();
        a.errors = Set(Some(errors.join(",")));
        a.update(db).await?;
    }

    // Everyone handled → finish: `to_send` becomes the delivered count.
    if processed >= remaining.len() && fresh.campaign_stopped.unwrap_or(0) != 1 {
        let fresh = camp::reload(db, c.id).await?;
        if fresh.to_send.unwrap_or(0) != fresh.recipients.unwrap_or(0) {
            campaigns::Entity::update_many()
                .col_expr(
                    campaigns::Column::ToSend,
                    Expr::value(fresh.recipients.unwrap_or(0)),
                )
                .filter(campaigns::Column::Id.eq(c.id))
                .exec(db)
                .await?;
        }
        tracing::info!(
            campaign = c.id,
            delivered = fresh.recipients.unwrap_or(0),
            "campaign sent"
        );
        let _ =
            crate::services::rules::dispatch_campaign(db, brand.id, &fresh, "campaign_sent").await;
    }
    Ok(())
}

// ── Autoresponders ──────────────────────────────────────────────────────────

/// Parse a DATE custom-field value: `YYYY-MM-DD`, `MM/DD/YYYY`, or epoch
/// seconds.
pub fn parse_field_date(raw: &str) -> Option<NaiveDate> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if let Ok(d) = NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        return Some(d);
    }
    if let Ok(d) = NaiveDate::parse_from_str(raw, "%m/%d/%Y") {
        return Some(d);
    }
    raw.parse::<i64>()
        .ok()
        .and_then(|t| Utc.timestamp_opt(t, 0).single())
        .map(|d| d.date_naive())
}

/// For an annual custom-date autoresponder: the due time (UTC epoch) of the
/// most recent anniversary of `base` shifted by `offset`, if that falls
/// within the last [`DATE_WINDOW_SECS`].
pub fn anniversary_due(base: NaiveDate, offset_secs: i64, now: i64) -> Option<i64> {
    let year = Utc.timestamp_opt(now, 0).single()?.year();
    for y in [year + 1, year, year - 1] {
        // 29 Feb → 28 Feb in non-leap years.
        let day = NaiveDate::from_ymd_opt(y, base.month(), base.day())
            .or_else(|| NaiveDate::from_ymd_opt(y, base.month(), base.day() - 1))?;
        let due = day.and_hms_opt(0, 0, 0)?.and_utc().timestamp() + offset_secs;
        if due <= now {
            return (now - due < DATE_WINDOW_SECS).then_some(due);
        }
    }
    None
}

async fn process_autoresponders(
    db: &DatabaseConnection,
    config: &Config,
    deadline: Instant,
) -> AppResult<()> {
    let now = Utc::now().timestamp();
    for (email, ar, list) in autoresponders::enabled_emails(db).await? {
        if Instant::now() >= deadline {
            break;
        }
        if let Err(e) = send_autoresponder(db, config, &email, &ar, &list, now, deadline).await {
            tracing::warn!(ares_email = email.id, error = ?e, "autoresponder send failed");
        }
    }
    Ok(())
}

async fn send_autoresponder(
    db: &DatabaseConnection,
    config: &Config,
    email: &ares_emails::Model,
    ar: &ares::Model,
    list: &lists::Model,
    now: i64,
    deadline: Instant,
) -> AppResult<()> {
    use sea_orm::sea_query::{Expr, ExprTrait, Func, OnConflict, Query};
    use subscribers::Column as S;

    let Some(offset) =
        autoresponders::parse_time_condition(email.time_condition.as_deref().unwrap_or(""))
    else {
        return Ok(());
    };
    let brand = match list.app {
        Some(id) => apps::Entity::find_by_id(id).one(db).await?,
        None => None,
    };
    let kind = autoresponders::AresType::of(ar);
    let active = |col: S| {
        Condition::any()
            .add(Expr::col(col).is_null())
            .add(Expr::col(col).eq(0i16))
    };
    let mut q = subscribers::Entity::find()
        .filter(S::List.eq(list.id))
        .filter(active(S::Unsubscribed))
        .filter(active(S::Bounced))
        .filter(active(S::Complaint))
        .filter(S::Confirmed.eq(1i16));
    if brand.as_ref().and_then(|b| b.gdpr_only_ar).unwrap_or(0) == 1 {
        q = q.filter(S::Gdpr.eq(1i16));
    }

    let candidates: Vec<subscribers::Model> = match kind {
        autoresponders::AresType::Signup => {
            // Only people who subscribed after the email was created, and
            // haven't received it yet.
            q.filter(S::JoinDate.lte(now - offset))
                .filter(S::JoinDate.gte(email.created.unwrap_or(0)))
                .filter(
                    Expr::col(S::Id).not_in_subquery(
                        Query::select()
                            .column(ares_email_sends::Column::SubscriberId)
                            .from(ares_email_sends::Entity)
                            .and_where(
                                Expr::col(ares_email_sends::Column::AresEmailId).eq(email.id),
                            )
                            .to_owned(),
                    ),
                )
                .order_by_asc(S::Id)
                .limit(AR_BATCH)
                .all(db)
                .await?
        }
        autoresponders::AresType::CustomFieldDate => {
            let fields =
                lists_svc::parse_custom_fields(list.custom_fields.as_deref().unwrap_or(""));
            let Some(idx) = ar.custom_field.as_deref().and_then(|name| {
                fields
                    .iter()
                    .position(|f| f.name.eq_ignore_ascii_case(name))
            }) else {
                return Ok(());
            };
            let recent: HashSet<i32> = ares_email_sends::Entity::find()
                .select_only()
                .column(ares_email_sends::Column::SubscriberId)
                .filter(ares_email_sends::Column::AresEmailId.eq(email.id))
                .filter(ares_email_sends::Column::SentAt.gt(now - 300 * 86_400))
                .into_tuple::<i32>()
                .all(db)
                .await?
                .into_iter()
                .collect();
            q.order_by_asc(S::Id)
                .all(db)
                .await?
                .into_iter()
                .filter(|s| !recent.contains(&s.id))
                .filter(|s| {
                    s.custom_fields
                        .as_deref()
                        .unwrap_or("")
                        .split("%s%")
                        .nth(idx)
                        .and_then(parse_field_date)
                        .and_then(|d| anniversary_due(d, offset, now))
                        .is_some()
                })
                .take(AR_BATCH as usize)
                .collect()
        }
    };
    if candidates.is_empty() {
        return Ok(());
    }

    // Segment filters.
    let segs_in = camp::parse_ids(email.segs.as_deref());
    let segs_out = camp::parse_ids(email.segs_excl.as_deref());
    let mut include: Option<HashSet<i32>> = None;
    for s in &segs_in {
        include
            .get_or_insert_with(HashSet::new)
            .extend(camp::segment_members(db, *s).await?);
    }
    let mut exclude: HashSet<i32> = HashSet::new();
    for s in &segs_out {
        exclude.extend(camp::segment_members(db, *s).await?);
    }

    let mailer = mailer_for(db, brand.as_ref()).await;
    let public_base = brand.as_ref().map_or_else(
        || config.app_url.clone(),
        |b| crate::services::embed::effective_base_url(b, &config.app_url),
    );
    let files = attachments::load(
        std::path::Path::new(&config.uploads_dir),
        attachments::Owner::AresEmail(email.id),
    )
    .await;
    let from_name = email
        .from_name
        .clone()
        .or_else(|| brand.as_ref().and_then(|b| b.from_name.clone()))
        .unwrap_or_default();
    let from_email = email
        .from_email
        .clone()
        .or_else(|| brand.as_ref().and_then(|b| b.from_email.clone()))
        .unwrap_or_default();
    let reply_to = email
        .reply_to
        .clone()
        .or_else(|| brand.as_ref().and_then(|b| b.reply_to.clone()))
        .unwrap_or_else(|| from_email.clone());
    let cf = list.custom_fields.clone().unwrap_or_default();
    let subject = email.title.clone().unwrap_or_default();
    let bodies = Bodies::new(
        &subject,
        email.body_format,
        email.html_text.as_deref(),
        email.plain_text.as_deref(),
    );
    let mut segments = bodies.segment_cache();
    let mut links = LinkCache::default();
    let brand_name = brand
        .as_ref()
        .and_then(|b| b.app_name.clone())
        .unwrap_or_default();

    for sub in candidates {
        if Instant::now() >= deadline {
            break;
        }
        if include.as_ref().is_some_and(|i| !i.contains(&sub.id)) || exclude.contains(&sub.id) {
            continue;
        }
        let Some(to) = sub.email.clone().filter(|e| !e.is_empty()) else {
            continue;
        };
        let ctx = Context::build(&sub, list.id, 0, &cf, &config.app_url)
            .with_ares_email(email.id)
            .with_brand(brand_name.clone())
            .with_list(list.name.clone().unwrap_or_default())
            .with_campaign(subject.clone(), ar.name.clone().unwrap_or_default())
            .with_segments(segments.segments_of(db, list.id, sub.id).await);
        let headers = ctx.list_unsubscribe_headers(&public_base);
        let (s, h, p) = render_for(
            db,
            ctx,
            &bodies,
            email.links_tracking.unwrap_or(1) != 0,
            email.opens_tracking.unwrap_or(1) != 0,
            &mut links,
        )
        .await;
        let brand_id = brand.as_ref().map(|b| b.id).unwrap_or(0);
        let source = ReportSource::AresEmail(email.id);
        match mailer
            .send(OutboundEmail {
                from_name: from_name.clone(),
                from_email: from_email.clone(),
                to_email: to,
                to_name: sub.name.clone(),
                reply_to: reply_to.clone(),
                subject: s,
                html: h,
                plain: p,
                attachments: files.clone(),
                tags: deliveries::message_tags(source, brand_id, sub.id),
                headers,
                format: email.body_format,
                inline_images: Vec::new(),
            })
            .await
        {
            Ok(message_id) => {
                deliveries::record_sent(db, source, sub.id, brand_id, Some(message_id)).await
            }
            Err(e) => {
                tracing::warn!(error = ?e, ares_email = email.id, subscriber = sub.id, "autoresponder send failed");
                continue;
            }
        }
        ares_email_sends::Entity::insert(ares_email_sends::ActiveModel {
            ares_email_id: Set(email.id),
            subscriber_id: Set(sub.id),
            sent_at: Set(now),
        })
        .on_conflict(
            OnConflict::columns([
                ares_email_sends::Column::AresEmailId,
                ares_email_sends::Column::SubscriberId,
            ])
            .update_column(ares_email_sends::Column::SentAt)
            .to_owned(),
        )
        .exec(db)
        .await?;
        subscribers::Entity::update_many()
            .col_expr(S::LastAres, Expr::value(email.id))
            .filter(S::Id.eq(sub.id))
            .exec(db)
            .await?;
        ares_emails::Entity::update_many()
            .col_expr(
                ares_emails::Column::Recipients,
                Expr::expr(Func::coalesce([
                    Expr::col(ares_emails::Column::Recipients),
                    Expr::val(0),
                ]))
                .add(1),
            )
            .filter(ares_emails::Column::Id.eq(email.id))
            .exec(db)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_dates() {
        let d = NaiveDate::from_ymd_opt(1990, 5, 1).unwrap();
        assert_eq!(parse_field_date("1990-05-01"), Some(d));
        assert_eq!(parse_field_date("05/01/1990"), Some(d));
        assert_eq!(parse_field_date("641520000"), Some(d));
        assert_eq!(parse_field_date(""), None);
        assert_eq!(parse_field_date("soon"), None);
    }

    #[test]
    fn anniversaries() {
        let base = NaiveDate::from_ymd_opt(1990, 5, 1).unwrap();
        let may1 = Utc
            .with_ymd_and_hms(2026, 5, 1, 0, 0, 0)
            .unwrap()
            .timestamp();
        // Due today (window open for a day).
        assert_eq!(anniversary_due(base, 0, may1 + 3_600), Some(may1));
        // Two days later: window closed.
        assert_eq!(anniversary_due(base, 0, may1 + 2 * 86_400), None);
        // Before the anniversary: not due.
        assert_eq!(anniversary_due(base, 0, may1 - 3_600), None);
        // With a 1-day offset.
        assert_eq!(
            anniversary_due(base, 86_400, may1 + 86_400 + 60),
            Some(may1 + 86_400)
        );
        // Negative offset (reminder the day before).
        assert_eq!(
            anniversary_due(base, -86_400, may1 - 3_600),
            Some(may1 - 86_400)
        );
        // New-year wrap: 31 Dec base with +2 days → due 2 Jan.
        let dec31 = NaiveDate::from_ymd_opt(2000, 12, 31).unwrap();
        let jan2 = Utc
            .with_ymd_and_hms(2027, 1, 2, 0, 0, 0)
            .unwrap()
            .timestamp();
        assert_eq!(anniversary_due(dec31, 2 * 86_400, jan2 + 10), Some(jan2));
        // Leap day in a non-leap year → 28 Feb.
        let feb29 = NaiveDate::from_ymd_opt(2000, 2, 29).unwrap();
        let feb28 = Utc
            .with_ymd_and_hms(2026, 2, 28, 0, 0, 0)
            .unwrap()
            .timestamp();
        assert_eq!(anniversary_due(feb29, 0, feb28 + 5), Some(feb28));
    }
}
