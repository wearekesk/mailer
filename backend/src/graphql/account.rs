//! Authentication (login, 2FA, logout, password reset) and account
//! self-service (`me`, profile, API keys, TOTP, sessions, SES credentials).

use async_graphql::{Context, Enum, InputObject, Object, Result, SimpleObject};

use super::connection::{Args, Conn, paginate};
use super::context::{actor, db, req, state};
use crate::auth::sessions::{
    self, PRE_2FA_COOKIE, PRE_2FA_TTL_SECS, SESSION_COOKIE, SESSION_TTL_SECS,
    SHORT_SESSION_TTL_SECS,
};
use crate::auth::{Actor, ActorKind};
use crate::database::entities::login;
use crate::services::rate_limit::{self, Bucket};
use crate::services::{account, auth};
use crate::utils::errors::{AppError, AppResult};
use crate::utils::opaque_id::{Brand as BrandTag, OpaqueId, User as UserTag};

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum UserKind {
    /// Main account owner: every brand and scope.
    Owner,
    /// Team member: the brands and scopes the owner granted.
    TeamMember,
}

#[derive(SimpleObject)]
pub struct SesSendQuota {
    pub max24_hour_send: f64,
    pub max_send_rate: f64,
    pub sent_last24_hours: f64,
}

pub struct SesSettings {
    endpoint: Option<String>,
    access_key_configured: bool,
    key: Option<String>,
    secret: Option<String>,
}

#[Object]
impl SesSettings {
    async fn endpoint(&self) -> Option<&str> {
        self.endpoint.as_deref()
    }

    async fn region(&self) -> Option<String> {
        self.endpoint
            .as_deref()
            .map(crate::services::ses::region_from_endpoint)
    }

    async fn access_key_configured(&self) -> bool {
        self.access_key_configured
    }

    /// An access key ID or a secret is stored (removable), even if the pair
    /// is incomplete.
    async fn keys_stored(&self) -> bool {
        self.key.is_some() || self.secret.is_some()
    }

    /// Live quota from SES (null when not configured or unreachable).
    async fn send_quota(&self) -> Option<SesSendQuota> {
        let (key, secret) = (self.key.as_deref()?, self.secret.as_deref()?);
        let region =
            crate::services::ses::region_from_endpoint(self.endpoint.as_deref().unwrap_or(""));
        let q = crate::services::ses::get_send_quota(key, secret, &region)
            .await
            .ok()?;
        Some(SesSendQuota {
            max24_hour_send: q.max_24_hour,
            max_send_rate: q.max_send_rate,
            sent_last24_hours: q.sent_last_24_hours,
        })
    }
}

pub struct Me {
    user: login::Model,
    actor: Actor,
}

#[Object]
impl Me {
    async fn id(&self) -> OpaqueId<UserTag> {
        OpaqueId::new(self.user.id)
    }

    async fn name(&self) -> Option<&str> {
        self.user.name.as_deref()
    }

    async fn email(&self) -> &str {
        self.user.username.as_deref().unwrap_or_default()
    }

    async fn company(&self) -> Option<&str> {
        self.user.company.as_deref()
    }

    async fn timezone(&self) -> Option<&str> {
        self.user.timezone.as_deref()
    }

    async fn language(&self) -> Option<&str> {
        self.user.language.as_deref()
    }

    async fn kind(&self) -> UserKind {
        if self.actor.account_owner {
            UserKind::Owner
        } else {
            UserKind::TeamMember
        }
    }

    /// Brands the caller may access; null = every brand of the account.
    async fn brand_scope(&self) -> Option<Vec<OpaqueId<BrandTag>>> {
        super::permissions::brand_ids_out(&self.actor.scope)
    }

    /// Effective scopes of this request (an API key's are narrowed to the
    /// key).
    async fn scopes(&self) -> Vec<super::permissions::Scope> {
        super::permissions::scopes_out(self.actor.scopes)
    }

