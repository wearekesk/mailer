//! Provider webhook receivers for bounces, complaints and unsubscribes from
//! AWS SES (via SNS), Elastic Email, SendGrid and Mailjet.
//!
//! The handlers share three primitives in [`crate::services::subscribers`]:
//! [`mark_bounced`](crate::services::subscribers::mark_bounced),
//! [`record_soft_bounce`](crate::services::subscribers::record_soft_bounce)
//! and [`mark_complaint`](crate::services::subscribers::mark_complaint).
//!
//! Authentication:
//! - **SNS**: the `TopicArn` must be allowlisted: a topic created by a
//!   brand's SES event setup (`apps.ses_topic_arn`) or one listed in
//!   `SNS_TOPIC_ARNS`. Anything else is rejected (403) and never confirmed,
//!   since any AWS account can sign messages for its own topics. Then every
//!   message's signature is verified ([`sns`]) before it is processed.
//!   `SubscriptionConfirmation` messages are confirmed only after both
//!   checks, and only by GET-ting an `https://sns.<region>.amazonaws.com`
//!   `SubscribeURL`.
//! - **SendGrid / Mailjet / Elastic Email**: fail closed. Without
//!   `WEBHOOK_SECRET` these endpoints answer 404 and do nothing. With it,
//!   requests must carry it as `?token=…`, an `X-Webhook-Token` header, or
//!   the password of HTTP Basic auth (compared in constant time), or get a
//!   401.

pub mod sns;

