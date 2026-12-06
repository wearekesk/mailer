//! Self-service for the authenticated [`Actor`]: profile, password, API key,
//! 2FA enrolment, sessions, SES credentials, and brand team members.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder,
};

use crate::auth::{Actor, ActorKind, Area, sessions};
use crate::database::entities::{login, sessions as sessions_entity};
use crate::services::auth::{
    self, hash_password, validate_new_password, verify_password, verify_totp,
};
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

fn not_system(actor: &Actor) -> AppResult<()> {
    if actor.is_system() {
        Err(AppError::Forbidden)
    } else {
        Ok(())
    }
}

pub async fn me<C: ConnectionTrait>(db: &C, actor: &Actor) -> AppResult<login::Model> {
    not_system(actor)?;
    auth::find_user(db, actor.user_id)
        .await?
        .ok_or(AppError::Unauthorized)
}

#[derive(Debug, Clone, Default)]
pub struct ProfileInput {
    pub name: Option<String>,
    pub company: Option<String>,
    pub email: String,
    pub timezone: Option<String>,
    pub language: Option<String>,
    pub send_rate: Option<i32>,
    pub strict_delete: Option<bool>,
}

fn normalize_email(email: &str) -> AppResult<String> {
    let e = email.trim().to_string();
    if !crate::services::subscribers::is_valid_email(&e) {
        return Err(AppError::validation("email", "Enter a valid email address"));
    }
    Ok(e)
}

pub async fn update_profile<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: ProfileInput,
) -> AppResult<login::Model> {
    let user = me(db, actor).await?;
    let email = normalize_email(&input.email)?;
    if Some(email.as_str()) != user.username.as_deref()
        && login::Entity::find()
            .filter(login::Column::Username.eq(&email))
            .one(db)
            .await?
            .is_some()
    {
        return Err(AppError::validation(
            "email",
            "That email is already in use",
        ));
    }
    if let Some(tz) = input.timezone.as_deref()
        && !tz.is_empty()
        && tz.parse::<chrono_tz::Tz>().is_err()
    {
        return Err(AppError::validation("timezone", "Unknown time zone"));
    }
    if let Some(rate) = input.send_rate
        && rate < 0
    {
        return Err(AppError::validation(
            "sendRate",
            "Send rate must be positive",
        ));
    }
    let mut active: login::ActiveModel = user.into();
    active.name = Set(input.name);
    active.company = Set(input.company);
    active.username = Set(Some(email));
    active.timezone = Set(input.timezone);
    active.language = Set(input.language);
    if actor.is_main_user() {
        active.send_rate = Set(input.send_rate);
        if let Some(sd) = input.strict_delete {
            active.strict_delete = Set(Some(sd as i16));
        }
    }
    Ok(active.update(db).await?)
}

/// Change password; every other session of the user is revoked.
pub async fn change_password<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    current: &str,
    new: &str,
) -> AppResult<()> {
    let user = me(db, actor).await?;
    if !verify_password(current, user.password.as_deref().unwrap_or("")) {
        return Err(AppError::validation(
            "currentPassword",
            "Current password is incorrect",
        ));
    }
    validate_new_password(new).map_err(|_| {
        AppError::validation(
            "newPassword",
            format!(
                "Password must be at least {} characters",
                auth::MIN_PASSWORD_LEN
            ),
        )
    })?;
    let mut active: login::ActiveModel = user.into();
    active.password = Set(Some(hash_password(new)?));
    active.update(db).await?;
    sessions::revoke_all(db, actor.user_id, current_session(actor)).await?;
    Ok(())
}

fn current_session(actor: &Actor) -> Option<&str> {
    match &actor.kind {
        ActorKind::Session { session_id } => Some(session_id.as_str()),
        _ => None,
    }
}

/// Rotate the API key (main users only). The previous key stops working.
pub async fn regenerate_api_key<C: ConnectionTrait>(db: &C, actor: &Actor) -> AppResult<String> {
    actor.require(Area::BrandAdmin)?;
    let user = me(db, actor).await?;
    let key = auth::new_api_key();
    let mut active: login::ActiveModel = user.into();
    active.api_key_prev = Set(Some(String::new()));
    active.api_key = Set(Some(key.clone()));
    active.update(db).await?;
    Ok(key)
}

