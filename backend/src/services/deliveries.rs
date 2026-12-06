//! Delivery log: one `deliveries` row per message handed to the provider,
//! updated by SES events (`/webhooks/sns/events`).
//!
//! Per-campaign bounce / complaint / delivery numbers are attributed from
//! these rows (the subscriber flags are global and only say *that* an
//! address bounced, not which email caused it).
//!
//! Status precedence ([`DeliveryStatus::merge`]): a complaint beats
//! everything, a bounce beats a delivery (asynchronous bounces arrive after
//! the delivery event), and `sent` is replaced by any event.

use std::collections::{HashMap, HashSet};

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};
use serde_json::Value;

use crate::database::entities::{deliveries, subscribers};
use crate::services::pagination::{Page, PageRequest};
use crate::services::reports::ReportSource;
use crate::services::subscribers as subs;
use crate::utils::errors::AppResult;

// ── Status ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeliveryStatus {
    Sent,
    Delivered,
    Bounced,
    Complained,
    Rejected,
}

impl DeliveryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Delivered => "delivered",
            Self::Bounced => "bounced",
            Self::Complained => "complained",
            Self::Rejected => "rejected",
        }
    }

    pub fn from_db(v: &str) -> Self {
        match v {
            "delivered" => Self::Delivered,
            "bounced" => Self::Bounced,
            "complained" => Self::Complained,
            "rejected" => Self::Rejected,
            _ => Self::Sent,
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Sent => 0,
            Self::Delivered => 1,
            Self::Rejected => 2,
            Self::Bounced => 3,
            Self::Complained => 4,
        }
    }

    /// Status after `next` arrives for a row currently in `self`.
    pub fn merge(self, next: Self) -> Self {
        if next.rank() >= self.rank() {
            next
        } else {
            self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BounceType {
    Hard,
    Soft,
}

impl BounceType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hard => "hard",
            Self::Soft => "soft",
        }
    }
}

// ── Recording sends ─────────────────────────────────────────────────────────

/// Insert the `sent` row for a message the provider accepted. Failures are
/// logged, never surfaced (the email is already out).
pub async fn record_sent<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
    subscriber_id: i32,
    brand_id: i32,
    provider_message_id: Option<String>,
) {
    let now = chrono::Utc::now().timestamp();
    let (campaign_id, ares_email_id) = match source {
        ReportSource::Campaign(id) => (Some(id), None),
        ReportSource::AresEmail(id) => (None, Some(id)),
    };
    let row = deliveries::ActiveModel {
        campaign_id: Set(campaign_id),
        ares_email_id: Set(ares_email_id),
        subscriber_id: Set(subscriber_id),
        brand_id: Set(brand_id),
        provider_message_id: Set(provider_message_id.filter(|m| !m.is_empty())),
        status: Set(DeliveryStatus::Sent.as_str().into()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    };
    if let Err(e) = row.insert(db).await {
        tracing::warn!(error = %e, "failed to record delivery");
    }
}

/// When the latest message of `source` went to `subscriber_id` (drives the
/// "too soon after send" bot rule).
pub async fn last_sent_at<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
    subscriber_id: i32,
) -> AppResult<Option<i64>> {
    Ok(deliveries::Entity::find()
        .select_only()
        .column(deliveries::Column::CreatedAt)
        .filter(source_condition(source))
        .filter(deliveries::Column::SubscriberId.eq(subscriber_id))
        .order_by_desc(deliveries::Column::Id)
        .into_tuple::<i64>()
        .one(db)
        .await?)
}

pub(crate) fn source_condition(source: ReportSource) -> Condition {
    match source {
        ReportSource::Campaign(id) => Condition::all().add(deliveries::Column::CampaignId.eq(id)),
        ReportSource::AresEmail(id) => Condition::all().add(deliveries::Column::AresEmailId.eq(id)),
    }
}

