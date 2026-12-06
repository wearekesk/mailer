//! Subscribe-form embed snippets for a list.
//!
//! - **Hosted page**: the Next.js page `/subscribe/<listToken>`.
//! - **HTML form**: a copy-paste `<form>` posting `application/x-www-form-
//!   urlencoded` data to the backend's `POST /forms/subscribe/<listToken>`
//!   (see `routes::public`), which redirects back to the hosted page or the
//!   list's configured redirect URL.
//! - **iframe**: the hosted page in an iframe.
//!
//! If the brand has a custom domain enabled, URLs use it instead of the
//! install's public URL.

use crate::database::entities::{apps, lists};
use crate::services::lists::{CustomField, CustomFieldType, custom_fields_of};
use crate::utils::opaque_id::{List, OpaqueId};

/// Name of the hidden honeypot input; must stay empty.
pub const HONEYPOT_FIELD: &str = "website";

#[derive(Debug, Clone)]
pub struct EmbedSettings {
    pub list_token: String,
    /// Where the HTML form posts.
    pub form_action: String,
    /// Hosted subscribe page.
    pub hosted_url: String,
    pub custom_fields: Vec<CustomField>,
    pub gdpr_enabled: bool,
    pub marketing_permission: String,
    pub what_to_expect: String,
    /// Active captcha provider and its public site key.
    pub captcha: Option<(crate::services::captcha::Provider, String)>,
    pub from_email: String,
    pub app_name: String,
}

impl EmbedSettings {
    pub fn from_models(app: &apps::Model, list: &lists::Model, public_url: &str) -> Self {
        let token = OpaqueId::<List>::new(list.id).to_string();
        let base = effective_base_url(app, public_url);
        let base = base.trim_end_matches('/');
        EmbedSettings {
            form_action: format!("{base}/forms/subscribe/{token}"),
            hosted_url: format!("{base}/subscribe/{token}"),
            list_token: token,
            custom_fields: custom_fields_of(list),
            gdpr_enabled: list.gdpr_enabled.unwrap_or(0) == 1,
            marketing_permission: list.marketing_permission.clone().unwrap_or_default(),
            what_to_expect: list.what_to_expect.clone().unwrap_or_default(),
            captcha: crate::services::captcha::site_key(app)
                .map(|k| (crate::services::captcha::provider(app), k)),
            from_email: app.from_email.clone().unwrap_or_default(),
            app_name: app.app_name.clone().unwrap_or_default(),
        }
    }

    /// The copy-paste `<form>` snippet.
    pub fn html_form_code(&self) -> String {
        let mut out = String::new();
        if let Some(src) = self.captcha.as_ref().and_then(|(p, _)| p.script_url()) {
            out.push_str(&format!("<script src=\"{src}\" async defer></script>\n"));
        }
        out.push_str(&format!(
            "<form action=\"{}\" method=\"POST\" accept-charset=\"utf-8\">\n",
            html_escape(&self.form_action),
        ));
        out.push_str("  <label for=\"name\">Name</label><br/>\n");
        out.push_str("  <input type=\"text\" name=\"name\" id=\"name\"/><br/>\n");
        out.push_str("  <label for=\"email\">Email</label><br/>\n");
        out.push_str("  <input type=\"email\" name=\"email\" id=\"email\" required/><br/>\n");
        for cf in &self.custom_fields {
            let id: String = cf
                .name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            let ty = match cf.kind {
                CustomFieldType::Date => "date",
                CustomFieldType::Text => "text",
            };
            out.push_str(&format!(
                "  <label for=\"cf-{id}\">{label}</label><br/>\n  <input type=\"{ty}\" name=\"{name}\" id=\"cf-{id}\"/><br/>\n",
                id = html_escape(&id),
                label = html_escape(&cf.name),
                name = html_escape(&cf.name),
            ));
        }
        if self.gdpr_enabled {
            let perm = if self.marketing_permission.trim().is_empty() {
                format!(
                    "I give my consent to {} to be in touch with me via email using the information I have provided in this form for the purpose of news, updates and marketing.",
                    html_escape(&self.app_name),
                )
            } else {
                html_escape(&self.marketing_permission)
            };
            let what = if self.what_to_expect.trim().is_empty() {
                format!(
                    "If you wish to withdraw your consent and stop hearing from us, simply click the unsubscribe link at the bottom of every email we send or contact us at {}. We value and respect your personal data and privacy.",
                    html_escape(&self.from_email),
                )
            } else {
                html_escape(&self.what_to_expect)
            };
            out.push_str("  <input type=\"checkbox\" name=\"gdpr\" id=\"gdpr\" value=\"true\"/>\n");
            out.push_str(&format!(
                "  <label for=\"gdpr\"><strong>Marketing permission</strong>: {perm}</label><br/>\n"
            ));
            out.push_str(&format!(
                "  <p><strong>What to expect</strong>: {what}</p>\n"
            ));
        }
        if let Some((class, key)) = self
            .captcha
            .as_ref()
            .and_then(|(p, k)| p.widget().map(|(class, _)| (class, k)))
        {
            out.push_str(&format!(
                "  <div class=\"{class}\" data-sitekey=\"{}\"></div>\n",
                html_escape(key),
            ));
        }
        out.push_str(&format!(
            "  <div style=\"position:absolute;left:-5000px\" aria-hidden=\"true\"><input type=\"text\" name=\"{HONEYPOT_FIELD}\" tabindex=\"-1\" autocomplete=\"off\"/></div>\n"
        ));
        out.push_str("  <input type=\"submit\" value=\"Subscribe\"/>\n");
        out.push_str("</form>\n");
        out
    }

