//! Outbound email: SMTP via lettre, or the SES v2 `SendEmail` API with the
//! same raw MIME message (so attachments and custom headers such as
//! `List-Unsubscribe` behave identically). [`for_brand`] picks the provider
//! for every outbound email from the brand's sending method; `StubMailer`
//! backs tests and brands without one.
//!
//! [`EmailProvider::send`] returns the provider message id: the SES
//! `MessageId` for the API, the generated `Message-ID` (without angle
//! brackets) for SMTP. It is stored on the `deliveries` row so SES events
//! can be attributed.

use async_trait::async_trait;
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};

use crate::database::entities::email_format::EmailFormat;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use std::sync::{Arc, OnceLock};

use sea_orm::ConnectionTrait;

use crate::database::entities::apps;
use crate::services::ses::SesCredentials;
use crate::utils::errors::AppError;

/// `apps.send_method` values.
pub const SEND_METHOD_SMTP: &str = "smtp";
pub const SEND_METHOD_SES: &str = "ses";

/// One outbound email.
#[derive(Debug, Clone, Default)]
pub struct OutboundEmail {
    pub from_name: String,
    pub from_email: String,
    pub to_email: String,
    pub to_name: Option<String>,
    pub reply_to: String,
    pub subject: String,
    pub html: String,
    pub plain: String,
    /// File attachments, included on the outbound MIME message as a
    /// `multipart/mixed` wrapping the alternative HTML/plain body.
    #[allow(clippy::type_complexity)]
    pub attachments: Vec<EmailAttachment>,
    /// Extra MIME headers (e.g. `List-Unsubscribe`).
    pub headers: Vec<(String, String)>,
    /// Provider message tags (SES `EmailTags`, or `X-SES-MESSAGE-TAGS` over
    /// SMTP when the brand has a configuration set). Never shown to users.
    pub tags: Vec<(String, String)>,
    /// Which body parts are sent (`html` / `plain` / both).
    pub format: EmailFormat,
    /// Images carried inside the message and shown by the HTML part through
    /// `cid:` URLs: the HTML part becomes `multipart/related` with them.
    pub inline_images: Vec<InlineImage>,
}

/// An image carried inside an email, referenced from the HTML as
/// `cid:<content_id>`.
#[derive(Debug, Clone)]
pub struct InlineImage {
    pub content_id: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// One file attachment for an outbound email.
#[derive(Debug, Clone)]
pub struct EmailAttachment {
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

/// SMTP credentials resolved from a brand row.
#[derive(Debug, Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub use_starttls: bool,
}

impl SmtpConfig {
    /// Build an `SmtpConfig` from an `apps` row, returning `None` when the
    /// brand has no SMTP host configured.
    pub fn from_brand(brand: &apps::Model) -> Option<Self> {
        let host = brand.smtp_host.clone().filter(|s| !s.is_empty())?;
        let port = brand
            .smtp_port
            .clone()
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(587);
        let username = brand.smtp_username.clone().unwrap_or_default();
        let password = brand.smtp_password.clone().unwrap_or_default();
        let ssl = brand.smtp_ssl.clone().unwrap_or_default();
        let use_starttls = matches!(
            ssl.to_ascii_lowercase().as_str(),
            "tls" | "starttls" | "1" | "true"
        ) || port == 587;
        Some(Self {
            host,
            port,
            username,
            password,
            use_starttls,
        })
    }
}

/// Provider abstraction so tests can swap in `StubMailer`.
#[async_trait]
pub trait EmailProvider: Send + Sync {
    async fn send(&self, email: OutboundEmail) -> anyhow::Result<String>;
}

// ── Lettre SMTP impl ────────────────────────────────────────────────────────

pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    /// When set (SMTP through SES), messages carry
    /// `X-SES-CONFIGURATION-SET` and their tags as `X-SES-MESSAGE-TAGS`.
    ses_configuration_set: Option<String>,
}