/// Tags put on every send (raw ids: tags are never shown to users).
pub fn message_tags(
    source: ReportSource,
    brand_id: i32,
    subscriber_id: i32,
) -> Vec<(String, String)> {
    let (k, v) = match source {
        ReportSource::Campaign(id) => ("campaign", id),
        ReportSource::AresEmail(id) => ("ares_email", id),
    };
    vec![
        (k.to_string(), v.to_string()),
        ("brand".to_string(), brand_id.to_string()),
        ("subscriber".to_string(), subscriber_id.to_string()),
    ]
}

// ── SES events ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SesEventKind {
    Delivery,
    Bounce,
    Complaint,
    Reject,
    RenderingFailure,
}

/// The parts of an SES event (configuration-set event publishing, or the
/// legacy identity notification) Mailer acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SesEvent {
    pub kind: SesEventKind,
    pub message_id: Option<String>,
    /// Report source from the `campaign` / `ares_email` tag.
    pub source: Option<ReportSource>,
    pub subscriber_id: Option<i32>,
    pub brand_id: Option<i32>,
    /// Affected addresses (bounced/complained/delivered recipients, or the
    /// destination for rejects).
    pub recipients: Vec<String>,
    /// `Permanent` / `Transient` / `Undetermined` (bounces only).
    pub bounce_type: Option<String>,
    pub bounce_subtype: Option<String>,
    /// Human-readable diagnostic for the delivery row.
    pub detail: Option<String>,
}

impl SesEvent {
    /// Delivery status this event moves the row to.
    pub fn status(&self) -> DeliveryStatus {
        match self.kind {
            SesEventKind::Delivery => DeliveryStatus::Delivered,
            SesEventKind::Bounce => DeliveryStatus::Bounced,
            SesEventKind::Complaint => DeliveryStatus::Complained,
            SesEventKind::Reject | SesEventKind::RenderingFailure => DeliveryStatus::Rejected,
        }
    }

    /// Hard (permanent) or soft bounce.
    pub fn bounce_class(&self) -> Option<BounceType> {
        (self.kind == SesEventKind::Bounce).then(|| {
            if self.bounce_type.as_deref() == Some("Permanent") {
                BounceType::Hard
            } else {
                BounceType::Soft
            }
        })
    }
}

fn first_tag(tags: Option<&Value>, name: &str) -> Option<String> {
    tags?
        .get(name)?
        .as_array()?
        .first()?
        .as_str()
        .map(str::to_string)
}

fn tag_id(tags: Option<&Value>, name: &str) -> Option<i32> {
    first_tag(tags, name).and_then(|v| v.trim().parse().ok())
}

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut cur = v;
    for p in path {
        cur = cur.get(*p)?;
    }
    cur.as_str()
}