pub struct TotpEnrollment {
    pub secret: String,
    pub otpauth_url: String,
    pub qr_svg: String,
}

/// Store a fresh (not yet enabled) TOTP secret and return enrolment data.
/// Refused while 2FA is already enabled.
pub async fn begin_totp<C: ConnectionTrait>(db: &C, actor: &Actor) -> AppResult<TotpEnrollment> {
    let user = me(db, actor).await?;
    if auth::two_factor_enabled(&user) {
        return Err(AppError::Conflict(
            "Two-factor authentication is already enabled".into(),
        ));
    }
    let secret = auth::generate_totp_secret();
    let account = user.username.clone().unwrap_or_default();
    let otpauth_url = auth::totp_provisioning_url(&secret, &account, "Mailer")
        .ok_or_else(|| AppError::Internal("totp url".into()))?;
    let qr_svg = auth::qr_svg(&otpauth_url).unwrap_or_default();
    let mut active: login::ActiveModel = user.into();
    active.auth_key = Set(Some(secret.clone()));
    active.auth_enabled = Set(Some(0));
    active.update(db).await?;
    Ok(TotpEnrollment {
        secret,
        otpauth_url,
        qr_svg,
    })
}

pub async fn confirm_totp<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    code: &str,
) -> AppResult<login::Model> {
    let user = me(db, actor).await?;
    let secret = user.auth_key.clone().unwrap_or_default();
    if secret.is_empty() {
        return Err(AppError::Conflict(
            "Start two-factor enrolment first".into(),
        ));
    }
    if !verify_totp(&secret, code) {
        return Err(AppError::validation("code", "That code is not valid"));
    }
    let mut active: login::ActiveModel = user.into();
    active.auth_enabled = Set(Some(1));
    Ok(active.update(db).await?)
}

/// Disable 2FA; requires a current code.
pub async fn disable_totp<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    code: &str,
) -> AppResult<login::Model> {
    let user = me(db, actor).await?;
    if !auth::two_factor_enabled(&user) {
        return Ok(user);
    }
    if !verify_totp(user.auth_key.as_deref().unwrap_or(""), code) {
        return Err(AppError::validation("code", "That code is not valid"));
    }
    let mut active: login::ActiveModel = user.into();
    active.auth_enabled = Set(Some(0));
    active.auth_key = Set(Some(String::new()));
    Ok(active.update(db).await?)
}

// ── Password reset email ─────────────────────────────────────────────────────

/// Create a reset token for `email` and email the link, sending through the
/// SMTP settings of a brand the user belongs to. Unknown emails are a silent
/// no-op so callers can always answer the same way.
pub async fn send_password_reset<C: ConnectionTrait>(
    db: &C,
    app_url: &str,
    email: &str,
) -> AppResult<()> {
    use crate::database::entities::apps;
    let Some((token, user)) = auth::request_password_reset(db, email).await? else {
        return Ok(());
    };
    let brand = match (user.tied_to, user.app) {
        (Some(_), Some(brand_id)) => apps::Entity::find_by_id(brand_id).one(db).await?,
        _ => {
            apps::Entity::find()
                .filter(apps::Column::UserId.eq(user.id))
                .order_by_asc(apps::Column::Id)
                .one(db)
                .await?
        }
    };
    let link = format!(
        "{}/reset-password?token={token}",
        app_url.trim_end_matches('/')
    );
    let Some(brand) = brand else {
        tracing::warn!(
            user_id = user.id,
            "no brand to send password reset through; link logged"
        );
        tracing::info!(%link, "password reset link");
        return Ok(());
    };
    let to = user.username.clone().unwrap_or_default();
    let html = format!(
        "<p>Someone asked to reset the password for your Mailer account.</p>\
         <p><a href=\"{link}\">Reset your password</a> (valid for one hour).</p>\
         <p>If this wasn't you, ignore this email.</p>"
    );
    let plain = format!(
        "Reset your Mailer password (valid for one hour): {link}\n\nIf this wasn't you, ignore this email."
    );
    crate::services::mailer::send_via_brand(
        &brand,
        crate::services::mailer::OutboundEmail {
            from_name: brand.from_name.clone().unwrap_or_else(|| "Mailer".into()),
            from_email: brand.from_email.clone().unwrap_or_default(),
            to_email: to,
            to_name: user.name.clone(),
            reply_to: brand.reply_to.clone().unwrap_or_default(),
            subject: "Reset your Mailer password".into(),
            html,
            plain,
            attachments: Vec::new(),
            ..Default::default()
        },
    )
    .await?;
    Ok(())
}

