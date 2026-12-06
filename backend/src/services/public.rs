//! Public (unauthenticated) subscription flow: subscribe form, double
//! opt-in confirmation, unsubscribe, preferences and GDPR data deletion.
//!
//! Callers are anonymous; they prove access with opaque list/subscriber
//! tokens (already decoded into ids by the caller). Every operation checks
//! that the subscriber belongs to the list (and the list to its brand) and
//! then acts as the system. Rate limiting happens at the API edge
//! (`services::rate_limit::Bucket::Public`).

use std::collections::HashSet;

use sea_orm::{
    ColumnTrait, Condition, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
    TransactionTrait,
};

use crate::database::entities::{apps, lists, subscribers, subscribers_seg};
use crate::services::lists::{CustomField, custom_fields_of};
use crate::services::subscribers::{
    self as subs, Source, SubscribeOutcome, SubscribeParams, is_valid_email,
};
use crate::utils::config::Config;
use crate::utils::errors::{AppError, AppResult};
use crate::utils::opaque_id::{List, OpaqueId, Subscriber};

/// Public origin for links in emails (the Next.js app).
pub fn public_base(config: &Config) -> String {
    config
        .frontend_url
        .clone()
        .unwrap_or_else(|| config.app_url.clone())
        .trim_end_matches('/')
        .to_string()
}

#[derive(Debug, Clone)]
pub struct PublicBrand {
    pub name: String,
    pub logo_url: Option<String>,
}

impl From<&apps::Model> for PublicBrand {
    fn from(b: &apps::Model) -> Self {
        Self {
            name: b.app_name.clone().unwrap_or_default(),
            logo_url: crate::services::brands::logo_url(b),
        }
    }
}

/// `j***@example.com`
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first: String = local.chars().take(1).collect();
            format!("{first}***@{domain}")
        }
        None => "***".into(),
    }
}

fn nonempty(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

async fn list_and_brand(
    db: &DatabaseConnection,
    list_id: i32,
) -> AppResult<Option<(lists::Model, apps::Model)>> {
    let Some(list) = lists::Entity::find_by_id(list_id).one(db).await? else {
        return Ok(None);
    };
    let Some(brand_id) = list.app else {
        return Ok(None);
    };
    Ok(apps::Entity::find_by_id(brand_id)
        .one(db)
        .await?
        .map(|b| (list, b)))
}

/// Subscriber `sub_id` if it is on `list_id`.
async fn member(
    db: &DatabaseConnection,
    list_id: i32,
    sub_id: i32,
) -> AppResult<Option<(subscribers::Model, lists::Model, apps::Model)>> {
    let Some((list, brand)) = list_and_brand(db, list_id).await? else {
        return Ok(None);
    };
    let Some(sub) = subscribers::Entity::find_by_id(sub_id).one(db).await? else {
        return Ok(None);
    };
    if sub.list != Some(list.id) {
        return Ok(None);
    }
    Ok(Some((sub, list, brand)))
}

// ── Subscribe form ───────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ListForm {
    pub list_name: String,
    pub brand: PublicBrand,
    pub double_opt_in: bool,
    pub custom_fields: Vec<CustomField>,
    pub gdpr_enabled: bool,
    pub marketing_permission: Option<String>,
    pub what_to_expect: Option<String>,
    pub recaptcha_site_key: Option<String>,
}

pub async fn list_form(db: &DatabaseConnection, list_id: i32) -> AppResult<Option<ListForm>> {
    Ok(list_and_brand(db, list_id)
        .await?
        .map(|(list, brand)| ListForm {
            list_name: list.name.clone().unwrap_or_default(),
            brand: (&brand).into(),
            double_opt_in: list.opt_in.unwrap_or(0) == 1,
            custom_fields: custom_fields_of(&list),
            gdpr_enabled: list.gdpr_enabled.unwrap_or(0) == 1,
            marketing_permission: nonempty(list.marketing_permission.clone()),
            what_to_expect: nonempty(list.what_to_expect.clone()),
            recaptcha_site_key: nonempty(brand.recaptcha_sitekey.clone()),
        }))
}