fn emails(list: Option<&Value>, key: Option<&str>) -> Vec<String> {
    list.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|r| match key {
                    Some(k) => r.get(k).and_then(Value::as_str),
                    None => r.as_str(),
                })
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Parse the inner SNS `Message` of an SES event. Returns `None` for event
/// types Mailer ignores (Send, Open, Click, DeliveryDelay, …).
pub fn parse_ses_event(v: &Value) -> Option<SesEvent> {
    let kind_str = v
        .get("eventType")
        .or_else(|| v.get("notificationType"))
        .and_then(Value::as_str)?;
    let kind = match kind_str {
        "Delivery" => SesEventKind::Delivery,
        "Bounce" => SesEventKind::Bounce,
        "Complaint" => SesEventKind::Complaint,
        "Reject" => SesEventKind::Reject,
        "Rendering Failure" | "RenderingFailure" => SesEventKind::RenderingFailure,
        _ => return None,
    };
    let mail = v.get("mail");
    let tags = mail.and_then(|m| m.get("tags"));
    let source = tag_id(tags, "campaign")
        .map(ReportSource::Campaign)
        .or_else(|| tag_id(tags, "ares_email").map(ReportSource::AresEmail));
    let mut ev = SesEvent {
        kind,
        message_id: mail
            .and_then(|m| m.get("messageId"))
            .and_then(Value::as_str)
            .map(str::to_string),
        source,
        subscriber_id: tag_id(tags, "subscriber"),
        brand_id: tag_id(tags, "brand"),
        recipients: Vec::new(),
        bounce_type: None,
        bounce_subtype: None,
        detail: None,
    };
    match kind {
        SesEventKind::Delivery => {
            ev.recipients = emails(v.pointer("/delivery/recipients"), None);
            ev.detail = str_at(v, &["delivery", "smtpResponse"]).map(str::to_string);
        }
        SesEventKind::Bounce => {
            let b = v.get("bounce");
            ev.recipients = emails(
                b.and_then(|b| b.get("bouncedRecipients")),
                Some("emailAddress"),
            );
            ev.bounce_type = str_at(v, &["bounce", "bounceType"]).map(str::to_string);
            ev.bounce_subtype = str_at(v, &["bounce", "bounceSubType"]).map(str::to_string);
            let diag = b
                .and_then(|b| b.get("bouncedRecipients"))
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|r| r.get("diagnosticCode"))
                .and_then(Value::as_str);
            ev.detail = Some(
                [
                    ev.bounce_type.clone(),
                    ev.bounce_subtype.clone(),
                    diag.map(str::to_string),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(": "),
            )
            .filter(|d| !d.is_empty());
        }
        SesEventKind::Complaint => {
            ev.recipients = emails(
                v.pointer("/complaint/complainedRecipients"),
                Some("emailAddress"),
            );
            ev.detail = str_at(v, &["complaint", "complaintFeedbackType"]).map(str::to_string);
        }
        SesEventKind::Reject => {
            ev.recipients = emails(mail.and_then(|m| m.get("destination")), None);
            ev.detail = str_at(v, &["reject", "reason"]).map(str::to_string);
        }
        SesEventKind::RenderingFailure => {
            ev.recipients = emails(mail.and_then(|m| m.get("destination")), None);
            ev.detail = str_at(v, &["failure", "errorMessage"]).map(str::to_string);
        }
    }
    if let Some(d) = ev.detail.as_mut() {
        d.truncate(1000);
    }
    Some(ev)
}

/// Find the delivery row an event belongs to: by provider message id, else
/// by the `campaign`/`ares_email` + `subscriber` tags (latest send).
pub async fn find_for_event<C: ConnectionTrait>(
    db: &C,
    ev: &SesEvent,
) -> AppResult<Option<deliveries::Model>> {
    if let Some(mid) = ev.message_id.as_deref().filter(|m| !m.is_empty())
        && let Some(row) = deliveries::Entity::find()
            .filter(deliveries::Column::ProviderMessageId.eq(mid))
            .order_by_desc(deliveries::Column::Id)
            .one(db)
            .await?
    {
        return Ok(Some(row));
    }
    let (Some(source), Some(sid)) = (ev.source, ev.subscriber_id) else {
        return Ok(None);
    };
    Ok(deliveries::Entity::find()
        .filter(source_condition(source))
        .filter(deliveries::Column::SubscriberId.eq(sid))
        .order_by_desc(deliveries::Column::Id)
        .one(db)
        .await?)
}

/// Update the delivery row for `ev` (status precedence, bounce class,
/// detail). Returns the updated row, or `None` when no row matches.
pub async fn attribute<C: ConnectionTrait>(
    db: &C,
    ev: &SesEvent,
) -> AppResult<Option<deliveries::Model>> {
    let Some(row) = find_for_event(db, ev).await? else {
        return Ok(None);
    };
    let current = DeliveryStatus::from_db(&row.status);
    let next = current.merge(ev.status());
    let mut a: deliveries::ActiveModel = row.clone().into();
    if next != current {
        a.status = Set(next.as_str().into());
    }
    if next == DeliveryStatus::Bounced
        && let Some(class) = ev.bounce_class()
    {
        // A hard bounce is never downgraded to soft.
        if row.bounce_type.as_deref() != Some("hard") {
            a.bounce_type = Set(Some(class.as_str().into()));
        }
    }
    if next == ev.status() && ev.detail.is_some() {
        a.detail = Set(ev.detail.clone());
    }
    a.updated_at = Set(chrono::Utc::now().timestamp());
    Ok(Some(a.update(db).await?))
}

