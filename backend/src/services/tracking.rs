//! Open / click tracking service.
//!
//! Every open and click is one `tracking_events` row (the only store of
//! engagement data), carrying:
//! - the User-Agent classification (`device`, `client`) and machine flags
//!   (`is_bot`, `is_mpp`) from [`user_agent::classify`];
//! - the geolocation of the client IP (`country`, `region`, `city`), for
//!   human events only. The IP itself is not stored.
//!
//! A subscriber's first human click also records an open (the image may
//! have been blocked). Human clicks bump the subscriber's activity
//! timestamp unless the email tracks "links only" (`links_tracking = 2`).

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter,
};

use crate::database::entities::{ares_emails, campaigns, links, subscribers, tracking_events};
use crate::services::deliveries;
use crate::services::geo::{self, GeoInfo};
use crate::services::reports::ReportSource;
use crate::services::user_agent::{self, Classification, RequestInfo};
use crate::utils::errors::{AppError, AppResult};

/// Result of a tracked click. `redirect_to` is the original URL stored on the
/// `links` row (with personalization tags resolved by the caller if desired).
#[derive(Debug, Clone)]
pub struct ClickResult {
    pub link_id: i32,
    pub subscriber_id: i32,
    pub campaign_id: i32,
    pub redirect_to: String,
    /// `Some(id)` when the link belongs to an autoresponder email rather than
    /// a normal campaign.
    pub ares_emails_id: Option<i32>,
}

/// Classification and location of one tracking request.
#[derive(Debug, Clone)]
struct EventMeta {
    class: Classification,
    geo: Option<GeoInfo>,
}

/// Record a click and return the destination URL.
/// Whether `link` belongs to the email identified by the click token's
/// campaign id.
pub fn link_matches(link: &links::Model, campaign_id: i32) -> bool {
    match link.ares_emails_id {
        Some(_) => campaign_id == 0,
        None => link.campaign_id == Some(campaign_id),
    }
}

pub async fn record_click(
    db: &DatabaseConnection,
    link_id: i32,
    subscriber_id: i32,
    campaign_id: i32,
    req: &RequestInfo,
) -> AppResult<ClickResult> {
    let link = links::Entity::find_by_id(link_id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("link {link_id}")))?;
    // The link must belong to the email in the token: a campaign's own link,
    // or an autoresponder email's (whose tokens carry campaign 0). Mixing
    // tokens must not credit clicks to another campaign or redirect through
    // its links.
    if !link_matches(&link, campaign_id) {
        return Err(AppError::NotFound(format!("link {link_id}")));
    }

    let ares_emails_id = link.ares_emails_id;
    let redirect_to = link.link.clone().unwrap_or_default();
    let meta = event_meta(db, campaign_id, ares_emails_id, subscriber_id, req).await;

    // First human click implicitly counts as an open.
    let implicit_open = !meta.class.is_machine()
        && !has_human_open(db, campaign_id, ares_emails_id, subscriber_id).await?;
    record_event(
        db,
        campaign_id,
        ares_emails_id,
        subscriber_id,
        Some(link_id),
        tracking_events::KIND_CLICK,
        &meta,
    )
    .await;
    if implicit_open {
        record_event(
            db,
            campaign_id,
            ares_emails_id,
            subscriber_id,
            None,
            tracking_events::KIND_OPEN,
            &meta,
        )
        .await;
    }

    if !meta.class.is_machine() {
        // Bump the subscriber's `timestamp` unless "links only" tracking.
        let track_engagement = match ares_emails_id {
            None => campaigns::Entity::find_by_id(campaign_id)
                .one(db)
                .await?
                .and_then(|c| c.links_tracking)
                .unwrap_or(0),
            Some(id) => ares_emails::Entity::find_by_id(id)
                .one(db)
                .await?
                .and_then(|c| c.links_tracking)
                .unwrap_or(0),
        } != 2;
        if track_engagement
            && let Some(s) = subscribers::Entity::find_by_id(subscriber_id)
                .one(db)
                .await?
        {
            let mut active: subscribers::ActiveModel = s.into();
            active.timestamp = Set(Some(chrono::Utc::now().timestamp()));
            active.update(db).await?;
        }
    }

    Ok(ClickResult {
        link_id,
        subscriber_id,
        campaign_id,
        redirect_to,
        ares_emails_id,
    })
}

/// Record an open. `ares_emails_id` is `Some` for autoresponder opens,
/// `None` for campaign opens.
pub async fn record_open(
    db: &DatabaseConnection,
    campaign_id: i32,
    ares_emails_id: Option<i32>,
    subscriber_id: i32,
    req: &RequestInfo,
) -> AppResult<()> {
    if let Some(id) = ares_emails_id
        && ares_emails::Entity::find_by_id(id).one(db).await?.is_none()
    {
        return Err(AppError::NotFound(format!("autoresponder email {id}")));
    }
    let meta = event_meta(db, campaign_id, ares_emails_id, subscriber_id, req).await;
    record_event(
        db,
        campaign_id,
        ares_emails_id,
        subscriber_id,
        None,
        tracking_events::KIND_OPEN,
        &meta,
    )
    .await;
    Ok(())
}