    /// API keys you manage (the owner sees every key of the account).
    /// Browser session only.
    async fn api_keys(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<super::permissions::ApiKey>> {
        let db = db(ctx);
        let actor = &self.actor;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(crate::services::api_keys::list(db, actor, page)
                .await?
                .map(super::permissions::ApiKey))
        })
        .await
    }

    /// Team members of the account you can manage (needs `TEAM_READ`).
    async fn team_members(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<super::brands::TeamMember>> {
        let db = db(ctx);
        let actor = &self.actor;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(account::list_members(db, actor, page)
                .await?
                .map(super::brands::TeamMember))
        })
        .await
    }

    async fn two_factor_enabled(&self) -> bool {
        auth::two_factor_enabled(&self.user)
    }

    async fn send_rate(&self) -> Option<i32> {
        self.user.send_rate
    }

    async fn strict_delete(&self) -> bool {
        self.user.strict_delete.unwrap_or(0) == 1
    }

    async fn ses(&self) -> Option<SesSettings> {
        if !self.actor.is_main_user() {
            return None;
        }
        let key = crate::services::ses::clean_key(self.user.s3_key.as_deref());
        let secret = crate::services::ses::clean_key(self.user.s3_secret.as_deref());
        Some(SesSettings {
            endpoint: self.user.ses_endpoint.clone().filter(|s| !s.is_empty()),
            access_key_configured: key.is_some() && secret.is_some(),
            key,
            secret,
        })
    }
}

pub struct Session(account::SessionView);

#[Object]
impl Session {
    /// Opaque session id (a hash; not usable as a credential).
    async fn id(&self) -> super::scalars::SessionId {
        super::scalars::SessionId(self.0.row.id.clone())
    }

    async fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        ts(self.0.row.created_at)
    }

    async fn last_seen_at(&self) -> chrono::DateTime<chrono::Utc> {
        ts(self.0.row.last_seen_at)
    }

    async fn expires_at(&self) -> chrono::DateTime<chrono::Utc> {
        ts(self.0.row.expires_at)
    }

    async fn ip(&self) -> Option<&str> {
        self.0.row.ip.as_deref()
    }

    async fn user_agent(&self) -> Option<&str> {
        self.0.row.user_agent.as_deref()
    }

    async fn current(&self) -> bool {
        self.0.current
    }
}

fn ts(secs: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(secs, 0).unwrap_or_default()
}

#[derive(SimpleObject)]
pub struct TotpEnrollment {
    /// Base32 secret for manual entry.
    pub secret: String,
    /// otpauth:// URL.
    pub otpauth_url: String,
    /// QR code as an SVG string (server-rendered).
    pub qr_svg: String,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum LoginStatus {
    /// Session cookie `mailer_session` was set.
    Ok,
    /// Password accepted; a short-lived pending-2FA cookie was set. Call verifyTwoFactor.
    NeedsTwoFactor,
}

#[derive(SimpleObject)]
pub struct LoginResult {
    pub status: LoginStatus,
    /// Present when status is OK.
    pub me: Option<Me>,
}

#[derive(InputObject)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
    /// Extend session lifetime (30 days instead of 12 hours).
    #[graphql(default_with = "Some(false)")]
    pub remember: Option<bool>,
}

#[derive(InputObject)]
pub struct UpdateProfileInput {
    pub name: Option<String>,
    pub company: Option<String>,
    pub email: String,
    pub timezone: Option<String>,
    pub language: Option<String>,
    pub send_rate: Option<i32>,
    pub strict_delete: Option<bool>,
    /// Required when `email` changes (VALIDATION on `currentPassword`
    /// otherwise).
    pub current_password: Option<String>,
}

#[derive(InputObject)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(InputObject)]
pub struct SesCredentialsInput {
    /// Empty keeps the stored key ID.
    pub access_key: Option<String>,
    /// Empty keeps the stored secret.
    pub secret_key: Option<String>,
    pub endpoint: Option<String>,
    /// Remove the stored keys (the key fields are ignored).
    #[graphql(default)]
    pub clear_keys: bool,
}

// ── Helpers ──────────────────────────────────────────────────────────────────

async fn me_of(ctx: &Context<'_>, actor: &Actor) -> AppResult<Me> {
    let user = account::me(db(ctx), actor).await?;
    Ok(Me {
        user,
        actor: actor.clone(),
    })
}

fn set_cookie(ctx: &Context<'_>, name: &str, value: &str, max_age: i64) {
    let secure = req(ctx).secure_cookies;
    ctx.append_http_header("Set-Cookie", sessions::cookie(name, value, max_age, secure));
}