use poem::{
    IntoResponse, Request, handler,
    http::{StatusCode, header},
    web::{Data, Json, Query},
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::AppState;
use crate::services::{deliveries, ses_events, subscribers};
use crate::utils::opaque_id::{List, OpaqueId};

/// Default threshold before soft-bounces are promoted to hard-bounce.
const HARD_BOUNCE_THRESHOLD: i32 = 3;
/// Environment variable holding the shared webhook secret.
pub const WEBHOOK_SECRET_ENV: &str = "WEBHOOK_SECRET";
/// Header that may carry the shared secret.
pub const WEBHOOK_TOKEN_HEADER: &str = "x-webhook-token";

// ── Shared secret ────────────────────────────────────────────────────────────

/// Constant-time comparison (hashing first so lengths don't leak either).
pub fn secret_matches(expected: &str, provided: &str) -> bool {
    let a = Sha256::digest(expected.as_bytes());
    let b = Sha256::digest(provided.as_bytes());
    a.as_slice().ct_eq(b.as_slice()).into()
}

/// Every candidate secret presented by the request: `?token=`, the
/// `X-Webhook-Token` header and the HTTP Basic password.
fn presented_tokens(req: &Request) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(q) = req.uri().query() {
        out.extend(
            url::form_urlencoded::parse(q.as_bytes())
                .filter(|(k, _)| k == "token")
                .map(|(_, v)| v.into_owned()),
        );
    }
    if let Some(v) = req
        .headers()
        .get(WEBHOOK_TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
    {
        out.push(v.trim().to_string());
    }
    if let Some(basic) = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
    {
        use base64::Engine;
        if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(basic.trim())
            && let Ok(s) = String::from_utf8(decoded)
            && let Some((_, pw)) = s.split_once(':')
        {
            out.push(pw.to_string());
        }
    }
    out
}

/// Whether a provider webhook request may proceed.
#[derive(Debug, PartialEq, Eq)]
pub enum WebhookAuth {
    Ok,
    /// No `WEBHOOK_SECRET` configured: the endpoint is disabled (404).
    Disabled,
    /// Missing or wrong token (401).
    Denied,
}

/// Fail closed: no secret configured disables the endpoint; otherwise one
/// presented token must match.
pub fn authorized(expected: Option<&str>, presented: &[String]) -> WebhookAuth {
    match expected {
        None => WebhookAuth::Disabled,
        Some(secret) => {
            if presented
                .iter()
                .fold(false, |acc, t| acc | secret_matches(secret, t))
            {
                WebhookAuth::Ok
            } else {
                WebhookAuth::Denied
            }
        }
    }
}

fn configured_secret() -> Option<String> {
    std::env::var(WEBHOOK_SECRET_ENV)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// `Err(status)` unless the request carries the configured secret.
fn check_secret(req: &Request, provider: &str) -> Result<(), StatusCode> {
    match authorized(configured_secret().as_deref(), &presented_tokens(req)) {
        WebhookAuth::Ok => Ok(()),
        WebhookAuth::Disabled => {
            tracing::warn!(provider, "webhook ignored: set WEBHOOK_SECRET to enable it");
            Err(StatusCode::NOT_FOUND)
        }
        WebhookAuth::Denied => {
            tracing::warn!(provider, "webhook rejected: missing or wrong token");
            Err(StatusCode::UNAUTHORIZED)
        }
    }
}

// ── AWS SNS ──────────────────────────────────────────────────────────────────

/// Outcome of authenticating an SNS POST.
enum SnsOutcome {
    /// Verified notification; the parsed inner `Message` JSON.
    Notification(Value),
    /// Handled (confirmation, unsubscribe confirmation, unparsable inner
    /// message) — respond 200 without processing.
    Done,
    /// Reject with this status.
    Reject(StatusCode),
}

/// Parse + allowlist + verify the SNS envelope; complete the subscription
/// handshake when appropriate.
async fn authenticate_sns(state: &AppState, body: &str) -> SnsOutcome {
    let msg = match sns::SnsMessage::parse(body) {
        Ok(m) => m,
        Err(_) => return SnsOutcome::Reject(StatusCode::BAD_REQUEST),
    };
    let known = match ses_events::is_known_topic(&state.db, &msg.topic_arn).await {
        Ok(k) => k,
        Err(e) => {
            tracing::error!(error = ?e, "SNS topic lookup failed");
            return SnsOutcome::Reject(StatusCode::SERVICE_UNAVAILABLE);
        }
    };
    authenticate_parsed(msg, known).await
}

/// [`authenticate_sns`] once the topic lookup is done.
async fn authenticate_parsed(msg: sns::SnsMessage, known_topic: bool) -> SnsOutcome {
    if !known_topic {
        tracing::warn!(
            topic = %msg.topic_arn,
            kind = %msg.kind,
            "SNS message from a topic that isn't allowlisted rejected \
             (run the brand's SES event setup or add it to SNS_TOPIC_ARNS)"
        );
        return SnsOutcome::Reject(StatusCode::FORBIDDEN);
    }
    if let Err(e) = sns::verify(&msg).await {
        tracing::warn!(error = %e, topic = %msg.topic_arn, "SNS message rejected");
        return SnsOutcome::Reject(match e {
            sns::SnsError::CertFetch(_) => StatusCode::SERVICE_UNAVAILABLE,
            sns::SnsError::Malformed
            | sns::SnsError::UnsupportedType(_)
            | sns::SnsError::UnsupportedVersion(_) => StatusCode::BAD_REQUEST,
            _ => StatusCode::FORBIDDEN,
        });
    }
    match msg.kind.as_str() {
        "SubscriptionConfirmation" => {
            confirm_subscription(msg.subscribe_url.as_deref().unwrap_or_default()).await;
            SnsOutcome::Done
        }
        "Notification" => match serde_json::from_str(&msg.message) {
            Ok(v) => SnsOutcome::Notification(v),
            Err(_) => SnsOutcome::Done,
        },
        _ => SnsOutcome::Done,
    }
}

/// GET the (already signature-verified) `SubscribeURL`, but only if it is an
/// `https://sns.<region>.amazonaws.com` URL.
async fn confirm_subscription(url: &str) {
    if !sns::is_sns_url(url) {
        tracing::warn!(url, "SNS SubscribeURL is not an SNS endpoint; ignoring");
        return;
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let result = match client {
        Ok(c) => c.get(url).send().await,
        Err(e) => {
            tracing::warn!(error = ?e, "SNS client build failed");
            return;
        }
    };
    match result {
        Ok(resp) if resp.status().is_success() => tracing::info!("SNS subscription confirmed"),
        Ok(resp) => tracing::warn!(status = %resp.status(), "SNS confirmation failed"),
        Err(e) => tracing::warn!(error = ?e, "SNS SubscribeURL fetch failed"),
    }
}

/// `POST /webhooks/sns/bounce`. SNS posts JSON with `Content-Type:
/// text/plain`, so the body is read as a string.
#[handler]
pub async fn sns_bounce(body: String, Data(state): Data<&AppState>) -> StatusCode {
    let message = match authenticate_sns(state, &body).await {
        SnsOutcome::Notification(m) => m,
        SnsOutcome::Done => return StatusCode::OK,
        SnsOutcome::Reject(s) => return s,
    };
    let Some(bounce) = message.get("bounce") else {
        return StatusCode::OK;
    };

    let bounce_type = bounce
        .get("bounceType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let bounce_subtype = bounce
        .get("bounceSubType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let recipients = bounce
        .get("bouncedRecipients")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    for r in recipients {
        let Some(email) = r.get("emailAddress").and_then(|v| v.as_str()) else {
            continue;
        };
        if !subscribers::is_valid_email(email) {
            continue;
        }
        let result = match bounce_type {
            "Permanent" => subscribers::mark_bounced(&state.db, email)
                .await
                .map(|_| ()),
            "Transient" if bounce_subtype != "General" => {
                subscribers::record_soft_bounce(&state.db, email, HARD_BOUNCE_THRESHOLD).await
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            tracing::error!(error = ?e, "sns_bounce update failed");
        }
    }
    attribute_legacy(state, &message).await;
    StatusCode::OK
}

/// `POST /webhooks/sns/complaint`
#[handler]
pub async fn sns_complaint(body: String, Data(state): Data<&AppState>) -> StatusCode {
    let message = match authenticate_sns(state, &body).await {
        SnsOutcome::Notification(m) => m,
        SnsOutcome::Done => return StatusCode::OK,
        SnsOutcome::Reject(s) => return s,
    };
    let Some(complaint) = message.get("complaint") else {
        return StatusCode::OK;
    };
    let recipients = complaint
        .get("complainedRecipients")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for r in recipients {
        let Some(email) = r.get("emailAddress").and_then(|v| v.as_str()) else {
            continue;
        };
        if !subscribers::is_valid_email(email) {
            continue;
        }
        if let Err(e) = subscribers::mark_complaint(&state.db, email).await {
            tracing::error!(error = ?e, "sns_complaint update failed");
        }
    }
    attribute_legacy(state, &message).await;
    StatusCode::OK
}

/// Attribute a legacy bounce/complaint notification to its delivery row
/// (status only; the handlers above update the subscriber flags).
async fn attribute_legacy(state: &AppState, message: &Value) {
    if let Some(ev) = deliveries::parse_ses_event(message)
        && let Err(e) = deliveries::attribute(&state.db, &ev).await
    {
        tracing::warn!(error = ?e, "delivery attribution failed");
    }
}

/// `POST /webhooks/sns/events` — SES configuration-set event publishing
/// (Delivery, Bounce, Complaint, Reject, Rendering Failure). Verified like
/// the other SNS endpoints; each event updates its `deliveries` row and the
/// subscriber flags exactly as `/bounce` and `/complaint` do.
#[handler]
pub async fn sns_events(body: String, Data(state): Data<&AppState>) -> StatusCode {
    let message = match authenticate_sns(state, &body).await {
        SnsOutcome::Notification(m) => m,
        SnsOutcome::Done => return StatusCode::OK,
        SnsOutcome::Reject(s) => return s,
    };
    let Some(ev) = deliveries::parse_ses_event(&message) else {
        return StatusCode::OK;
    };
    match deliveries::apply_ses_event(&state.db, &ev, HARD_BOUNCE_THRESHOLD).await {
        Ok(()) => StatusCode::OK,
        Err(e) => {
            tracing::error!(error = ?e, "ses event processing failed");
            // Let SNS retry.
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// `POST /webhooks/sns/confirm` — explicit endpoint for the topic
/// subscription handshake (the bounce/complaint endpoints handle it too).
#[handler]
pub async fn sns_confirm(body: String, Data(state): Data<&AppState>) -> StatusCode {
    match authenticate_sns(state, &body).await {
        SnsOutcome::Reject(s) => s,
        _ => StatusCode::OK,
    }
}

// ── Elastic Email ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ElasticEmailQuery {
    /// Event status: `AbuseReport`, `Error`, `Unsubscribed`, etc.
    #[serde(default)]
    pub status: Option<String>,
    /// Bounce subcategory used to detect hard bounces.
    #[serde(default)]
    pub category: Option<String>,
    /// Recipient email address.
    #[serde(default)]
    pub to: Option<String>,
    /// Encrypted list id, sent back as the `postback` parameter.
    #[serde(default)]
    pub postback: Option<String>,
}

const ELASTICEMAIL_HARD_BOUNCE_CATEGORIES: &[&str] =
    &["BlackListed", "AccountProblem", "DNSProblem", "NoMailbox"];

/// `POST /webhooks/elasticemail` — Elastic Email sends events as query
/// parameters.
#[handler]
pub async fn elasticemail(
    req: &Request,
    Query(q): Query<ElasticEmailQuery>,
    Data(state): Data<&AppState>,
) -> StatusCode {
    if let Err(status) = check_secret(req, "elasticemail") {
        return status;
    }
    let problem_email = q.to.as_deref().unwrap_or("");
    if !subscribers::is_valid_email(problem_email) {
        return StatusCode::OK;
    }
    let status = q.status.as_deref().unwrap_or("");
    let category = q.category.as_deref().unwrap_or("");
    let list_id = q.postback.as_deref().and_then(parse_list_token);

    if ELASTICEMAIL_HARD_BOUNCE_CATEGORIES.contains(&category) {
        if let Err(e) = subscribers::mark_bounced(&state.db, problem_email).await {
            tracing::error!(error = ?e, "elasticemail mark_bounced failed");
        }
        return StatusCode::OK;
    }

    match status {
        "AbuseReport" => {
            if let Err(e) = subscribers::mark_complaint(&state.db, problem_email).await {
                tracing::error!(error = ?e, "elasticemail complaint failed");
            }
        }
        "Unsubscribed" => {
            if let Some(list_id) = list_id {
                let _ = subscribers::unsubscribe(&state.db, problem_email, list_id).await;
            }
        }
        _ => {}
    }
    StatusCode::OK
}

// ── Mailjet ──────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct MailjetEvent {
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default, rename = "CustomID")]
    pub custom_id: Option<String>,
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub hard_bounce: Option<Value>,
}

/// `POST /webhooks/mailjet`
#[handler]
pub async fn mailjet(
    req: &Request,
    Json(events): Json<Vec<MailjetEvent>>,
    Data(state): Data<&AppState>,
) -> StatusCode {
    if let Err(status) = check_secret(req, "mailjet") {
        return status;
    }
    for evt in events {
        let Some(email) = evt.email.as_deref() else {
            continue;
        };
        if !subscribers::is_valid_email(email) {
            continue;
        }
        let list_id = evt.custom_id.as_deref().and_then(parse_list_token);
        let event = evt.event.as_deref().unwrap_or("");
        let hard_bounce = is_truthy(evt.hard_bounce.as_ref());

        match event {
            "bounce" if hard_bounce => {
                let _ = subscribers::mark_bounced(&state.db, email).await;
            }
            "spam" => {
                let _ = subscribers::mark_complaint(&state.db, email).await;
            }
            "unsub" => {
                if let Some(list_id) = list_id {
                    let _ = subscribers::unsubscribe(&state.db, email, list_id).await;
                }
            }
            _ => {}
        }
    }
    StatusCode::OK
}

// ── SendGrid ─────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct SendGridEvent {
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub event: Option<String>,
    /// SendGrid sends an array of category strings.
    #[serde(default)]
    pub category: Vec<String>,
}

/// `POST /webhooks/sendgrid`
#[handler]
pub async fn sendgrid(
    req: &Request,
    Json(events): Json<Vec<SendGridEvent>>,
    Data(state): Data<&AppState>,
) -> impl IntoResponse {
    if let Err(status) = check_secret(req, "sendgrid") {
        return status;
    }
    for evt in events {
        let Some(email) = evt.email.as_deref() else {
            continue;
        };
        if !subscribers::is_valid_email(email) {
            continue;
        }
        let list_id = evt
            .category
            .first()
            .and_then(|s| parse_list_token(s.as_str()));
        let event = evt.event.as_deref().unwrap_or("");

        match event {
            "bounce" => {
                let _ = subscribers::mark_bounced(&state.db, email).await;
            }
            "spamreport" => {
                let _ = subscribers::mark_complaint(&state.db, email).await;
            }
            "unsubscribe" => {
                if let Some(list_id) = list_id {
                    let _ = subscribers::unsubscribe(&state.db, email, list_id).await;
                }
            }
            _ => {}
        }
    }
    StatusCode::OK
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn parse_list_token(token: &str) -> Option<i32> {
    token.parse::<OpaqueId<List>>().ok().map(|id| id.raw())
}

#[cfg(test)]
mod tests {
    use super::*;
    use poem::http::HeaderValue;

    fn req(uri: &str, headers: &[(&'static str, &str)]) -> Request {
        let mut r = Request::builder().uri(uri.parse().unwrap()).finish();
        for (k, v) in headers {
            r.headers_mut()
                .insert(*k, HeaderValue::from_str(v).unwrap());
        }
        r
    }

    #[test]
    fn constant_time_secret_compare() {
        assert!(secret_matches("s3cret", "s3cret"));
        assert!(!secret_matches("s3cret", "s3cre"));
        assert!(!secret_matches("s3cret", ""));
    }

    #[test]
    fn tokens_from_query_header_and_basic_auth() {
        let r = req("/webhooks/sendgrid?a=1&token=abc", &[]);
        assert_eq!(presented_tokens(&r), vec!["abc"]);
        let r = req("/webhooks/mailjet", &[("x-webhook-token", " def ")]);
        assert_eq!(presented_tokens(&r), vec!["def"]);
        // user:ghi
        let r = req(
            "/webhooks/mailjet",
            &[("authorization", "Basic dXNlcjpnaGk=")],
        );
        assert_eq!(presented_tokens(&r), vec!["ghi"]);
        assert!(presented_tokens(&req("/webhooks/mailjet", &[])).is_empty());
    }

    #[test]
    fn webhooks_fail_closed() {
        assert_eq!(authorized(None, &[]), WebhookAuth::Disabled);
        assert_eq!(
            authorized(None, &["anything".into()]),
            WebhookAuth::Disabled
        );
        assert_eq!(
            authorized(Some("k"), &["x".into(), "k".into()]),
            WebhookAuth::Ok
        );
        assert_eq!(authorized(Some("k"), &["x".into()]), WebhookAuth::Denied);
        assert_eq!(authorized(Some("k"), &[]), WebhookAuth::Denied);
    }

    const CONFIRMATION_V2: &str =
        include_str!("../../../tests/fixtures/sns/subscription_confirmation_v2.json");
    const NOTIFICATION_V2: &str = include_str!("../../../tests/fixtures/sns/notification_v2.json");
    const CERT: &str = include_str!("../../../tests/fixtures/sns/signing-cert.pem");

    fn parsed(raw: &str) -> sns::SnsMessage {
        sns::SnsMessage::parse(raw).unwrap()
    }

    #[tokio::test]
    async fn sns_rejects_untrusted_certs() {
        let mut m = parsed(CONFIRMATION_V2);
        m.signing_cert_url = "https://evil.example.com/cert.pem".into();
        assert!(matches!(
            authenticate_parsed(m, true).await,
            SnsOutcome::Reject(StatusCode::FORBIDDEN)
        ));
    }

    /// Validly signed messages from a topic that isn't allowlisted are
    /// refused before any verification or confirmation.
    #[tokio::test]
    async fn sns_rejects_unknown_topics() {
        for raw in [CONFIRMATION_V2, NOTIFICATION_V2] {
            let m = parsed(raw);
            // Signature is valid for the fixture certificate…
            let key =
                sns::public_key_from_pem(CERT.as_bytes(), std::time::SystemTime::now()).unwrap();
            sns::verify_with_key(&m, &key).unwrap();
            // …but the topic is unknown.
            assert!(matches!(
                authenticate_parsed(m, false).await,
                SnsOutcome::Reject(StatusCode::FORBIDDEN)
            ));
        }
    }

    #[tokio::test]
    async fn sns_accepts_known_topics() {
        let mut m = parsed(NOTIFICATION_V2);
        // Unique, pre-cached certificate URL: no network.
        m.signing_cert_url =
            "https://sns.test-webhooks-1.amazonaws.com/SimpleNotificationService-t.pem".into();
        let key = sns::public_key_from_pem(CERT.as_bytes(), std::time::SystemTime::now()).unwrap();
        sns::cache_key(&m.signing_cert_url, &key);
        match authenticate_parsed(m, true).await {
            SnsOutcome::Notification(v) => assert_eq!(v["notificationType"], "Bounce"),
            _ => panic!("expected the notification"),
        }
    }
}

/// Mailjet's `hard_bounce`: `true`, a nonzero number, or `"true"`/`"1"`.
/// Anything else (including `0`, `"false"`, `"0"`) is a soft bounce.
fn is_truthy(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1"),
        _ => false,
    }
}

#[cfg(test)]
mod hard_bounce_tests {
    use super::*;

    #[test]
    fn only_true_values_are_hard_bounces() {
        for v in [
            serde_json::json!(true),
            serde_json::json!(1),
            serde_json::json!("true"),
            serde_json::json!("1"),
        ] {
            assert!(is_truthy(Some(&v)), "{v}");
        }
        for v in [
            serde_json::json!(false),
            serde_json::json!(0),
            serde_json::json!("false"),
            serde_json::json!("0"),
            serde_json::json!(null),
        ] {
            assert!(!is_truthy(Some(&v)), "{v}");
        }
        assert!(!is_truthy(None));
    }
}