/// Apply an SES event: attribute it to its delivery row, then update the
/// subscriber flags exactly like the legacy `/webhooks/sns/bounce` and
/// `/complaint` handlers (permanent → bounced; transient non-General →
/// soft-bounce counter with promotion at `soft_bounce_threshold`;
/// complaint → complaint).
pub async fn apply_ses_event<C: ConnectionTrait>(
    db: &C,
    ev: &SesEvent,
    soft_bounce_threshold: i32,
) -> AppResult<()> {
    attribute(db, ev).await?;
    for email in &ev.recipients {
        if !subs::is_valid_email(email) {
            continue;
        }
        match ev.kind {
            SesEventKind::Bounce => match ev.bounce_type.as_deref() {
                Some("Permanent") => {
                    subs::mark_bounced(db, email).await?;
                }
                Some("Transient") if ev.bounce_subtype.as_deref() != Some("General") => {
                    subs::record_soft_bounce(db, email, soft_bounce_threshold).await?;
                }
                _ => {}
            },
            SesEventKind::Complaint => {
                subs::mark_complaint(db, email).await?;
            }
            _ => {}
        }
    }
    Ok(())
}

// ── Attribution counts ──────────────────────────────────────────────────────

/// Per-email counts from the delivery rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeliveryCounts {
    /// Rows (messages handed to the provider).
    pub sent: i64,
    /// Delivered, including those later complained about.
    pub delivered: i64,
    pub bounced_hard: i64,
    pub bounced_soft: i64,
    pub complained: i64,
    pub rejected: i64,
}

impl DeliveryCounts {
    pub fn bounced(&self) -> i64 {
        self.bounced_hard + self.bounced_soft
    }

    /// Whether any provider event has been received (otherwise delivery
    /// tracking isn't set up and callers fall back to legacy numbers).
    pub fn has_events(&self) -> bool {
        self.delivered + self.bounced() + self.complained + self.rejected > 0
    }
}

/// Fold `(status, bounce_type, rows)` groups into counts.
pub fn tally(groups: &[(String, Option<String>, i64)]) -> DeliveryCounts {
    let mut c = DeliveryCounts::default();
    for (status, bounce_type, n) in groups {
        c.sent += n;
        match DeliveryStatus::from_db(status) {
            DeliveryStatus::Delivered => c.delivered += n,
            DeliveryStatus::Complained => {
                c.complained += n;
                c.delivered += n;
            }
            DeliveryStatus::Bounced => {
                if bounce_type.as_deref() == Some("soft") {
                    c.bounced_soft += n
                } else {
                    c.bounced_hard += n
                }
            }
            DeliveryStatus::Rejected => c.rejected += n,
            DeliveryStatus::Sent => {}
        }
    }
    c
}

/// Grouped `COUNT(*)` by status and bounce type for one email.
pub async fn counts<C: ConnectionTrait>(db: &C, source: ReportSource) -> AppResult<DeliveryCounts> {
    use deliveries::Column as D;
    use sea_orm::sea_query::{Expr, ExprTrait};
    let groups: Vec<(String, Option<String>, i64)> = deliveries::Entity::find()
        .select_only()
        .column(D::Status)
        .column(D::BounceType)
        .column_as(Expr::col(D::Id).count(), "n")
        .filter(source_condition(source))
        .group_by(D::Status)
        .group_by(D::BounceType)
        .into_tuple()
        .all(db)
        .await?;
    Ok(tally(&groups))
}

/// Which delivery rows a recipient listing shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryFilter {
    /// Delivered (including complained).
    Delivered,
    Bounced,
    Complained,
}