async fn event_meta(
    db: &DatabaseConnection,
    campaign_id: i32,
    ares_emails_id: Option<i32>,
    subscriber_id: i32,
    req: &RequestInfo,
) -> EventMeta {
    let source = match ares_emails_id {
        Some(id) => ReportSource::AresEmail(id),
        None => ReportSource::Campaign(campaign_id),
    };
    let sent_at = deliveries::last_sent_at(db, source, subscriber_id)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "delivery lookup failed");
            None
        });
    let class = user_agent::classify(req, sent_at, chrono::Utc::now().timestamp());
    // Proxies and scanners say nothing about the reader's location.
    let geo = if class.is_machine() {
        None
    } else {
        req.ip.as_deref().and_then(geo::lookup)
    };
    EventMeta { class, geo }
}

fn clip(v: Option<String>, n: usize) -> Option<String> {
    v.map(|s| s.chars().take(n).collect())
}

/// Append a timestamped, classified event. Failures are logged, never
/// surfaced: tracking must not break the redirect/pixel.
async fn record_event(
    db: &DatabaseConnection,
    campaign_id: i32,
    ares_emails_id: Option<i32>,
    subscriber_id: i32,
    link_id: Option<i32>,
    kind: i16,
    meta: &EventMeta,
) {
    let geo = meta.geo.clone().unwrap_or_default();
    let row = tracking_events::ActiveModel {
        campaign_id: Set(if ares_emails_id.is_some() {
            None
        } else {
            Some(campaign_id)
        }),
        ares_email_id: Set(ares_emails_id),
        subscriber_id: Set(subscriber_id),
        link_id: Set(link_id),
        kind: Set(kind),
        created_at: Set(chrono::Utc::now().timestamp()),
        device: Set(Some(meta.class.device.as_str().to_string())),
        client: Set(clip(Some(meta.class.client.clone()), 64)),
        is_bot: Set(meta.class.is_bot),
        is_mpp: Set(meta.class.is_mpp),
        country: Set(geo.country.filter(|c| c.len() == 2)),
        region: Set(clip(geo.region, 128)),
        city: Set(clip(geo.city, 128)),
        ..Default::default()
    };
    if let Err(e) = row.insert(db).await {
        tracing::warn!(error = %e, "failed to record tracking event");
    }
}

/// Whether the subscriber already has a human open of this email.
async fn has_human_open(
    db: &DatabaseConnection,
    campaign_id: i32,
    ares_emails_id: Option<i32>,
    subscriber_id: i32,
) -> AppResult<bool> {
    use tracking_events::Column as T;
    let scope = match ares_emails_id {
        Some(id) => T::AresEmailId.eq(id),
        None => T::CampaignId.eq(campaign_id),
    };
    Ok(tracking_events::Entity::find()
        .filter(scope)
        .filter(T::SubscriberId.eq(subscriber_id))
        .filter(T::Kind.eq(tracking_events::KIND_OPEN))
        .filter(T::IsBot.eq(false))
        .filter(T::IsMpp.eq(false))
        .count(db)
        .await?
        > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(campaign: Option<i32>, ares: Option<i32>) -> links::Model {
        links::Model {
            id: 1,
            campaign_id: campaign,
            ares_emails_id: ares,
            link: Some("https://example.com".into()),
        }
    }

    #[test]
    fn clicks_only_count_for_the_links_own_email() {
        assert!(link_matches(&link(Some(7), None), 7));
        assert!(!link_matches(&link(Some(7), None), 8));
        assert!(!link_matches(&link(None, None), 7));
        // Autoresponder links: tokens carry campaign 0.
        assert!(link_matches(&link(None, Some(3)), 0));
        assert!(!link_matches(&link(None, Some(3)), 7));
        // Legacy autoresponder links stored under campaign 0.
        assert!(link_matches(&link(Some(0), None), 0));
    }

    /// Autoresponder opens land on the autoresponder email (and show in its
    /// report); legacy campaign-0 pixels still record. Needs
    /// `MAILER_TEST_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_autoresponder_opens_are_attributed() {
        use crate::services::reports::{ReportSource, summarize};
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let email = ares_emails::ActiveModel {
            from_name: Set(Some("Welcome".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let sub = subscribers::ActiveModel {
            email: Set(Some("ares-open@example.com".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let req = RequestInfo {
            user_agent: Some(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                 (KHTML, like Gecko) Chrome/120.0 Safari/537.36"
                    .into(),
            ),
            ip: None,
            is_head: false,
        };
        let before = summarize(&db, ReportSource::AresEmail(email.id))
            .await
            .unwrap()
            .unique_opens;
        record_open(&db, 0, Some(email.id), sub.id, &req)
            .await
            .unwrap();
        let after = summarize(&db, ReportSource::AresEmail(email.id))
            .await
            .unwrap();
        assert_eq!(after.unique_opens, before + 1);
        // Unknown autoresponder email: nothing recorded.
        assert!(matches!(
            record_open(&db, 0, Some(i32::MAX), sub.id, &req).await,
            Err(AppError::NotFound(_))
        ));
        // Old `/o/<campaign 0>/…` pixels keep working.
        record_open(&db, 0, None, sub.id, &req).await.unwrap();
        tracking_events::Entity::delete_many()
            .filter(tracking_events::Column::SubscriberId.eq(sub.id))
            .exec(&db)
            .await
            .unwrap();
        subscribers::Entity::delete_by_id(sub.id)
            .exec(&db)
            .await
            .unwrap();
        ares_emails::Entity::delete_by_id(email.id)
            .exec(&db)
            .await
            .unwrap();
    }
}