#[derive(Debug, Clone, Default)]
pub struct SubscribeInput {
    pub list_id: i32,
    pub email: String,
    pub name: Option<String>,
    pub custom_fields: Vec<(String, Option<String>)>,
    pub gdpr_consent: bool,
    pub recaptcha_token: Option<String>,
    /// Honeypot; non-empty means a bot.
    pub website: Option<String>,
    pub referrer: Option<String>,
    pub ip: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SubscribeResult {
    pub outcome: SubscribeOutcome,
    pub redirect_url: Option<String>,
}

/// Verify a reCAPTCHA v2 token with Google.
async fn verify_recaptcha(secret: &str, token: &str, ip: Option<&str>) -> bool {
    let body = {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        ser.append_pair("secret", secret)
            .append_pair("response", token);
        if let Some(ip) = ip {
            ser.append_pair("remoteip", ip);
        }
        ser.finish()
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let Ok(client) = client else { return false };
    let resp = client
        .post("https://www.google.com/recaptcha/api/siteverify")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await;
    match resp {
        Ok(r) => r
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| v.get("success").and_then(|s| s.as_bool()))
            .unwrap_or(false),
        Err(e) => {
            tracing::warn!(error = %e, "reCAPTCHA verification failed");
            false
        }
    }
}

pub async fn subscribe(
    db: &DatabaseConnection,
    public_url: &str,
    input: SubscribeInput,
) -> AppResult<SubscribeResult> {
    let Some((list, brand)) = list_and_brand(db, input.list_id).await? else {
        return Ok(SubscribeResult {
            outcome: SubscribeOutcome::InvalidList,
            redirect_url: None,
        });
    };
    let opt_in = list.opt_in.unwrap_or(0) == 1;
    // Bots that fill the honeypot get a plausible answer and nothing else.
    if nonempty(input.website.clone()).is_some() {
        return Ok(SubscribeResult {
            outcome: if opt_in {
                SubscribeOutcome::ConfirmationSent
            } else {
                SubscribeOutcome::Subscribed
            },
            redirect_url: None,
        });
    }
    let email = input.email.trim().to_lowercase();
    if !is_valid_email(&email) {
        return Err(AppError::validation("email", "Enter a valid email address"));
    }
    if let Some(secret) = nonempty(brand.recaptcha_secretkey.clone()) {
        let token = nonempty(input.recaptcha_token.clone())
            .ok_or_else(|| AppError::validation("recaptchaToken", "Please complete the captcha"))?;
        if !verify_recaptcha(&secret, &token, input.ip.as_deref()).await {
            return Err(AppError::validation(
                "recaptchaToken",
                "Captcha verification failed",
            ));
        }
    }
    // Validate custom fields against the list (unknown names are ignored).
    let fields = custom_fields_of(&list);
    let mut cf = Vec::new();
    for (name, value) in input.custom_fields {
        if let Some(f) = fields
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(name.trim()))
        {
            crate::services::lists::normalize_value(
                &f.name,
                f.kind,
                value.as_deref().unwrap_or(""),
            )?;
            cf.push((f.name.clone(), value));
        }
    }
    let mut params = SubscribeParams::new(list.id, email, public_url);
    params.name = nonempty(input.name);
    params.ip = input.ip;
    params.referrer = nonempty(input.referrer).map(|r| r.chars().take(500).collect());
    params.gdpr = input.gdpr_consent;
    params.custom_fields = cf;
    params.source = Source::Form;
    let outcome = subs::subscribe(db, params).await?;
    let redirect_url = match outcome {
        SubscribeOutcome::Subscribed => nonempty(list.subscribed_url.clone()),
        SubscribeOutcome::AlreadySubscribed => nonempty(list.already_subscribed_url.clone()),
        _ => None,
    };
    Ok(SubscribeResult {
        outcome,
        redirect_url,
    })
}

// ── Confirm ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ConfirmResult {
    pub ok: bool,
    pub list_name: Option<String>,
    pub brand: Option<PublicBrand>,
    pub redirect_url: Option<String>,
}