/// Issue a full session for `user` and return `me`.
async fn start_session(ctx: &Context<'_>, user: &login::Model, remember: bool) -> AppResult<Me> {
    let ttl = if remember {
        SESSION_TTL_SECS
    } else {
        SHORT_SESSION_TTL_SECS
    };
    crate::services::auth::clear_reset_token(db(ctx), user).await?;
    let token = sessions::create_with_ttl(db(ctx), user.id, &req(ctx).client, ttl).await?;
    // Session cookie lives as long as the server-side session.
    set_cookie(ctx, SESSION_COOKIE, &token, ttl);
    let session_id = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(token.as_bytes()));
    let actor = Actor::from_user(user, ActorKind::Session { session_id });
    Ok(Me {
        user: user.clone(),
        actor,
    })
}

fn rate_key(ctx: &Context<'_>, identity: &str) -> String {
    format!(
        "{}|{}",
        req(ctx).client.ip.as_deref().unwrap_or("-"),
        identity.trim()
    )
}

// ── Query ────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct AccountQuery;

#[Object]
impl AccountQuery {
    /// Null when not authenticated (never errors).
    async fn me(&self, ctx: &Context<'_>) -> Result<Option<Me>> {
        match req(ctx).actor.as_ref() {
            Some(a) if !a.is_system() => Ok(Some(me_of(ctx, a).await?)),
            _ => Ok(None),
        }
    }

    async fn sessions(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<Session>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(account::list_sessions(db, actor, page).await?.map(Session))
        })
        .await
    }
}

// ── Mutation ─────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct AccountMutation;

#[Object]
impl AccountMutation {
    async fn login(&self, ctx: &Context<'_>, input: LoginInput) -> Result<LoginResult> {
        rate_limit::check(Bucket::Login, &rate_key(ctx, &input.email))?;
        rate_limit::check(Bucket::LoginAccount, &rate_limit::account_key(&input.email))?;
        match auth::login(db(ctx), &input.email, &input.password).await? {
            auth::LoginOutcome::Invalid => {
                Err(AppError::validation("password", "Invalid email or password").into())
            }
            auth::LoginOutcome::Authenticated(user) => Ok(LoginResult {
                status: LoginStatus::Ok,
                me: Some(start_session(ctx, &user, input.remember.unwrap_or(false)).await?),
            }),
            auth::LoginOutcome::NeedsTwoFactor(user) => {
                let token = sessions::create_pre_2fa(db(ctx), user.id, &req(ctx).client).await?;
                // The remember-me choice travels with the pending cookie:
                // "<token>.<0|1>".
                let value = format!("{token}.{}", input.remember.unwrap_or(false) as u8);
                set_cookie(ctx, PRE_2FA_COOKIE, &value, PRE_2FA_TTL_SECS);
                Ok(LoginResult {
                    status: LoginStatus::NeedsTwoFactor,
                    me: None,
                })
            }
        }
    }

    async fn verify_two_factor(&self, ctx: &Context<'_>, code: String) -> Result<LoginResult> {
        let raw = req(ctx)
            .pre_2fa_token
            .clone()
            .ok_or(AppError::Unauthorized)?;
        let (token, remember) = raw.split_once('.').unwrap_or((raw.as_str(), "0"));
        let user = sessions::peek_pre_2fa(db(ctx), token)
            .await?
            .ok_or(AppError::Unauthorized)?;
        // Per user, not per pending token or IP: a fresh password login
        // must not reset the code budget.
        rate_limit::check(Bucket::TwoFactor, &rate_limit::user_key(user.id))?;
        if !auth::accept_totp(db(ctx), &user, &code).await? {
            return Err(AppError::validation("code", "That code is not valid").into());
        }
        sessions::take_pre_2fa(db(ctx), token).await?;
        set_cookie(ctx, PRE_2FA_COOKIE, "", 0);
        Ok(LoginResult {
            status: LoginStatus::Ok,
            me: Some(start_session(ctx, &user, remember == "1").await?),
        })
    }

    async fn logout(&self, ctx: &Context<'_>) -> Result<bool> {
        if let Some(token) = req(ctx).session_token.as_deref() {
            sessions::revoke_token(db(ctx), token).await?;
        }
        set_cookie(ctx, SESSION_COOKIE, "", 0);
        Ok(true)
    }

