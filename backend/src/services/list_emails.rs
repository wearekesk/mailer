//! List-event emails — confirmation (double opt-in), thank-you (after
//! confirm or single-opt-in), and goodbye (after unsubscribe).
//!
//! Renders personalized tags (`[Name]`, `[Email]`, `[unsubscribe]`,
//! `[confirmation_link]`) and sends through the brand's sending method.

use sea_orm::{DatabaseConnection, EntityTrait};

use crate::database::entities::{apps, lists, subscribers};
use crate::services::mailer::{self, OutboundEmail};
use crate::services::personalization::{Context, render};
use crate::utils::errors::AppResult;
use crate::utils::opaque_id::{List, OpaqueId, Subscriber};

/// Build the canonical `/confirm?e=…&l=…` URL for a subscriber + list.
pub fn confirmation_link(app_url: &str, subscriber_id: i32, list_id: i32) -> String {
    format!(
        "{}/confirm?e={}&l={}",
        app_url.trim_end_matches('/'),
        OpaqueId::<Subscriber>::new(subscriber_id),
        OpaqueId::<List>::new(list_id),
    )
}

/// Default body when `lists.confirmation_email` is empty.
fn default_confirmation_body(confirm_url: &str) -> String {
    format!(
        "<p>Please confirm your subscription by clicking the link below.</p>\
         <p><a href=\"{u}\">{u}</a></p>",
        u = confirm_url
    )
}

fn default_thankyou_body() -> &'static str {
    "<p>Thank you for subscribing — we're glad to have you.</p>"
}

fn default_goodbye_body() -> &'static str {
    "<p>You've been unsubscribed. Sorry to see you go.</p>"
}

async fn dispatch(
    db: &DatabaseConnection,
    brand: Option<&apps::Model>,
    subscriber: &subscribers::Model,
    subject: String,
    html: String,
    inline_images: Vec<crate::services::mailer::InlineImage>,
) -> AppResult<()> {
    let to_email = match subscriber.email.clone() {
        Some(e) if !e.is_empty() => e,
        _ => return Ok(()),
    };

    let from_name = brand
        .and_then(|b| b.from_name.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Mailer".to_string());
    let from_email = brand
        .and_then(|b| b.from_email.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "no-reply@mailer.local".to_string());
    let reply_to = brand
        .and_then(|b| b.reply_to.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| from_email.clone());

    let outbound = OutboundEmail {
        from_name,
        from_email,
        to_email,
        to_name: subscriber.name.clone(),
        reply_to,
        subject,
        html,
        plain: String::new(),
        attachments: Vec::new(),
        inline_images,
        ..Default::default()
    };

    let mailer = mailer::for_brand(db, brand).await;
    if let Err(e) = mailer.send(outbound).await {
        tracing::warn!(error = ?e, subscriber = subscriber.id, "list-email send failed");
    }
    Ok(())
}

/// Origin of the links in a list email: the brand's custom domain when it
/// has one enabled, like campaigns and autoresponders, else `app_url`.
fn link_base(brand: Option<&apps::Model>, app_url: &str) -> String {
    brand.map_or_else(
        || app_url.to_string(),
        |b| crate::services::embed::effective_base_url(b, app_url),
    )
}

/// Personalization context of a list email.
fn context(
    subscriber: &subscribers::Model,
    list: &lists::Model,
    brand: Option<&apps::Model>,
    app_url: &str,
) -> Context {
    Context::build(
        subscriber,
        list.id,
        0,
        list.custom_fields.as_deref().unwrap_or(""),
        app_url,
    )
    .with_brand(brand.and_then(|b| b.app_name.clone()).unwrap_or_default())
    .with_list(list.name.clone().unwrap_or_default())
}

/// Whether a confirmation body carries the confirmation link (`None` or
/// empty means the default body, which does).
pub fn has_confirmation_link(body: Option<&str>) -> bool {
    match body.map(str::trim).filter(|b| !b.is_empty()) {
        None => true,
        Some(b) => {
            b.contains("[confirmation_link]")
                || crate::services::liquid::normalize(b).contains("links.confirm")
        }
    }
}

/// Send the double-opt-in confirmation email.
pub async fn send_confirmation(
    db: &DatabaseConnection,
    subscriber: &subscribers::Model,
    list: &lists::Model,
    app_url: &str,
) -> AppResult<()> {
    let brand_id = list.app.unwrap_or_default();
    let brand = apps::Entity::find_by_id(brand_id).one(db).await?;

    let app_url = &link_base(brand.as_ref(), app_url);
    let confirm_url = confirmation_link(app_url, subscriber.id, list.id);
    let subject_template = list
        .confirmation_subject
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Confirm your subscription".to_string());
    let body_template = list
        .confirmation_email
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_confirmation_body(&confirm_url));

    // Resolve [confirmation_link] before generic personalization.
    let body_with_link = body_template.replace("[confirmation_link]", &confirm_url);

    let ctx = context(subscriber, list, brand.as_ref(), app_url).with_confirm_url(confirm_url);
    let subject = render(&subject_template, &ctx);
    let html = render(&body_with_link, &ctx);

    let (html, inline_images) = crate::services::media::embed_images(
        db,
        brand_id,
        &crate::utils::config::uploads_dir_from_env(),
        &html,
    )
    .await;
    dispatch(db, brand.as_ref(), subscriber, subject, html, inline_images).await
}