pub async fn confirm(
    db: &DatabaseConnection,
    public_url: &str,
    list_id: i32,
    subscriber_id: i32,
) -> AppResult<ConfirmResult> {
    let Some((sub, list, brand)) = member(db, list_id, subscriber_id).await? else {
        return Ok(ConfirmResult {
            ok: false,
            list_name: None,
            brand: None,
            redirect_url: None,
        });
    };
    let ok = sub.unsubscribed != Some(1)
        && sub.bounced != Some(1)
        && sub.complaint != Some(1)
        && subs::confirm_subscription(db, sub.id, list.id, public_url).await?;
    Ok(ConfirmResult {
        ok,
        list_name: list.name.clone(),
        brand: Some((&brand).into()),
        redirect_url: if ok {
            nonempty(list.confirm_url.clone())
        } else {
            None
        },
    })
}

// ── Unsubscribe ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct UnsubscribePreview {
    pub email_masked: String,
    pub list_name: String,
    pub brand: PublicBrand,
    pub already_unsubscribed: bool,
    pub applies_to_all_lists: bool,
}

pub async fn unsubscribe_preview(
    db: &DatabaseConnection,
    list_id: i32,
    subscriber_id: i32,
) -> AppResult<Option<UnsubscribePreview>> {
    Ok(member(db, list_id, subscriber_id)
        .await?
        .map(|(sub, list, brand)| UnsubscribePreview {
            email_masked: mask_email(sub.email.as_deref().unwrap_or("")),
            list_name: list.name.clone().unwrap_or_default(),
            brand: (&brand).into(),
            already_unsubscribed: sub.unsubscribed == Some(1),
            applies_to_all_lists: list.unsubscribe_all_list.unwrap_or(0) == 1,
        }))
}

#[derive(Debug, Clone)]
pub struct UnsubscribeResult {
    pub ok: bool,
    pub redirect_url: Option<String>,
}

pub async fn unsubscribe(
    db: &DatabaseConnection,
    public_url: &str,
    list_id: i32,
    subscriber_id: i32,
) -> AppResult<UnsubscribeResult> {
    let Some((sub, list, _)) = member(db, list_id, subscriber_id).await? else {
        return Ok(UnsubscribeResult {
            ok: false,
            redirect_url: None,
        });
    };
    let email = sub.email.clone().unwrap_or_default();
    subs::unsubscribe_row(db, sub, public_url).await?;
    if list.unsubscribe_all_list.unwrap_or(0) == 1 && !email.is_empty() {
        subs::unsubscribe_all_in_brand(db, &email, list.id).await?;
    }
    Ok(UnsubscribeResult {
        ok: true,
        redirect_url: nonempty(list.unsubscribed_url.clone()),
    })
}

// ── Preferences ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct PreferenceList {
    pub list_id: i32,
    pub name: String,
    pub subscribed: bool,
}

#[derive(Debug, Clone)]
pub struct Preferences {
    pub email_masked: String,
    pub brand: PublicBrand,
    pub lists: Vec<PreferenceList>,
}

fn is_active(s: &subscribers::Model) -> bool {
    s.unsubscribed != Some(1) && s.bounced != Some(1) && s.complaint != Some(1)
}

/// Lists shown on the preferences page and the subscriber's rows on them.
async fn preference_state(
    db: &DatabaseConnection,
    brand: &apps::Model,
    email: &str,
) -> AppResult<(Vec<lists::Model>, Vec<subscribers::Model>)> {
    let brand_lists = lists::Entity::find()
        .filter(lists::Column::App.eq(brand.id))
        .filter(
            Condition::any()
                .add(lists::Column::Hide.eq(0i16))
                .add(lists::Column::Hide.is_null()),
        )
        .order_by_asc(lists::Column::Name)
        .all(db)
        .await?;
    let rows = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(email))
        .filter(subscribers::Column::List.is_in(brand_lists.iter().map(|l| l.id)))
        .all(db)
        .await?;
    // "Hide lists from preferences": only show lists the subscriber is on.
    let shown = if brand.hide_lists.unwrap_or(0) == 1 {
        let on: HashSet<i32> = rows.iter().filter_map(|r| r.list).collect();
        brand_lists
            .into_iter()
            .filter(|l| on.contains(&l.id))
            .collect()
    } else {
        brand_lists
    };
    Ok((shown, rows))
}