impl SmtpMailer {
    pub fn new(cfg: &SmtpConfig) -> anyhow::Result<Self> {
        let creds = if cfg.username.is_empty() {
            None
        } else {
            Some(Credentials::new(cfg.username.clone(), cfg.password.clone()))
        };
        let mut builder = if cfg.use_starttls {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&cfg.host)?
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&cfg.host)
        };
        builder = builder.port(cfg.port);
        if let Some(c) = creds {
            builder = builder.credentials(c);
        }
        Ok(Self {
            transport: builder.build(),
            ses_configuration_set: None,
        })
    }

    pub fn with_ses_configuration_set(mut self, name: Option<String>) -> Self {
        self.ses_configuration_set = name.filter(|n| !n.is_empty());
        self
    }
}

/// SES tag names/values allow ASCII letters, digits, `_` and `-` only.
pub fn sanitize_tag(v: &str) -> String {
    let out: String = v
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(256)
        .collect();
    if out.is_empty() { "_".into() } else { out }
}

/// `X-SES-MESSAGE-TAGS` header value: `name=value, name=value`.
pub fn ses_tags_header(tags: &[(String, String)]) -> String {
    tags.iter()
        .map(|(k, v)| format!("{}={}", sanitize_tag(k), sanitize_tag(v)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A fresh `Message-ID` value (without angle brackets) in the sender's domain.
pub fn new_message_id(from_email: &str) -> String {
    let domain = from_email
        .rsplit_once('@')
        .map(|(_, d)| d.trim())
        .filter(|d| {
            !d.is_empty()
                && d.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
        .unwrap_or("mailer.local");
    format!("{}@{}", crate::utils::crypto::random_hex(16), domain)
}

/// A mailbox from a display name and an address. The name is never parsed,
/// so commas, quotes or angle brackets in it are encoded, not interpreted.
pub fn mailbox(name: Option<&str>, address: &str) -> anyhow::Result<Mailbox> {
    let name = name
        .map(|n| n.trim().replace(['\r', '\n'], " "))
        .filter(|n| !n.is_empty());
    Ok(Mailbox::new(name, address.trim().parse()?))
}

/// Build the MIME message with the email's headers plus `extra_headers`.
/// The body follows `email.format`: a single `text/plain` or `text/html`
/// part, or `multipart/alternative` with both; wrapped in `multipart/mixed`
/// when there are attachments.
pub fn build_message(
    email: &OutboundEmail,
    message_id: &str,
    extra_headers: &[(String, String)],
) -> anyhow::Result<Message> {
    use lettre::message::header::{HeaderName, HeaderValue};

    let from = mailbox(Some(&email.from_name), &email.from_email)?;
    let to = mailbox(email.to_name.as_deref(), &email.to_email)?;
    let reply_to: Mailbox = email.reply_to.parse()?;

    enum Body {
        Single(SinglePart),
        Multi(MultiPart),
    }
    // The HTML part, wrapped with its inline images when there are any.
    let html_part = || -> Body {
        let html = SinglePart::html(email.html.clone());
        if email.inline_images.is_empty() {
            return Body::Single(html);
        }
        let mut related = MultiPart::related().singlepart(html);
        for img in &email.inline_images {
            let ct: ContentType = img
                .content_type
                .parse()
                .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
            related = related.singlepart(
                Attachment::new_inline(img.content_id.clone()).body(img.bytes.clone(), ct),
            );
        }
        Body::Multi(related)
    };
    let content = match email.format {
        EmailFormat::Plain => Body::Single(SinglePart::plain(email.plain.clone())),
        EmailFormat::Html => html_part(),
        EmailFormat::Both => {
            let plain = if email.plain.is_empty() {
                strip_html(&email.html)
            } else {
                email.plain.clone()
            };
            let alternative = MultiPart::alternative().singlepart(SinglePart::plain(plain));
            Body::Multi(match html_part() {
                Body::Single(part) => alternative.singlepart(part),
                Body::Multi(part) => alternative.multipart(part),
            })
        }
    };

    let body = if email.attachments.is_empty() {
        content
    } else {
        let mut mixed = match content {
            Body::Single(part) => MultiPart::mixed().singlepart(part),
            Body::Multi(part) => MultiPart::mixed().multipart(part),
        };
        for att in &email.attachments {
            let ct: ContentType = att
                .content_type
                .parse()
                .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
            let part: SinglePart =
                Attachment::new(att.filename.clone()).body(att.bytes.clone(), ct);
            mixed = mixed.singlepart(part);
        }
        Body::Multi(mixed)
    };

    let mut builder = Message::builder()
        .from(from)
        .to(to)
        .reply_to(reply_to)
        .subject(email.subject.clone())
        .message_id(Some(format!("<{message_id}>")));
    for (name, value) in email.headers.iter().chain(extra_headers) {
        // Header injection guard.
        if value.contains(['\r', '\n']) {
            anyhow::bail!("invalid value for header {name}");
        }
        let header = HeaderName::new_from_ascii(name.clone())
            .map_err(|_| anyhow::anyhow!("invalid header name {name}"))?;
        builder = builder.raw_header(HeaderValue::new(header, value.clone()));
    }
    Ok(match body {
        Body::Single(part) => builder.singlepart(part)?,
        Body::Multi(part) => builder.multipart(part)?,
    })
}

#[async_trait]
impl EmailProvider for SmtpMailer {
    async fn send(&self, email: OutboundEmail) -> anyhow::Result<String> {
        let message_id = new_message_id(&email.from_email);
        let mut extra = Vec::new();
        if let Some(cs) = &self.ses_configuration_set {
            extra.push(("X-SES-CONFIGURATION-SET".to_string(), sanitize_tag(cs)));
            if !email.tags.is_empty() {
                extra.push((
                    "X-SES-MESSAGE-TAGS".to_string(),
                    ses_tags_header(&email.tags),
                ));
            }
        }
        let msg = build_message(&email, &message_id, &extra)?;
        self.transport.send(msg).await?;
        Ok(message_id)
    }
}

// ── SES v2 API impl ─────────────────────────────────────────────────────────

/// Sends the raw MIME message through SES v2 `SendEmail`.
pub struct SesApiMailer {
    client: aws_sdk_sesv2::Client,
    configuration_set: Option<String>,
}

impl SesApiMailer {
    pub fn new(client: aws_sdk_sesv2::Client, configuration_set: Option<String>) -> Self {
        Self {
            client,
            configuration_set: configuration_set.filter(|c| !c.is_empty()),
        }
    }
}

#[async_trait]
impl EmailProvider for SesApiMailer {
    async fn send(&self, email: OutboundEmail) -> anyhow::Result<String> {
        use aws_sdk_sesv2::primitives::Blob;
        use aws_sdk_sesv2::types::{EmailContent, MessageTag, RawMessage};

        let msg = build_message(&email, &new_message_id(&email.from_email), &[])?;
        let raw = RawMessage::builder()
            .data(Blob::new(msg.formatted()))
            .build()?;
        let mut req = self
            .client
            .send_email()
            .content(EmailContent::builder().raw(raw).build())
            .set_configuration_set_name(self.configuration_set.clone());
        for (k, v) in &email.tags {
            req = req.email_tags(
                MessageTag::builder()
                    .name(sanitize_tag(k))
                    .value(sanitize_tag(v))
                    .build()?,
            );
        }
        let out = req.send().await.map_err(|e| {
            anyhow::anyhow!(
                "ses send_email failed: {}",
                aws_sdk_sesv2::error::DisplayErrorContext(&e)
            )
        })?;
        out.message_id()
            .map(str::to_string)
            .ok_or_else(|| anyhow::anyhow!("ses send_email returned no MessageId"))
    }
}

/// Crude `<tag>` stripper used as the plain-text fallback when the HTML body
/// has no accompanying plain version.
fn strip_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

// ── Stub provider (logs + returns a fake id) ────────────────────────────────

pub struct StubMailer;

#[async_trait]
impl EmailProvider for StubMailer {
    async fn send(&self, email: OutboundEmail) -> anyhow::Result<String> {
        tracing::info!(
            to = %email.to_email,
            subject = %email.subject,
            "StubMailer: would send email (not actually sent)"
        );
        Ok(format!("stub-{}", crate::utils::crypto::random_hex(16)))
    }
}

// ── Per-brand sender ────────────────────────────────────────────────────────

/// Provider for brands with no usable sending method, set once at startup.
static FALLBACK: OnceLock<Arc<dyn EmailProvider>> = OnceLock::new();

/// Set the provider used when a brand has no usable sending method. The
/// first call wins; until then it is [`StubMailer`].
pub fn set_fallback(mailer: Arc<dyn EmailProvider>) {
    let _ = FALLBACK.set(mailer);
}

/// How a brand's email leaves the system.
pub enum SendRoute {
    /// The SES v2 API, with the brand owner's SES credentials.
    SesApi {
        credentials: SesCredentials,
        configuration_set: Option<String>,
    },
    /// The brand's SMTP server.
    Smtp {
        config: SmtpConfig,
        configuration_set: Option<String>,
    },
    /// No usable sending method: the fallback provider.
    Fallback,
}

/// The route for a brand's email, following `apps.send_method`: the SES API
/// when it is `ses` and the owner has SES credentials, otherwise the brand's
/// SMTP server, otherwise the fallback.
pub async fn send_route<C: ConnectionTrait>(db: &C, brand: Option<&apps::Model>) -> SendRoute {
    let Some(b) = brand else {
        return SendRoute::Fallback;
    };
    if b.send_method == SEND_METHOD_SES {
        match crate::services::ses_events::credentials(db, b.user_id).await {
            Ok(Some(credentials)) => {
                return SendRoute::SesApi {
                    credentials,
                    configuration_set: b.ses_configuration_set.clone(),
                };
            }
            Ok(None) => tracing::warn!(
                brand = b.id,
                "SES API sending without SES credentials; trying SMTP"
            ),
            Err(e) => {
                tracing::warn!(error = %e, brand = b.id, "SES credential lookup failed; trying SMTP")
            }
        }
    }
    match SmtpConfig::from_brand(b) {
        Some(config) => SendRoute::Smtp {
            config,
            configuration_set: b.ses_configuration_set.clone(),
        },
        None => SendRoute::Fallback,
    }
}

/// The provider that sends a brand's email, by [`send_route`]. Every
/// outbound email picks its provider here, so all of them follow the
/// brand's sending method.
pub async fn for_brand<C: ConnectionTrait>(
    db: &C,
    brand: Option<&apps::Model>,
) -> Arc<dyn EmailProvider> {
    match send_route(db, brand).await {
        SendRoute::SesApi {
            credentials,
            configuration_set,
        } => Arc::new(SesApiMailer::new(credentials.sesv2(), configuration_set)),
        SendRoute::Smtp {
            config,
            configuration_set,
        } => match SmtpMailer::new(&config) {
            Ok(m) => Arc::new(m.with_ses_configuration_set(configuration_set)),
            Err(e) => {
                tracing::warn!(error = ?e, brand = brand.map(|b| b.id), "SMTP init failed; using the fallback mailer");
                fallback()
            }
        },
        SendRoute::Fallback => {
            tracing::warn!(
                brand = brand.map(|b| b.id),
                "brand has no usable sending method; using the fallback mailer"
            );
            fallback()
        }
    }
}

fn fallback() -> Arc<dyn EmailProvider> {
    FALLBACK
        .get()
        .cloned()
        .unwrap_or_else(|| Arc::new(StubMailer))
}

/// Send one email through the brand's provider.
pub async fn send_via_brand<C: ConnectionTrait>(
    db: &C,
    brand: &apps::Model,
    email: OutboundEmail,
) -> Result<String, AppError> {
    for_brand(db, Some(brand))
        .await
        .send(email)
        .await
        .map_err(|e| AppError::Internal(format!("send failed: {e}")))
}

// ── Helpers ─────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// Bulk sends carry RFC 8058 one-click unsubscribe headers pointing at
    /// `POST /unsubscribe/:list/:subscriber`, on the brand's custom domain.
    #[test]
    fn list_unsubscribe_headers_are_in_the_mime() {
        use crate::services::personalization::Context;
        use crate::utils::opaque_id::{List, OpaqueId, Subscriber};
        crate::utils::crypto::init_secret("test-secret-key-for-unit-tests-32b");
        let ctx = Context {
            list_id: 12,
            subscriber_id: 345,
            campaign_id: 6,
            app_url: "https://mail.example.com".into(),
            ..Default::default()
        };
        let brand = apps::Model {
            custom_domain_enabled: Some(1),
            custom_domain: Some("news.acme.io".into()),
            ..Default::default()
        };
        let base = crate::services::embed::effective_base_url(&brand, &ctx.app_url);
        let email = OutboundEmail {
            from_name: "Acme".into(),
            from_email: "news@acme.io".into(),
            to_email: "bob@example.com".into(),
            reply_to: "news@acme.io".into(),
            subject: "Hi".into(),
            html: "<p>Hi</p>".into(),
            headers: ctx.list_unsubscribe_headers(&base),
            ..Default::default()
        };
        let raw = String::from_utf8(
            build_message(&email, "<id@example.com>", &[])
                .unwrap()
                .formatted(),
        )
        .unwrap();
        let url = format!(
            "https://news.acme.io/unsubscribe/{}/{}",
            OpaqueId::<List>::new(12),
            OpaqueId::<Subscriber>::new(345)
        );
        assert!(
            raw.contains(&format!("List-Unsubscribe: <{url}>\r\n")),
            "{raw}"
        );
        assert!(
            raw.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n"),
            "{raw}"
        );
        // Without a custom domain: APP_URL.
        let plain =
            crate::services::embed::effective_base_url(&apps::Model::default(), &ctx.app_url);
        assert!(
            ctx.list_unsubscribe_headers(&plain)[0]
                .1
                .starts_with("<https://mail.example.com/unsubscribe/")
        );
    }

    #[test]
    fn display_names_with_specials_are_encoded_not_parsed() {
        for name in [
            "Doe, Jane",
            "\"Quoted\" Name",
            "Acme <Sales>",
            "Ünïcode, Ltd.",
        ] {
            let mb = mailbox(Some(name), "jane@example.com").unwrap();
            assert_eq!(mb.name.as_deref(), Some(name));
            assert_eq!(mb.email.to_string(), "jane@example.com");
        }
        assert_eq!(mailbox(Some("  "), "a@example.com").unwrap().name, None);
        assert_eq!(mailbox(None, " a@example.com ").unwrap().name, None);
        assert!(mailbox(Some("x"), "not an address").is_err());
        let email = OutboundEmail {
            from_name: "Doe, Jane \"JD\"".into(),
            from_email: "jane@example.com".into(),
            to_email: "bob@example.com".into(),
            to_name: Some("Smith, Bob".into()),
            reply_to: "jane@example.com".into(),
            subject: "Hi".into(),
            html: "<p>Hi</p>".into(),
            ..Default::default()
        };
        let raw = String::from_utf8(
            build_message(&email, "<id@example.com>", &[])
                .unwrap()
                .formatted(),
        )
        .unwrap();
        // Names are RFC 2047 encoded words, so their commas and quotes
        // can't split or break the address list.
        use base64::Engine;
        let word = |n: &str| {
            format!(
                "=?utf-8?b?{}?=",
                base64::engine::general_purpose::STANDARD.encode(n)
            )
        };
        assert!(
            raw.contains(&format!(
                "From: {} <jane@example.com>",
                word(&email.from_name)
            )),
            "{raw}"
        );
        assert!(
            raw.contains(&format!("To: {} <bob@example.com>", word("Smith, Bob"))),
            "{raw}"
        );
    }

    fn empty_brand() -> apps::Model {
        apps::Model {
            id: 1,
            ..Default::default()
        }
    }

    #[test]
    fn from_brand_returns_none_without_host() {
        let b = empty_brand();
        assert!(SmtpConfig::from_brand(&b).is_none());
    }

    #[test]
    fn from_brand_returns_none_with_empty_host() {
        let mut b = empty_brand();
        b.smtp_host = Some(String::new());
        assert!(SmtpConfig::from_brand(&b).is_none());
    }

    #[test]
    fn from_brand_defaults_port_to_587_and_starttls() {
        let mut b = empty_brand();
        b.smtp_host = Some("smtp.example.com".into());
        let cfg = SmtpConfig::from_brand(&b).expect("config built");
        assert_eq!(cfg.host, "smtp.example.com");
        assert_eq!(cfg.port, 587);
        assert!(cfg.use_starttls, "port 587 implies starttls by default");
    }

    #[test]
    fn from_brand_explicit_starttls_flag_variants() {
        for v in ["tls", "STARTTLS", "1", "TRUE"] {
            let mut b = empty_brand();
            b.smtp_host = Some("smtp.example.com".into());
            b.smtp_port = Some("2525".into());
            b.smtp_ssl = Some(v.into());
            let cfg = SmtpConfig::from_brand(&b).unwrap();
            assert!(cfg.use_starttls, "value {v} should enable starttls");
        }
    }

    #[test]
    fn from_brand_no_starttls_when_explicit_off() {
        let mut b = empty_brand();
        b.smtp_host = Some("smtp.example.com".into());
        b.smtp_port = Some("465".into());
        b.smtp_ssl = Some("ssl".into());
        let cfg = SmtpConfig::from_brand(&b).unwrap();
        assert_eq!(cfg.port, 465);
        assert!(!cfg.use_starttls, "ssl on 465 should not enable starttls");
    }

    #[test]
    fn from_brand_invalid_port_falls_back_to_587() {
        let mut b = empty_brand();
        b.smtp_host = Some("smtp.example.com".into());
        b.smtp_port = Some("not-a-port".into());
        let cfg = SmtpConfig::from_brand(&b).unwrap();
        assert_eq!(cfg.port, 587);
    }

    #[tokio::test]
    async fn db_send_route_follows_the_sending_method() {
        use crate::database::entities::login;
        use sea_orm::{ActiveModelTrait, Set};
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let tag = crate::utils::crypto::random_hex(4);
        let owner = |keys: bool| login::ActiveModel {
            username: Set(Some(format!("route-{keys}-{tag}@example.com"))),
            s3_key: Set(keys.then(|| "AKIDEXAMPLE".into())),
            s3_secret: Set(keys.then(|| "secret".into())),
            ses_endpoint: Set(keys.then(|| "email.eu-west-1.amazonaws.com".into())),
            ..Default::default()
        };
        let with_keys = owner(true).insert(&db).await.unwrap();
        let without_keys = owner(false).insert(&db).await.unwrap();
        let brand = |owner: i32, method: &str, smtp: bool| apps::ActiveModel {
            user_id: Set(Some(owner)),
            app_name: Set(Some(format!("route-{tag}"))),
            send_method: Set(method.into()),
            smtp_host: Set(smtp.then(|| "smtp.example.com".into())),
            ses_configuration_set: Set(Some("events".into())),
            ..Default::default()
        };

        let ses = brand(with_keys.id, SEND_METHOD_SES, false)
            .insert(&db)
            .await
            .unwrap();
        assert!(matches!(
            send_route(&db, Some(&ses)).await,
            SendRoute::SesApi { configuration_set: Some(ref c), .. } if c == "events"
        ));

        let smtp = brand(with_keys.id, SEND_METHOD_SMTP, true)
            .insert(&db)
            .await
            .unwrap();
        assert!(matches!(
            send_route(&db, Some(&smtp)).await,
            SendRoute::Smtp { configuration_set: Some(ref c), .. } if c == "events"
        ));

        let ses_without_keys = brand(without_keys.id, SEND_METHOD_SES, true)
            .insert(&db)
            .await
            .unwrap();
        assert!(matches!(
            send_route(&db, Some(&ses_without_keys)).await,
            SendRoute::Smtp { .. }
        ));

        let nothing = brand(without_keys.id, SEND_METHOD_SES, false)
            .insert(&db)
            .await
            .unwrap();
        assert!(matches!(
            send_route(&db, Some(&nothing)).await,
            SendRoute::Fallback
        ));
        assert!(matches!(send_route(&db, None).await, SendRoute::Fallback));
    }

    fn sample() -> OutboundEmail {
        OutboundEmail {
            from_name: "Acme".into(),
            from_email: "news@acme.example".into(),
            to_email: "reader@example.com".into(),
            to_name: Some("Reader".into()),
            reply_to: "reply@acme.example".into(),
            subject: "Hello".into(),
            html: "<p>Hi</p>".into(),
            plain: "Hi".into(),
            attachments: vec![EmailAttachment {
                filename: "report.pdf".into(),
                content_type: "application/pdf".into(),
                bytes: b"%PDF-1.4".to_vec(),
            }],
            headers: vec![
                (
                    "List-Unsubscribe".into(),
                    "<https://m.example/unsubscribe/a/b>".into(),
                ),
                (
                    "List-Unsubscribe-Post".into(),
                    "List-Unsubscribe=One-Click".into(),
                ),
            ],
            tags: vec![
                ("campaign".into(), "42".into()),
                ("subscriber".into(), "7".into()),
            ],
            format: EmailFormat::Both,
            inline_images: Vec::new(),
        }
    }

    fn raw_with(format: EmailFormat, attachments: bool) -> String {
        let mut email = sample();
        email.format = format;
        if !attachments {
            email.attachments.clear();
        }
        let msg = build_message(&email, "abc@acme.example", &[]).unwrap();
        String::from_utf8(msg.formatted()).unwrap()
    }

    #[test]
    fn mime_shape_follows_format() {
        for attachments in [false, true] {
            let plain = raw_with(EmailFormat::Plain, attachments);
            assert!(plain.contains("text/plain"));
            assert!(!plain.contains("text/html"));
            assert!(!plain.contains("multipart/alternative"));

            let html = raw_with(EmailFormat::Html, attachments);
            assert!(html.contains("text/html"));
            assert!(!html.contains("text/plain"));
            assert!(!html.contains("multipart/alternative"));

            let both = raw_with(EmailFormat::Both, attachments);
            assert!(both.contains("multipart/alternative"));
            assert!(both.contains("text/plain") && both.contains("text/html"));

            for raw in [&plain, &html, &both] {
                assert_eq!(raw.contains("multipart/mixed"), attachments);
                assert!(raw.contains("List-Unsubscribe: <https://m.example/unsubscribe/a/b>"));
            }
        }
    }

    #[test]
    fn inline_images_wrap_the_html_part_in_multipart_related() {
        for format in [EmailFormat::Html, EmailFormat::Both] {
            for attachments in [false, true] {
                let mut email = sample();
                email.format = format;
                if !attachments {
                    email.attachments.clear();
                }
                email.html = r#"<img src="cid:banner-1@mailer">"#.into();
                email.inline_images = vec![InlineImage {
                    content_id: "banner-1@mailer".into(),
                    content_type: "image/jpeg".into(),
                    bytes: vec![0xFF, 0xD8, 0xFF, 0xE0],
                }];
                let raw =
                    String::from_utf8(build_message(&email, "id@x", &[]).unwrap().formatted())
                        .unwrap();
                assert!(raw.contains("multipart/related"), "{format:?}");
                assert!(raw.contains("Content-ID: <banner-1@mailer>"));
                assert!(raw.contains("Content-Disposition: inline"));
                assert!(raw.contains("image/jpeg"));
                assert_eq!(
                    raw.contains("multipart/alternative"),
                    format == EmailFormat::Both
                );
                assert_eq!(raw.contains("multipart/mixed"), attachments);
            }
        }
        // A plain-only email has no HTML to show the image in.
        let mut plain = sample();
        plain.format = EmailFormat::Plain;
        plain.inline_images = vec![InlineImage {
            content_id: "x@mailer".into(),
            content_type: "image/png".into(),
            bytes: vec![1],
        }];
        let raw =
            String::from_utf8(build_message(&plain, "id@x", &[]).unwrap().formatted()).unwrap();
        assert!(!raw.contains("multipart/related"));
        // Without inline images nothing changes.
        assert!(!raw_with(EmailFormat::Both, true).contains("multipart/related"));
    }

    #[test]
    fn mime_carries_headers_attachments_and_message_id() {
        let msg = build_message(&sample(), "abc@acme.example", &[]).unwrap();
        let raw = String::from_utf8(msg.formatted()).unwrap();
        assert!(raw.contains("List-Unsubscribe: <https://m.example/unsubscribe/a/b>"));
        assert!(raw.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click"));
        assert!(raw.contains("Message-ID: <abc@acme.example>"));
        assert!(raw.contains("multipart/mixed"));
        assert!(raw.contains("report.pdf"));
        let mut bad = sample();
        bad.headers = vec![("X-Evil".into(), "a\r\nBcc: x@y.z".into())];
        assert!(build_message(&bad, "id@x", &[]).is_err());
    }

    #[test]
    fn tag_helpers() {
        assert_eq!(sanitize_tag("a b/c"), "a_b_c");
        assert_eq!(sanitize_tag(""), "_");
        assert_eq!(ses_tags_header(&sample().tags), "campaign=42, subscriber=7");
        let id = new_message_id("x@acme.example");
        assert!(id.ends_with("@acme.example"));
        assert!(new_message_id("bad").ends_with("@mailer.local"));
    }

    /// Minimal HTTP server standing in for the SES v2 API: records the
    /// request body and answers `SendEmail` with a MessageId.
    async fn mock_ses() -> (String, tokio::sync::oneshot::Receiver<(String, String)>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let (head, body_start, len) = loop {
                let n = sock.read(&mut chunk).await.unwrap();
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                    let len = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    break (head, pos + 4, len);
                }
            };
            while buf.len() < body_start + len {
                let n = sock.read(&mut chunk).await.unwrap();
                buf.extend_from_slice(&chunk[..n]);
            }
            let body = String::from_utf8_lossy(&buf[body_start..body_start + len]).to_string();
            let resp = "{\"MessageId\":\"0100-ses-mock-id\"}";
            let out = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{resp}",
                resp.len()
            );
            sock.write_all(out.as_bytes()).await.unwrap();
            let _ = tx.send((head, body));
        });
        (format!("http://{addr}"), rx)
    }

    #[tokio::test]
    async fn ses_api_sends_raw_mime_with_tags_and_configuration_set() {
        use base64::Engine;
        let (url, rx) = mock_ses().await;
        let client =
            crate::services::ses::client_with_endpoint("AKID", "SECRET", "us-east-1", Some(&url));
        let mailer = SesApiMailer::new(client, Some("mailer-abc".into()));
        let id = mailer.send(sample()).await.unwrap();
        assert_eq!(id, "0100-ses-mock-id");
        let (head, body) = rx.await.unwrap();
        assert!(head.starts_with("POST /v2/email/outbound-emails"), "{head}");
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["ConfigurationSetName"], "mailer-abc");
        assert_eq!(v["EmailTags"][0]["Name"], "campaign");
        assert_eq!(v["EmailTags"][0]["Value"], "42");
        let raw = base64::engine::general_purpose::STANDARD
            .decode(v["Content"]["Raw"]["Data"].as_str().unwrap())
            .unwrap();
        let raw = String::from_utf8(raw).unwrap();
        assert!(raw.contains("List-Unsubscribe: <https://m.example/unsubscribe/a/b>"));
        assert!(raw.contains("report.pdf"));
        assert!(raw.contains("To: Reader <reader@example.com>"));
    }
}