// ── Sessions ─────────────────────────────────────────────────────────────────

pub struct SessionView {
    pub row: sessions_entity::Model,
    pub current: bool,
}

pub async fn list_sessions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    page: PageRequest,
) -> AppResult<Page<SessionView>> {
    not_system(actor)?;
    let all = sessions::list(db, actor.user_id).await?;
    let current = current_session(actor).map(str::to_string);
    Ok(Page::from_vec(all, page).map(|row| SessionView {
        current: current.as_deref() == Some(row.id.as_str()),
        row,
    }))
}

pub async fn revoke_session<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    session_id: &str,
) -> AppResult<bool> {
    not_system(actor)?;
    sessions::revoke(db, actor.user_id, session_id).await
}

pub async fn revoke_other_sessions<C: ConnectionTrait>(db: &C, actor: &Actor) -> AppResult<u64> {
    not_system(actor)?;
    sessions::revoke_all(db, actor.user_id, current_session(actor)).await
}

// ── SES credentials (stored on the main user) ────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct SesCredentials {
    pub access_key: Option<String>,
    /// `None` keeps the stored secret.
    pub secret_key: Option<String>,
    pub endpoint: Option<String>,
}

pub async fn update_ses_credentials<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: SesCredentials,
) -> AppResult<login::Model> {
    actor.require(Area::BrandAdmin)?;
    let user = me(db, actor).await?;
    let mut active: login::ActiveModel = user.into();
    active.s3_key = Set(input.access_key.filter(|s| !s.trim().is_empty()));
    if let Some(secret) = input.secret_key.filter(|s| !s.trim().is_empty()) {
        active.s3_secret = Set(Some(secret));
    }
    active.ses_endpoint = Set(input.endpoint.filter(|s| !s.trim().is_empty()));
    Ok(active.update(db).await?)
}

// ── Team (brand sub-users) ───────────────────────────────────────────────────

pub async fn list_team<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<login::Model>> {
    actor.require(Area::BrandAdmin)?;
    authz::brand(db, actor, brand_id).await?;
    let select = login::Entity::find()
        .filter(login::Column::App.eq(brand_id))
        .filter(login::Column::TiedTo.is_not_null())
        .order_by_asc(login::Column::Id);
    pagination::fetch(db, select, page).await
}

pub struct TeamMemberInput {
    pub name: Option<String>,
    pub email: String,
    pub password: String,
}

pub async fn create_team_member<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: TeamMemberInput,
) -> AppResult<login::Model> {
    actor.require(Area::BrandAdmin)?;
    authz::brand(db, actor, brand_id).await?;
    let email = normalize_email(&input.email)?;
    validate_new_password(&input.password)?;
    if login::Entity::find()
        .filter(login::Column::Username.eq(&email))
        .one(db)
        .await?
        .is_some()
    {
        return Err(AppError::validation(
            "email",
            "A user with that email already exists",
        ));
    }
    Ok(login::ActiveModel {
        username: Set(Some(email)),
        password: Set(Some(hash_password(&input.password)?)),
        name: Set(input.name.filter(|n| !n.trim().is_empty())),
        tied_to: Set(Some(actor.owner_id)),
        app: Set(Some(brand_id)),
        cron: Set(Some(0)),
        auth_enabled: Set(Some(0)),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn delete_team_member<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    user_id: i32,
) -> AppResult<()> {
    let user = authz::sub_user(db, actor, user_id).await?;
    sessions::revoke_all(db, user.id, None).await?;
    login::Entity::delete_by_id(user.id).exec(db).await?;
    Ok(())
}