fn build_preferences(
    email: &str,
    brand: &apps::Model,
    shown: &[lists::Model],
    rows: &[subscribers::Model],
) -> Preferences {
    Preferences {
        email_masked: mask_email(email),
        brand: brand.into(),
        lists: shown
            .iter()
            .map(|l| PreferenceList {
                list_id: l.id,
                name: l.name.clone().unwrap_or_default(),
                subscribed: rows.iter().any(|r| r.list == Some(l.id) && is_active(r)),
            })
            .collect(),
    }
}

pub async fn preferences(
    db: &DatabaseConnection,
    list_id: i32,
    subscriber_id: i32,
) -> AppResult<Option<Preferences>> {
    let Some((sub, _, brand)) = member(db, list_id, subscriber_id).await? else {
        return Ok(None);
    };
    let email = sub.email.clone().unwrap_or_default();
    let (shown, rows) = preference_state(db, &brand, &email).await?;
    Ok(Some(build_preferences(&email, &brand, &shown, &rows)))
}

pub async fn save_preferences(
    db: &DatabaseConnection,
    public_url: &str,
    list_id: i32,
    subscriber_id: i32,
    wanted: &[i32],
) -> AppResult<Option<Preferences>> {
    let Some((sub, _, brand)) = member(db, list_id, subscriber_id).await? else {
        return Ok(None);
    };
    let email = sub.email.clone().unwrap_or_default();
    let (shown, rows) = preference_state(db, &brand, &email).await?;
    let wanted: HashSet<i32> = wanted.iter().copied().collect();
    for l in &shown {
        let row = rows.iter().find(|r| r.list == Some(l.id));
        let active = row.is_some_and(is_active);
        let want = wanted.contains(&l.id);
        if want && !active {
            if row.is_some_and(|r| r.bounced == Some(1) || r.complaint == Some(1)) {
                continue;
            }
            let mut p = SubscribeParams::new(l.id, email.clone(), public_url);
            p.name = sub.name.clone();
            p.gdpr = sub.gdpr == Some(1);
            p.silent = true;
            p.source = Source::Form;
            subs::subscribe(db, p).await?;
        } else if !want && active {
            subs::unsubscribe_row(db, row.cloned().expect("active row"), public_url).await?;
        }
    }
    let (shown, rows) = preference_state(db, &brand, &email).await?;
    Ok(Some(build_preferences(&email, &brand, &shown, &rows)))
}

// ── GDPR data deletion ───────────────────────────────────────────────────────

const DELETION_TAG: &str = "data-deletion";
/// Deletion links are valid for 48 hours.
pub const DELETION_TTL_SECS: i64 = 48 * 3600;

/// Signed `list.subscriber.expires.signature` token.
pub fn deletion_token(list_id: i32, subscriber_id: i32, expires: i64) -> String {
    let payload = format!(
        "{}.{}.{expires}",
        OpaqueId::<List>::new(list_id),
        OpaqueId::<Subscriber>::new(subscriber_id)
    );
    let sig = crate::utils::crypto::sign(DELETION_TAG, &payload);
    format!("{payload}.{sig}")
}

/// `(list_id, subscriber_id)` of a valid, unexpired token.
pub fn parse_deletion_token(token: &str, now: i64) -> Option<(i32, i32)> {
    let (payload, sig) = token.trim().rsplit_once('.')?;
    if !crate::utils::crypto::verify_signature(DELETION_TAG, payload, sig) {
        return None;
    }
    let mut parts = payload.split('.');
    let list: OpaqueId<List> = parts.next()?.parse().ok()?;
    let sub: OpaqueId<Subscriber> = parts.next()?.parse().ok()?;
    let expires: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || expires < now {
        return None;
    }
    Some((list.raw(), sub.raw()))
}

