/// Application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub app_url: String,
    /// Secret key used for AES token encryption and session signing.
    pub secret_key: String,
    /// Public origin of the Next.js app when it differs from `app_url`
    /// (cookie-authenticated GraphQL requests must come from one of them).
    pub frontend_url: Option<String>,
    /// Directory for brand logos, media assets and attachments.
    pub uploads_dir: String,
}

/// Minimum `SECRET_KEY` length.
pub const MIN_SECRET_LEN: usize = 32;
/// Example values shipped in docs and config; never acceptable in production.
pub const EXAMPLE_SECRETS: &[&str] = &[
    "change-me-in-production-32bytes!!",
    "change-me-in-production-mailer-secret-key-32chars!",
];
/// Used only when `APP_ENV=dev` and `SECRET_KEY` is unset.
const DEV_SECRET: &str = "change-me-in-production-32bytes!!";

/// `APP_ENV=dev`.
pub fn is_dev() -> bool {
    std::env::var("APP_ENV").is_ok_and(|v| v.trim() == "dev")
}

/// The secret to use, or why the process must not start. Outside dev mode
/// the key must be set, at least [`MIN_SECRET_LEN`] characters, and not one
/// of the [`EXAMPLE_SECRETS`].
pub fn check_secret_key(raw: Option<&str>, dev: bool) -> anyhow::Result<String> {
    let key = raw.map(str::trim).filter(|s| !s.is_empty());
    if dev {
        return Ok(key.unwrap_or(DEV_SECRET).to_string());
    }
    let hint =
        "generate one with `openssl rand -base64 48` (or set APP_ENV=dev for local development)";
    let Some(key) = key else {
        anyhow::bail!("SECRET_KEY is not set: {hint}");
    };
    if key.chars().count() < MIN_SECRET_LEN {
        anyhow::bail!("SECRET_KEY must be at least {MIN_SECRET_LEN} characters: {hint}");
    }
    if EXAMPLE_SECRETS.contains(&key) {
        anyhow::bail!("SECRET_KEY is the example value from the docs: {hint}");
    }
    Ok(key.to_string())
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let secret_key = check_secret_key(std::env::var("SECRET_KEY").ok().as_deref(), is_dev())?;
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://localhost/mailer".to_string()),
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string()),
            app_url: std::env::var("APP_URL")
                .unwrap_or_else(|_| "http://localhost:3000".to_string()),
            secret_key,
            frontend_url: std::env::var("FRONTEND_URL").ok().filter(|s| !s.is_empty()),
            uploads_dir: uploads_dir_from_env(),
        })
    }
}

/// `UPLOADS_DIR`, for code that sends mail outside a request and has no
/// `Config` at hand.
pub fn uploads_dir_from_env() -> String {
    std::env::var("UPLOADS_DIR").unwrap_or_else(|_| "./uploads".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_key_is_enforced_outside_dev() {
        let strong = "q8Zk1u0mV3y7pR2t9sX4wB6nC5eA1fH0";
        assert_eq!(check_secret_key(Some(strong), false).unwrap(), strong);
        for bad in [None, Some(""), Some("   "), Some("too-short")] {
            let e = check_secret_key(bad, false).unwrap_err().to_string();
            assert!(e.contains("SECRET_KEY"), "{e}");
        }
        for example in EXAMPLE_SECRETS {
            assert!(example.len() >= MIN_SECRET_LEN);
            let e = check_secret_key(Some(example), false)
                .unwrap_err()
                .to_string();
            assert!(e.contains("example"), "{e}");
        }
        // Dev mode: anything goes, with a fallback.
        assert_eq!(check_secret_key(None, true).unwrap(), DEV_SECRET);
        assert_eq!(check_secret_key(Some("short"), true).unwrap(), "short");
    }

    /// The example values in the repo's config files are all refused.
    #[test]
    fn shipped_examples_are_known() {
        for (file, text) in [
            (
                "docker-compose.yml",
                include_str!("../../../docker-compose.yml"),
            ),
            (".env.example", include_str!("../../../.env.example")),
        ] {
            let line = text
                .lines()
                .find(|l| l.trim_start().starts_with("SECRET_KEY"))
                .unwrap_or_else(|| panic!("{file}: no SECRET_KEY"));
            let value = line
                .split_once([':', '='])
                .unwrap()
                .1
                .trim()
                .trim_matches('"');
            assert!(EXAMPLE_SECRETS.contains(&value), "{file}: {value}");
        }
    }
}
