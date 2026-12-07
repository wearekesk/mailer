//! Per-format rules for email bodies, shared by templates, campaigns and
//! autoresponder emails.
//!
//! - `both`: HTML plus a text part (generated from the HTML unless written).
//! - `html`: HTML only; a written text part is kept but never sent.
//! - `plain`: text only; a stored HTML design is kept (switching back loses
//!   nothing) but ignored for sending, previews, web version and checks.

use crate::database::entities::email_format::EmailFormat;
use crate::services::{personalization, plain_text, remote_fetch};
use crate::utils::errors::{AppError, AppResult};

/// Content values to store. `None` leaves the stored column unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub html: Option<String>,
    pub plain: Option<String>,
    /// Write the incoming design JSON (false: keep the stored one).
    pub replace_design: bool,
}

fn too_large(field: &str, s: &str) -> AppResult<()> {
    if s.len() > remote_fetch::MAX_BODY_BYTES {
        return Err(AppError::validation(field, "Content is too large"));
    }
    Ok(())
}

fn non_empty(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.trim().is_empty())
}

/// Validate incoming content for `format` and decide what to store.
pub fn prepare(
    format: EmailFormat,
    html: Option<String>,
    plain: Option<String>,
) -> AppResult<Prepared> {
    let html = non_empty(html);
    let plain = non_empty(plain);
    if let Some(h) = &html {
        too_large("html", h)?;
    }
    if let Some(p) = &plain {
        too_large("plainText", p)?;
    }
    Ok(match format {
        EmailFormat::Both => {
            let html = html.unwrap_or_default();
            personalization::validate_email(Some(&html), plain.as_deref(), None)?;
            Prepared {
                plain: Some(plain_text::or_generate(plain, &html)),
                html: Some(html),
                replace_design: true,
            }
        }
        EmailFormat::Html => {
            // The text part isn't sent: a stale one mustn't block saves.
            let html = html.unwrap_or_default();
            personalization::validate_email(Some(&html), None, None)?;
            Prepared {
                plain,
                html: Some(html),
                replace_design: true,
            }
        }
        EmailFormat::Plain => {
            personalization::validate_email(None, plain.as_deref(), None)?;
            let replace_design = html.is_some();
            Prepared {
                html,
                plain: Some(plain.unwrap_or_default()),
                replace_design,
            }
        }
    })
}

/// [`prepare`] for a partial update: a missing HTML body falls back to the
/// stored one. A missing text body falls back to the stored one too, except
/// for `both` when new HTML arrives (the text is regenerated from it, as
/// before formats existed). An explicitly empty text means "generate".
pub fn merge(
    format: EmailFormat,
    html: Option<String>,
    plain: Option<String>,
    stored_html: Option<&str>,
    stored_plain: Option<&str>,
) -> AppResult<Prepared> {
    let html_given = html.is_some();
    let html = html.or_else(|| stored_html.map(str::to_string));
    let plain = match plain {
        Some(p) => Some(p),
        None if html_given && format == EmailFormat::Both => None,
        None => stored_plain.map(str::to_string),
    };
    prepare(format, html, plain)
}

/// The bodies that are actually sent: `(html, text)`, empty when the format
/// leaves that part out. `both` generates text missing from older rows.
pub fn sendable(format: EmailFormat, html: Option<&str>, plain: Option<&str>) -> (String, String) {
    let html = html.unwrap_or_default();
    match format {
        EmailFormat::Both => (
            html.to_string(),
            plain_text::or_generate(plain.map(str::to_string), html),
        ),
        EmailFormat::Html => (html.to_string(), String::new()),
        EmailFormat::Plain => (String::new(), plain.unwrap_or_default().to_string()),
    }
}

/// Whether the body the format sends is present.
pub fn has_body(format: EmailFormat, html: Option<&str>, plain: Option<&str>) -> bool {
    let filled = |s: Option<&str>| s.is_some_and(|s| !s.trim().is_empty());
    match format {
        EmailFormat::Plain => filled(plain),
        EmailFormat::Html | EmailFormat::Both => filled(html),
    }
}

