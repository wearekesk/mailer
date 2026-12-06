//! Signup-form spam protection: Google reCAPTCHA v2 or Cloudflare Turnstile,
//! chosen per brand. Both providers share the brand's site/secret key
//! columns; the token is verified server-side against the provider's fixed
//! siteverify endpoint.

use std::time::Duration;

use crate::database::entities::apps;
use crate::utils::errors::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    None,
    Recaptcha,
    Turnstile,
}

impl Provider {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "" => Some(Self::None),
            "recaptcha" => Some(Self::Recaptcha),
            "turnstile" => Some(Self::Turnstile),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Recaptcha => "recaptcha",
            Self::Turnstile => "turnstile",
        }
    }

    /// Browser script that renders the widget.
    pub fn script_url(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Recaptcha => Some("https://www.google.com/recaptcha/api.js"),
            Self::Turnstile => Some("https://challenges.cloudflare.com/turnstile/v0/api.js"),
        }
    }

    /// Widget container class and the form field its token is posted in.
    pub fn widget(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::None => None,
            Self::Recaptcha => Some(("g-recaptcha", "g-recaptcha-response")),
            Self::Turnstile => Some(("cf-turnstile", "cf-turnstile-response")),
        }
    }

    fn verify_url(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Recaptcha => Some("https://www.google.com/recaptcha/api/siteverify"),
            Self::Turnstile => Some("https://challenges.cloudflare.com/turnstile/v0/siteverify"),
        }
    }
}

fn nonempty(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|s| !s.is_empty())
}

/// Effective provider: only active when both keys are configured.
pub fn provider(brand: &apps::Model) -> Provider {
    let configured = nonempty(brand.captcha_site_key.as_deref()).is_some()
        && nonempty(brand.captcha_secret_key.as_deref()).is_some();
    if !configured {
        return Provider::None;
    }
    match brand.captcha_provider.as_deref().and_then(Provider::parse) {
        Some(p) => p,
        // Legacy rows: keys set, provider unset → reCAPTCHA.
        None => Provider::Recaptcha,
    }
}

/// Public site key for the widget, when a provider is active.
pub fn site_key(brand: &apps::Model) -> Option<String> {
    (provider(brand) != Provider::None)
        .then(|| brand.captcha_site_key.clone())
        .flatten()
}

static CLIENT: std::sync::LazyLock<reqwest::Client> = std::sync::LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client")
});

/// Verify `token` for `brand`. No-op when the brand has no active captcha.
/// `field` names the input for validation errors.
pub async fn verify(
    brand: &apps::Model,
    token: Option<&str>,
    ip: Option<&str>,
    field: &str,
) -> AppResult<()> {
    let p = provider(brand);
    let Some(url) = p.verify_url() else {
        return Ok(());
    };
    let token = nonempty(token)
        .ok_or_else(|| AppError::validation(field, "Please complete the captcha"))?;
    let secret = brand.captcha_secret_key.as_deref().unwrap_or_default();
    let mut form = vec![("secret", secret), ("response", token)];
    if let Some(ip) = nonempty(ip) {
        form.push(("remoteip", ip));
    }
    let ok = match CLIENT.post(url).form(&form).send().await {
        Ok(r) => r
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| v.get("success").and_then(|s| s.as_bool()))
            .unwrap_or(false),
        Err(e) => {
            tracing::warn!(error = %e, provider = p.as_str(), "captcha verification request failed");
            false
        }
    };
    if ok {
        Ok(())
    } else {
        Err(AppError::validation(field, "Captcha verification failed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brand(provider: Option<&str>, site: Option<&str>, secret: Option<&str>) -> apps::Model {
        apps::Model {
            captcha_provider: provider.map(Into::into),
            captcha_site_key: site.map(Into::into),
            captcha_secret_key: secret.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn provider_resolution() {
        assert_eq!(provider(&brand(None, None, None)), Provider::None);
        assert_eq!(
            provider(&brand(None, Some("s"), Some("k"))),
            Provider::Recaptcha
        );
        assert_eq!(
            provider(&brand(Some("turnstile"), Some("s"), Some("k"))),
            Provider::Turnstile
        );
        assert_eq!(
            provider(&brand(Some("turnstile"), Some("s"), None)),
            Provider::None
        );
        assert_eq!(
            provider(&brand(Some("none"), Some("s"), Some("k"))),
            Provider::None
        );
        assert_eq!(
            site_key(&brand(Some("turnstile"), Some("s"), Some("k"))).as_deref(),
            Some("s")
        );
    }

    #[tokio::test]
    async fn missing_token_is_a_validation_error() {
        let b = brand(Some("turnstile"), Some("s"), Some("k"));
        let e = verify(&b, None, None, "captchaToken").await.unwrap_err();
        assert_eq!(e.code(), "VALIDATION");
        assert!(
            verify(&brand(None, None, None), None, None, "x")
                .await
                .is_ok()
        );
    }

    /// Cloudflare's documented test secret that always passes:
    /// `cargo test -- --ignored captcha`.
    #[tokio::test]
    #[ignore]
    async fn turnstile_test_keys() {
        let b = brand(
            Some("turnstile"),
            Some("1x00000000000000000000AA"),
            Some("1x0000000000000000000000000000000AA"),
        );
        assert!(
            verify(&b, Some("XXXX.DUMMY.TOKEN.XXXX"), None, "captchaToken")
                .await
                .is_ok()
        );
    }
}
