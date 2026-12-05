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

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://localhost/mailer".to_string()),
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string()),
            app_url: std::env::var("APP_URL")
                .unwrap_or_else(|_| "http://localhost:3000".to_string()),
            secret_key: std::env::var("SECRET_KEY")
                .unwrap_or_else(|_| "change-me-in-production-32bytes!!".to_string()),
            frontend_url: std::env::var("FRONTEND_URL").ok().filter(|s| !s.is_empty()),
            uploads_dir: std::env::var("UPLOADS_DIR").unwrap_or_else(|_| "./uploads".to_string()),
        })
    }
}