/// Error for a missing body (`field` names the input to fix).
pub fn missing_body(format: EmailFormat, what: &str) -> AppError {
    match format {
        EmailFormat::Plain => AppError::validation("plainText", format!("{what} has no text yet")),
        _ => AppError::validation("html", format!("{what} has no content yet")),
    }
}

/// Text plus HTML for checks that read every sent body (links, tags).
pub fn sent_bodies<'a>(
    format: EmailFormat,
    html: Option<&'a str>,
    plain: Option<&'a str>,
) -> Vec<&'a str> {
    let mut out = Vec::new();
    if format.has_html() {
        out.extend(html);
    }
    if format.has_text() {
        out.extend(plain);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_generates_text() {
        let p = prepare(EmailFormat::Both, Some("<p>Hi there</p>".into()), None).unwrap();
        assert_eq!(p.html.as_deref(), Some("<p>Hi there</p>"));
        assert_eq!(p.plain.as_deref(), Some("Hi there"));
        assert!(p.replace_design);
    }

    #[test]
    fn html_never_generates_text() {
        let p = prepare(EmailFormat::Html, Some("<p>Hi</p>".into()), None).unwrap();
        assert_eq!(p.plain, None);
        let p = prepare(
            EmailFormat::Html,
            Some("<p>Hi</p>".into()),
            Some("Own".into()),
        )
        .unwrap();
        assert_eq!(p.plain.as_deref(), Some("Own"));
    }

    #[test]
    fn html_ignores_broken_unsent_text() {
        let p = prepare(
            EmailFormat::Html,
            Some("<p>Hi</p>".into()),
            Some("{% if x %} unclosed".into()),
        )
        .unwrap();
        assert_eq!(p.html.as_deref(), Some("<p>Hi</p>"));
        assert!(
            prepare(
                EmailFormat::Both,
                Some("<p>Hi</p>".into()),
                Some("{% if x %} unclosed".into())
            )
            .is_err()
        );
    }

    #[test]
    fn plain_keeps_stored_design() {
        let p = prepare(EmailFormat::Plain, Some("  ".into()), Some("Hello".into())).unwrap();
        assert_eq!(p.html, None);
        assert!(!p.replace_design);
        assert_eq!(p.plain.as_deref(), Some("Hello"));
    }

    #[test]
    fn merge_falls_back_to_stored() {
        // New HTML under `both` regenerates the text.
        let p = merge(
            EmailFormat::Both,
            Some("<p>New</p>".into()),
            None,
            Some("<p>Old</p>"),
            Some("Old"),
        )
        .unwrap();
        assert_eq!(p.plain.as_deref(), Some("New"));
        // Format switch only: both bodies are kept.
        let p = merge(
            EmailFormat::Plain,
            None,
            None,
            Some("<p>Old</p>"),
            Some("Old text"),
        )
        .unwrap();
        assert_eq!(p.plain.as_deref(), Some("Old text"));
        assert_eq!(p.html.as_deref(), Some("<p>Old</p>"));
    }

    #[test]
    fn sendable_per_format() {
        let (h, t) = sendable(EmailFormat::Plain, Some("<p>x</p>"), Some("text"));
        assert_eq!((h.as_str(), t.as_str()), ("", "text"));
        let (h, t) = sendable(EmailFormat::Html, Some("<p>x</p>"), Some("text"));
        assert_eq!((h.as_str(), t.as_str()), ("<p>x</p>", ""));
        let (_, t) = sendable(EmailFormat::Both, Some("<p>x</p>"), None);
        assert_eq!(t, "x");
    }

    #[test]
    fn body_presence_follows_format() {
        assert!(!has_body(EmailFormat::Plain, Some("<p>x</p>"), Some(" ")));
        assert!(has_body(EmailFormat::Plain, None, Some("x")));
        assert!(!has_body(EmailFormat::Both, None, Some("x")));
    }
}