impl DeliveryFilter {
    fn statuses(self) -> Vec<&'static str> {
        match self {
            Self::Delivered => vec!["delivered", "complained"],
            Self::Bounced => vec!["bounced"],
            Self::Complained => vec!["complained"],
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeliveryRecipient {
    pub subscriber_id: i32,
    pub email: String,
    pub name: Option<String>,
    /// Time of the latest status change.
    pub at: i64,
    pub detail: Option<String>,
    pub bounce_type: Option<String>,
}

/// Recipients of one email by delivery status (no authorization: callers
/// authorize the source first).
pub(crate) async fn recipients<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
    filter: DeliveryFilter,
    page: PageRequest,
) -> AppResult<Page<DeliveryRecipient>> {
    let select = deliveries::Entity::find()
        .filter(source_condition(source))
        .filter(deliveries::Column::Status.is_in(filter.statuses()));
    let total = select.clone().count(db).await?;
    let rows = select
        .order_by_asc(deliveries::Column::UpdatedAt)
        .order_by_asc(deliveries::Column::Id)
        .offset(page.offset)
        .limit(page.limit)
        .all(db)
        .await?;
    let people = subscriber_map(db, rows.iter().map(|r| r.subscriber_id)).await?;
    Ok(Page {
        items: rows
            .into_iter()
            .map(|r| {
                let s = people.get(&r.subscriber_id);
                DeliveryRecipient {
                    subscriber_id: r.subscriber_id,
                    email: s.and_then(|s| s.0.clone()).unwrap_or_default(),
                    name: s.and_then(|s| s.1.clone()),
                    at: r.updated_at,
                    detail: r.detail,
                    bounce_type: r.bounce_type,
                }
            })
            .collect(),
        total,
        offset: page.offset,
    })
}

/// `subscriber id → (email, name)` for a page of ids.
pub(crate) async fn subscriber_map<C: ConnectionTrait>(
    db: &C,
    ids: impl Iterator<Item = i32>,
) -> AppResult<HashMap<i32, (Option<String>, Option<String>)>> {
    let ids: HashSet<i32> = ids.collect();
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(i32, Option<String>, Option<String>)> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .column(subscribers::Column::Email)
        .column(subscribers::Column::Name)
        .filter(subscribers::Column::Id.is_in(ids))
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows.into_iter().map(|(id, e, n)| (id, (e, n))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DELIVERY: &str = include_str!("../../tests/fixtures/ses/delivery.json");
    const BOUNCE_PERMANENT: &str = include_str!("../../tests/fixtures/ses/bounce_permanent.json");
    const BOUNCE_TRANSIENT: &str = include_str!("../../tests/fixtures/ses/bounce_transient.json");
    const COMPLAINT: &str = include_str!("../../tests/fixtures/ses/complaint.json");
    const REJECT: &str = include_str!("../../tests/fixtures/ses/reject.json");
    const RENDERING_FAILURE: &str = include_str!("../../tests/fixtures/ses/rendering_failure.json");
    const OPEN: &str = include_str!("../../tests/fixtures/ses/open.json");
    const LEGACY_BOUNCE: &str =
        include_str!("../../tests/fixtures/ses/legacy_bounce_notification.json");

    fn parse(s: &str) -> Option<SesEvent> {
        parse_ses_event(&serde_json::from_str(s).unwrap())
    }

    #[test]
    fn parses_delivery() {
        let e = parse(DELIVERY).unwrap();
        assert_eq!(e.kind, SesEventKind::Delivery);
        assert_eq!(e.status(), DeliveryStatus::Delivered);
        assert_eq!(
            e.message_id.as_deref(),
            Some("010001900f0e3e5a-delivery-0000")
        );
        assert_eq!(e.source, Some(ReportSource::Campaign(42)));
        assert_eq!(e.subscriber_id, Some(1001));
        assert_eq!(e.brand_id, Some(7));
        assert_eq!(e.recipients, vec!["recipient@example.com"]);
        assert!(e.detail.as_deref().unwrap().starts_with("250"));
        assert_eq!(e.bounce_class(), None);
    }

    #[test]
    fn parses_bounces() {
        let e = parse(BOUNCE_PERMANENT).unwrap();
        assert_eq!(e.kind, SesEventKind::Bounce);
        assert_eq!(e.bounce_type.as_deref(), Some("Permanent"));
        assert_eq!(e.bounce_class(), Some(BounceType::Hard));
        assert_eq!(e.recipients, vec!["bounce@example.com"]);
        assert!(e.detail.as_deref().unwrap().contains("550"));
        let e = parse(BOUNCE_TRANSIENT).unwrap();
        assert_eq!(e.bounce_class(), Some(BounceType::Soft));
        assert_eq!(e.bounce_subtype.as_deref(), Some("MailboxFull"));
        assert_eq!(e.source, Some(ReportSource::AresEmail(9)));
    }

    #[test]
    fn parses_complaint_reject_and_rendering_failure() {
        let e = parse(COMPLAINT).unwrap();
        assert_eq!(e.kind, SesEventKind::Complaint);
        assert_eq!(e.status(), DeliveryStatus::Complained);
        assert_eq!(e.recipients, vec!["complainer@example.com"]);
        assert_eq!(e.detail.as_deref(), Some("abuse"));
        let e = parse(REJECT).unwrap();
        assert_eq!(e.kind, SesEventKind::Reject);
        assert_eq!(e.status(), DeliveryStatus::Rejected);
        assert_eq!(e.detail.as_deref(), Some("Bad content"));
        let e = parse(RENDERING_FAILURE).unwrap();
        assert_eq!(e.kind, SesEventKind::RenderingFailure);
        assert_eq!(e.status(), DeliveryStatus::Rejected);
        assert!(e.detail.unwrap().contains("Attribute"));
    }

    #[test]
    fn ignores_other_events_and_reads_legacy_notifications() {
        assert!(parse(OPEN).is_none());
        assert!(parse_ses_event(&serde_json::json!({})).is_none());
        // Identity notification (`notificationType`, no tags).
        let e = parse(LEGACY_BOUNCE).unwrap();
        assert_eq!(e.kind, SesEventKind::Bounce);
        assert_eq!(e.source, None);
        assert_eq!(e.subscriber_id, None);
        assert!(e.message_id.is_some());
    }

    #[test]
    fn status_precedence() {
        use DeliveryStatus::*;
        assert_eq!(Sent.merge(Delivered), Delivered);
        assert_eq!(Delivered.merge(Bounced), Bounced);
        assert_eq!(Bounced.merge(Delivered), Bounced);
        assert_eq!(Delivered.merge(Complained), Complained);
        assert_eq!(Complained.merge(Delivered), Complained);
        assert_eq!(Complained.merge(Bounced), Complained);
        assert_eq!(Sent.merge(Rejected), Rejected);
        for s in [Sent, Delivered, Bounced, Complained, Rejected] {
            assert_eq!(DeliveryStatus::from_db(s.as_str()), s);
        }
    }

    #[test]
    fn attribution_tally() {
        let g = |s: &str, b: Option<&str>, n: i64| (s.to_string(), b.map(str::to_string), n);
        let c = tally(&[
            g("sent", None, 5),
            g("delivered", None, 80),
            g("complained", None, 2),
            g("bounced", Some("hard"), 6),
            g("bounced", Some("soft"), 3),
            g("bounced", None, 1),
            g("rejected", None, 3),
        ]);
        assert_eq!(c.sent, 100);
        assert_eq!(c.delivered, 82);
        assert_eq!(c.complained, 2);
        assert_eq!(c.bounced_hard, 7);
        assert_eq!(c.bounced_soft, 3);
        assert_eq!(c.bounced(), 10);
        assert_eq!(c.rejected, 3);
        assert!(c.has_events());
        let only_sent = tally(&[g("sent", None, 10)]);
        assert_eq!(only_sent.sent, 10);
        assert!(!only_sent.has_events());
    }

    #[test]
    fn tags_for_sends() {
        assert_eq!(
            message_tags(ReportSource::Campaign(3), 1, 9),
            vec![
                ("campaign".to_string(), "3".to_string()),
                ("brand".to_string(), "1".to_string()),
                ("subscriber".to_string(), "9".to_string()),
            ]
        );
        assert_eq!(
            message_tags(ReportSource::AresEmail(4), 1, 9)[0].0,
            "ares_email"
        );
    }
}