    /// Always returns true (does not reveal whether the email exists).
    async fn request_password_reset(&self, ctx: &Context<'_>, email: String) -> Result<bool> {
        // Per (ip, email) and per email: behind a proxy whose client IP isn't
        // trusted every caller shares one ip, so an ip-only key would cap
        // resets for the whole install.
        rate_limit::check(Bucket::PasswordReset, &rate_key(ctx, &email.to_lowercase()))?;
        rate_limit::check(
            Bucket::PasswordReset,
            &format!("reset|{}", rate_limit::account_key(&email)),
        )?;
        let app_url = state(ctx)
            .config
            .frontend_url
            .clone()
            .unwrap_or_else(|| state(ctx).config.app_url.clone());
        if let Err(e) = account::send_password_reset(db(ctx), &app_url, &email).await {
            tracing::error!(error = %e, "password reset email failed");
        }
        Ok(true)
    }

    async fn reset_password(
        &self,
        ctx: &Context<'_>,
        token: String,
        password: String,
    ) -> Result<bool> {
        rate_limit::check(Bucket::Login, &rate_key(ctx, "reset"))?;
        let user = auth::reset_password(db(ctx), &token, &password).await?;
        sessions::revoke_all(db(ctx), user.id, None).await?;
        Ok(true)
    }

    async fn update_profile(&self, ctx: &Context<'_>, input: UpdateProfileInput) -> Result<Me> {
        let a = actor(ctx)?;
        if input
            .current_password
            .as_deref()
            .is_some_and(|p| !p.is_empty())
        {
            rate_limit::check(Bucket::Login, &rate_key(ctx, &a.user_id.to_string()))?;
        }
        account::update_profile(
            db(ctx),
            a,
            account::ProfileInput {
                name: input.name,
                company: input.company,
                email: input.email,
                timezone: input.timezone,
                language: input.language,
                send_rate: input.send_rate,
                strict_delete: input.strict_delete,
                current_password: input.current_password,
            },
        )
        .await?;
        Ok(me_of(ctx, a).await?)
    }

    async fn change_password(&self, ctx: &Context<'_>, input: ChangePasswordInput) -> Result<bool> {
        let a = actor(ctx)?;
        rate_limit::check(Bucket::Login, &rate_key(ctx, &a.user_id.to_string()))?;
        account::change_password(db(ctx), a, &input.current_password, &input.new_password).await?;
        Ok(true)
    }

    async fn begin_totp_enrollment(&self, ctx: &Context<'_>) -> Result<TotpEnrollment> {
        let e = account::begin_totp(db(ctx), actor(ctx)?).await?;
        Ok(TotpEnrollment {
            secret: e.secret,
            otpauth_url: e.otpauth_url,
            qr_svg: e.qr_svg,
        })
    }

    async fn confirm_totp(&self, ctx: &Context<'_>, code: String) -> Result<Me> {
        let a = actor(ctx)?;
        rate_limit::check(Bucket::TwoFactor, &rate_limit::user_key(a.user_id))?;
        account::confirm_totp(db(ctx), a, &code).await?;
        Ok(me_of(ctx, a).await?)
    }

    async fn disable_totp(&self, ctx: &Context<'_>, code: String) -> Result<Me> {
        let a = actor(ctx)?;
        rate_limit::check(Bucket::TwoFactor, &rate_limit::user_key(a.user_id))?;
        account::disable_totp(db(ctx), a, &code).await?;
        Ok(me_of(ctx, a).await?)
    }

    async fn revoke_session(
        &self,
        ctx: &Context<'_>,
        id: super::scalars::SessionId,
    ) -> Result<bool> {
        Ok(account::revoke_session(db(ctx), actor(ctx)?, &id.0).await?)
    }

    async fn revoke_other_sessions(&self, ctx: &Context<'_>) -> Result<i32> {
        Ok(account::revoke_other_sessions(db(ctx), actor(ctx)?).await? as i32)
    }

    async fn update_ses_credentials(
        &self,
        ctx: &Context<'_>,
        input: SesCredentialsInput,
    ) -> Result<Me> {
        let a = actor(ctx)?;
        account::update_ses_credentials(
            db(ctx),
            a,
            account::SesCredentials {
                access_key: input.access_key,
                secret_key: input.secret_key,
                endpoint: input.endpoint,
                clear_keys: input.clear_keys,
            },
        )
        .await?;
        Ok(me_of(ctx, a).await?)
    }
}