/// Email a confirmation link for deleting `email`'s data. Silently does
/// nothing for unknown addresses (callers always answer the same way).
pub async fn request_data_deletion(
    db: &DatabaseConnection,
    public_url: &str,
    list_id: i32,
    email: &str,
) -> AppResult<()> {
    let email = email.trim().to_lowercase();
    if !is_valid_email(&email) {
        return Err(AppError::validation("email", "Enter a valid email address"));
    }
    let Some((list, brand)) = list_and_brand(db, list_id).await? else {
        return Ok(());
    };
    let Some(sub) = subscribers::Entity::find()
        .filter(subscribers::Column::List.eq(list.id))
        .filter(subscribers::Column::Email.eq(&email))
        .one(db)
        .await?
    else {
        return Ok(());
    };
    let expires = chrono::Utc::now().timestamp() + DELETION_TTL_SECS;
    let link = format!(
        "{}/data-deletion/confirm?token={}",
        public_url.trim_end_matches('/'),
        deletion_token(list.id, sub.id, expires)
    );
    let brand_name = brand.app_name.clone().unwrap_or_else(|| "us".into());
    let safe_brand = html_escape::encode_text(&brand_name);
    let html = format!(
        "<p>We received a request to delete the data {safe_brand} holds about {email}.</p>\
         <p><a href=\"{link}\">Confirm deletion</a> (valid for 48 hours).</p>\
         <p>If you didn't ask for this, ignore this email and nothing will change.</p>",
        email = html_escape::encode_text(&email),
    );
    let plain = format!(
        "We received a request to delete the data {brand_name} holds about {email}.\n\n\
         Confirm deletion (valid for 48 hours): {link}\n\n\
         If you didn't ask for this, ignore this email and nothing will change."
    );
    let from_email = brand
        .from_email
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "no-reply@mailer.local".into());
    let res = crate::services::mailer::send_via_brand(
        &brand,
        crate::services::mailer::OutboundEmail {
            from_name: brand
                .from_name
                .clone()
                .unwrap_or_else(|| brand_name.clone()),
            reply_to: brand.reply_to.clone().unwrap_or_else(|| from_email.clone()),
            from_email,
            to_email: email.clone(),
            to_name: sub.name.clone(),
            subject: format!("Confirm deleting your data from {brand_name}"),
            html,
            plain,
            attachments: Vec::new(),
            ..Default::default()
        },
    )
    .await;
    if let Err(e) = res {
        tracing::error!(error = %e, list_id, "data deletion email failed");
    }
    Ok(())
}

/// Delete every subscriber row of the token's email address across the
/// brand's lists. Returns `false` for invalid/expired tokens.
pub async fn confirm_data_deletion(db: &DatabaseConnection, token: &str) -> AppResult<bool> {
    let Some((list_id, sub_id)) = parse_deletion_token(token, chrono::Utc::now().timestamp())
    else {
        return Ok(false);
    };
    let Some((sub, _, brand)) = member(db, list_id, sub_id).await? else {
        // Already deleted (e.g. link clicked twice).
        return Ok(true);
    };
    let email = sub.email.clone().unwrap_or_default().to_lowercase();
    let list_ids: Vec<i32> = lists::Entity::find()
        .select_only()
        .column(lists::Column::Id)
        .filter(lists::Column::App.eq(brand.id))
        .into_tuple()
        .all(db)
        .await?;
    let txn = db.begin().await?;
    let ids: Vec<i32> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .filter(subscribers::Column::List.is_in(list_ids))
        .filter(
            Condition::any()
                .add(subscribers::Column::Email.eq(&email))
                .add(subscribers::Column::Id.eq(sub.id)),
        )
        .into_tuple()
        .all(&txn)
        .await?;
    subscribers_seg::Entity::delete_many()
        .filter(subscribers_seg::Column::SubscriberId.is_in(ids.clone()))
        .exec(&txn)
        .await?;
    subscribers::Entity::delete_many()
        .filter(subscribers::Column::Id.is_in(ids))
        .exec(&txn)
        .await?;
    txn.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_email() {
        assert_eq!(mask_email("jane@example.com"), "j***@example.com");
        assert_eq!(mask_email("nope"), "***");
    }

    #[test]
    fn deletion_token_round_trip() {
        crate::utils::crypto::init_secret("test-secret");
        let t = deletion_token(4, 9, 1_000);
        assert_eq!(parse_deletion_token(&t, 999), Some((4, 9)));
        assert_eq!(parse_deletion_token(&t, 1_001), None);
        let tampered = t.replacen(".1000.", ".9999.", 1);
        assert_eq!(parse_deletion_token(&tampered, 0), None);
        assert_eq!(parse_deletion_token("garbage", 0), None);
    }
}