/// Send the thank-you / welcome email (only if the list has it enabled).
pub async fn send_thank_you(
    db: &DatabaseConnection,
    subscriber: &subscribers::Model,
    list: &lists::Model,
    app_url: &str,
) -> AppResult<()> {
    if list.thankyou.unwrap_or(0) != 1 {
        return Ok(());
    }
    let brand_id = list.app.unwrap_or_default();
    let brand = apps::Entity::find_by_id(brand_id).one(db).await?;

    let subject_template = list
        .thankyou_subject
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Thanks for subscribing".to_string());
    let body_template = list
        .thankyou_message
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_thankyou_body().to_string());

    let app_url = &link_base(brand.as_ref(), app_url);
    let ctx = context(subscriber, list, brand.as_ref(), app_url);
    let subject = render(&subject_template, &ctx);
    let html = render(&body_template, &ctx);

    let (html, inline_images) = crate::services::media::embed_images(
        db,
        brand_id,
        &crate::utils::config::uploads_dir_from_env(),
        &html,
    )
    .await;
    dispatch(db, brand.as_ref(), subscriber, subject, html, inline_images).await
}

/// Send the goodbye email (only if the list has it enabled).
pub async fn send_goodbye(
    db: &DatabaseConnection,
    subscriber: &subscribers::Model,
    list: &lists::Model,
    app_url: &str,
) -> AppResult<()> {
    if list.goodbye.unwrap_or(0) != 1 {
        return Ok(());
    }
    let brand_id = list.app.unwrap_or_default();
    let brand = apps::Entity::find_by_id(brand_id).one(db).await?;

    let subject_template = list
        .goodbye_subject
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "You've been unsubscribed".to_string());
    let body_template = list
        .goodbye_message
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_goodbye_body().to_string());

    let app_url = &link_base(brand.as_ref(), app_url);
    let ctx = context(subscriber, list, brand.as_ref(), app_url);
    let subject = render(&subject_template, &ctx);
    let html = render(&body_template, &ctx);

    let (html, inline_images) = crate::services::media::embed_images(
        db,
        brand_id,
        &crate::utils::config::uploads_dir_from_env(),
        &html,
    )
    .await;
    dispatch(db, brand.as_ref(), subscriber, subject, html, inline_images).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_link_detection() {
        assert!(has_confirmation_link(None));
        assert!(has_confirmation_link(Some("  ")));
        assert!(has_confirmation_link(Some(
            "<a href=\"[confirmation_link]\">Yes</a>"
        )));
        assert!(has_confirmation_link(Some(
            "<a href=\"{{ links.confirm }}\">Yes</a>"
        )));
        assert!(has_confirmation_link(Some(
            "<span data-merge-tag=\"{{links.confirm}}\">Confirmation link</span>"
        )));
        assert!(!has_confirmation_link(Some(
            "<p>Hi {{ subscriber.name }}</p>"
        )));
    }

    #[test]
    fn confirm_link_renders_with_legacy_and_liquid() {
        crate::utils::crypto::init_secret("test");
        let sub = crate::services::preview::dummy_subscriber("a@b.com", "Ada");
        let url = confirmation_link("http://app.test", sub.id, 3);
        let ctx = Context::build(&sub, 3, 0, "", "http://app.test")
            .with_list("News")
            .with_confirm_url(url.clone());
        let body = "[confirmation_link]|{{ links.confirm }}|{{ list.name }}"
            .replace("[confirmation_link]", &url);
        assert_eq!(render(&body, &ctx), format!("{url}|{url}|News"));
        // Outside the confirmation email the variable is empty.
        let other = Context::build(&sub, 3, 0, "", "http://app.test");
        assert_eq!(render("[{{ links.confirm }}]", &other), "[]");
    }

    #[test]
    fn confirmation_link_contains_opaque_tokens() {
        crate::utils::crypto::init_secret("test-secret");
        let url = confirmation_link("http://app.test/", 42, 7);
        assert!(url.starts_with("http://app.test/confirm?e="));
        assert!(url.contains("&l="));
        // tokens should not be plain integers
        assert!(!url.contains("?e=42"));
        assert!(!url.contains("&l=7"));
    }

    #[test]
    fn confirmation_link_strips_trailing_slash() {
        crate::utils::crypto::init_secret("test-secret");
        let with = confirmation_link("http://app.test/", 1, 1);
        let without = confirmation_link("http://app.test", 1, 1);
        assert_eq!(with, without);
    }

    #[test]
    fn links_use_the_brand_custom_domain() {
        crate::utils::crypto::init_secret("test-secret");
        let app_url = "https://mail.example.com";
        let brand = apps::Model {
            custom_domain: Some("news.acme.io".into()),
            custom_domain_enabled: Some(1),
            ..Default::default()
        };
        let base = link_base(Some(&brand), app_url);
        assert_eq!(base, "https://news.acme.io");
        let sub = crate::services::preview::dummy_subscriber("a@b.com", "Ada");
        let ctx = Context::build(&sub, 3, 0, "", &base);
        assert!(
            ctx.unsubscribe_url()
                .starts_with("https://news.acme.io/unsubscribe/")
        );
        assert!(confirmation_link(&base, sub.id, 3).starts_with("https://news.acme.io/confirm?"));

        let disabled = apps::Model {
            custom_domain_enabled: Some(0),
            ..brand.clone()
        };
        assert_eq!(link_base(Some(&disabled), app_url), app_url);
        assert_eq!(link_base(Some(&apps::Model::default()), app_url), app_url);
        assert_eq!(link_base(None, app_url), app_url);
    }

    #[test]
    fn default_bodies_contain_expected_phrases() {
        let url = "http://app.test/confirm?e=abc&l=def";
        let conf = default_confirmation_body(url);
        assert!(conf.contains("confirm your subscription"));
        assert!(conf.contains(url));

        assert!(default_thankyou_body().contains("Thank you"));
        assert!(default_goodbye_body().contains("unsubscribed"));
    }
}