    /// Iframe snippet for the hosted page.
    pub fn iframe_code(&self) -> String {
        format!(
            "<iframe src=\"{}\" width=\"100%\" height=\"480\" frameborder=\"0\" style=\"border:0;\" loading=\"lazy\"></iframe>\n",
            html_escape(&self.hosted_url),
        )
    }
}

/// The brand's public base URL: its custom domain when enabled, else
/// `default_url`.
pub fn effective_base_url(app: &apps::Model, default_url: &str) -> String {
    if app.custom_domain_enabled.unwrap_or(0) == 1 {
        let host = app.custom_domain.clone().unwrap_or_default();
        let host = host.trim().trim_matches('/');
        if !host.is_empty() {
            let proto = app
                .custom_domain_protocol
                .clone()
                .filter(|p| !p.trim().is_empty())
                .unwrap_or_else(|| "https".into());
            return format!("{}://{}", proto.trim_end_matches("://"), host);
        }
    }
    default_url.to_string()
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models() -> (apps::Model, lists::Model) {
        let app = apps::Model {
            id: 1,
            app_name: Some("Acme <Co>".into()),
            ..Default::default()
        };
        let list = lists::Model {
            id: 3,
            app: Some(1),
            user_id: Some(1),
            name: Some("News".into()),
            opt_in: None,
            confirm_url: None,
            subscribed_url: None,
            unsubscribed_url: None,
            no_consent_url: None,
            already_subscribed_url: None,
            reconsent_success_url: None,
            thankyou: None,
            thankyou_subject: None,
            thankyou_message: None,
            goodbye: None,
            goodbye_subject: None,
            goodbye_message: None,
            unsubscribe_all_list: None,
            unsubscribe_confirm: None,
            confirmation_subject: None,
            confirmation_email: None,
            custom_fields: Some("Home town:Text%s%Birthday:Date".into()),
            prev_count: None,
            currently_processing: None,
            total_records: None,
            gdpr_enabled: Some(1),
            marketing_permission: None,
            what_to_expect: None,
            gdpr: None,
            hide: None,
        };
        (app, list)
    }

    #[test]
    fn form_snippet_contents() {
        crate::utils::crypto::init_secret("test-secret");
        let (app, list) = models();
        let e = EmbedSettings::from_models(&app, &list, "https://mail.example.com/");
        assert!(
            e.form_action
                .starts_with("https://mail.example.com/forms/subscribe/")
        );
        assert!(
            e.hosted_url
                .starts_with("https://mail.example.com/subscribe/")
        );
        let html = e.html_form_code();
        assert!(html.contains("name=\"Home town\""));
        assert!(html.contains("type=\"date\" name=\"Birthday\""));
        assert!(html.contains("name=\"website\""));
        assert!(html.contains("Acme &lt;Co&gt;"));
        assert!(e.iframe_code().contains(&e.hosted_url));
    }

    #[test]
    fn custom_domain_rewrites_base() {
        crate::utils::crypto::init_secret("test-secret");
        let (mut app, list) = models();
        app.custom_domain_enabled = Some(1);
        app.custom_domain = Some("news.acme.io/".into());
        let e = EmbedSettings::from_models(&app, &list, "https://mail.example.com");
        assert!(e.hosted_url.starts_with("https://news.acme.io/subscribe/"));
    }
}
