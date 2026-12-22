//! Self-service for the authenticated [`Actor`]: profile, password, API key,
//! 2FA enrolment, sessions, SES credentials, and brand team members.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder,
};

use crate::auth::{Actor, ActorKind, Scope, sessions};
use crate::database::entities::{login, sessions as sessions_entity};
use crate::services::auth::{self, hash_password, validate_new_password, verify_password};
use crate::services::authz;
use crate::services::pagination::{Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

fn not_system(actor: &Actor) -> AppResult<()> {
    if actor.is_system() {
        Err(AppError::Forbidden)
    } else {
        Ok(())
    }
}

/// Account-security self-service: browser sessions only (never an API key).
async fn me_session<C: ConnectionTrait>(db: &C, actor: &Actor) -> AppResult<login::Model> {
    actor.require_session()?;
    me(db, actor).await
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
    /// Required when `email` differs from the stored login email.
    pub current_password: Option<String>,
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
    let user = me_session(db, actor).await?;
    let email = normalize_email(&input.email)?;
    let email_changed = Some(email.as_str()) != user.username.as_deref();
    if email_changed {
        // The login email is a credential (password resets go there).
        let current = input.current_password.as_deref().unwrap_or("");
        if current.is_empty() {
            return Err(AppError::validation(
                "currentPassword",
                "Enter your current password to change your email",
            ));
        }
        if !verify_password(current, user.password.as_deref().unwrap_or("")) {
            return Err(AppError::validation(
                "currentPassword",
                "Current password is incorrect",
            ));
        }
        if login::Entity::find()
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
    let user = me_session(db, actor).await?;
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

pub struct TotpEnrollment {
    pub secret: String,
    pub otpauth_url: String,
    pub qr_svg: String,
}

/// Store a fresh (not yet enabled) TOTP secret and return enrolment data.
/// Refused while 2FA is already enabled.
pub async fn begin_totp<C: ConnectionTrait>(db: &C, actor: &Actor) -> AppResult<TotpEnrollment> {
    let user = me_session(db, actor).await?;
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
    active.totp_last_step = Set(None);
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
    let user = me_session(db, actor).await?;
    let secret = user.auth_key.clone().unwrap_or_default();
    if secret.is_empty() {
        return Err(AppError::Conflict(
            "Start two-factor enrolment first".into(),
        ));
    }
    if !auth::accept_totp(db, &user, code).await? {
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
    let user = me_session(db, actor).await?;
    if !auth::two_factor_enabled(&user) {
        return Ok(user);
    }
    if !auth::accept_totp(db, &user, code).await? {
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
    // A team member's first brand, else the account's first brand.
    let account = user.tied_to.unwrap_or(user.id);
    let mut q = apps::Entity::find()
        .filter(apps::Column::UserId.eq(account))
        .order_by_asc(apps::Column::Id);
    if let crate::auth::BrandScope::Some(ids) =
        crate::auth::BrandScope::from_json(user.team_brand_ids.as_ref())
    {
        q = q.filter(apps::Column::Id.is_in(ids));
    }
    let brand = q.one(db).await?;
    let link = format!(
        "{}/reset-password?token={token}",
        app_url.trim_end_matches('/')
    );
    let Some(brand) = brand else {
        // Never log the link or token: logs are not a secure channel.
        tracing::warn!(
            user_id = user.id,
            "password reset requested but the account has no brand to send it through; \
             no email was sent"
        );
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
        db,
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
    actor.require_session()?;
    sessions::revoke(db, actor.user_id, session_id).await
}

pub async fn revoke_other_sessions<C: ConnectionTrait>(db: &C, actor: &Actor) -> AppResult<u64> {
    actor.require_session()?;
    sessions::revoke_all(db, actor.user_id, current_session(actor)).await
}

// ── SES credentials (stored on the main user) ────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct SesCredentials {
    pub access_key: Option<String>,
    /// `None` keeps the stored secret.
    pub secret_key: Option<String>,
    pub endpoint: Option<String>,
    /// Remove the stored keys.
    pub clear_keys: bool,
}

pub async fn update_ses_credentials<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: SesCredentials,
) -> AppResult<login::Model> {
    actor.require_session()?;
    actor.require_main_user()?;
    use crate::services::ses::clean_key;
    let user = me_session(db, actor).await?;
    let access_key = clean_key(input.access_key.as_deref());
    let secret_key = clean_key(input.secret_key.as_deref());
    // A new access key ID with the old secret is a mismatched pair; AWS
    // rejects every call with `SignatureDoesNotMatch`.
    if !input.clear_keys
        && let Some(key) = &access_key
        && secret_key.is_none()
        && clean_key(user.s3_key.as_deref()).as_ref() != Some(key)
    {
        return Err(AppError::BadRequest(
            "Enter the secret access key that belongs to the new access key ID".into(),
        ));
    }
    let mut active: login::ActiveModel = user.into();
    if input.clear_keys {
        active.s3_key = Set(None);
        active.s3_secret = Set(None);
        active.ses_endpoint = Set(clean_key(input.endpoint.as_deref()));
        return Ok(active.update(db).await?);
    }
    // Empty fields keep the stored keys.
    if let Some(key) = access_key {
        active.s3_key = Set(Some(key));
    }
    if let Some(secret) = secret_key {
        active.s3_secret = Set(Some(secret));
    }
    active.ses_endpoint = Set(clean_key(input.endpoint.as_deref()));
    Ok(active.update(db).await?)
}

// ── Team members (sub-users) ─────────────────────────────────────────────────

/// A team member's access.
pub fn member_access(user: &login::Model) -> (crate::auth::BrandScope, crate::auth::ScopeSet) {
    (
        crate::auth::BrandScope::from_json(user.team_brand_ids.as_ref()),
        crate::auth::ScopeSet::from_json(user.team_scopes.as_ref()),
    )
}

/// Whether `actor` may manage `member`: the member's brands and scopes must
/// lie within the actor's own (the account owner manages everyone).
fn can_manage(actor: &Actor, member: &login::Model) -> bool {
    use crate::auth::BrandScope;
    let (brands, scopes) = member_access(member);
    let brands_ok = match (&actor.scope, &brands) {
        (BrandScope::All | BrandScope::Owned, _) => true,
        (BrandScope::Some(_), BrandScope::Owned | BrandScope::All) => false,
        (BrandScope::Some(mine), BrandScope::Some(theirs)) => {
            theirs.iter().all(|b| mine.contains(b))
        }
    };
    brands_ok && scopes.is_subset(actor.scopes)
}

/// Every team member of the account the actor may see.
pub async fn list_members<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    page: PageRequest,
) -> AppResult<Page<login::Model>> {
    actor.require(Scope::TeamRead)?;
    let rows = login::Entity::find()
        .filter(login::Column::TiedTo.eq(actor.owner_id))
        .order_by_asc(login::Column::Id)
        .all(db)
        .await?
        .into_iter()
        .filter(|u| can_manage(actor, u) || actor.account_owner)
        .collect();
    Ok(Page::from_vec(rows, page))
}

/// Team members with access to one brand.
pub async fn list_team<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<login::Model>> {
    actor.require(Scope::TeamRead)?;
    authz::brand(db, actor, brand_id).await?;
    let rows = login::Entity::find()
        .filter(login::Column::TiedTo.eq(actor.owner_id))
        .order_by_asc(login::Column::Id)
        .all(db)
        .await?
        .into_iter()
        .filter(|u| match member_access(u).0 {
            crate::auth::BrandScope::Some(ids) => ids.contains(&brand_id),
            _ => true,
        })
        .collect();
    Ok(Page::from_vec(rows, page))
}

/// Brands (`None` = every brand of the account) and scopes of a member.
#[derive(Debug, Clone)]
pub struct MemberAccess {
    pub brand_ids: Option<Vec<i32>>,
    pub scopes: Vec<Scope>,
}

/// Validate access the actor wants to grant: brands they can see, scopes
/// they hold. Returns the stored JSON forms.
async fn grant<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    access: MemberAccess,
) -> AppResult<(Option<serde_json::Value>, serde_json::Value)> {
    use crate::auth::{BrandScope, ScopeSet};
    let scopes: ScopeSet = access.scopes.into_iter().collect();
    if !scopes.is_subset(actor.scopes) {
        return Err(AppError::validation(
            "scopes",
            "You can't grant scopes you don't have",
        ));
    }
    let brands = match access.brand_ids {
        None => {
            if matches!(actor.scope, BrandScope::Some(_)) {
                return Err(AppError::validation(
                    "brandIds",
                    "Choose the brands this member can access",
                ));
            }
            None
        }
        Some(mut ids) => {
            ids.sort_unstable();
            ids.dedup();
            if ids.is_empty() {
                return Err(AppError::validation(
                    "brandIds",
                    "Choose at least one brand",
                ));
            }
            for id in &ids {
                authz::brand(db, actor, *id).await?;
            }
            BrandScope::Some(ids).to_json()
        }
    };
    Ok((brands, scopes.to_json()))
}

pub struct TeamMemberInput {
    pub name: Option<String>,
    pub email: String,
    pub password: String,
    pub access: MemberAccess,
}

pub async fn create_team_member<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: TeamMemberInput,
) -> AppResult<login::Model> {
    actor.require(Scope::TeamWrite)?;
    let (brands, scopes) = grant(db, actor, input.access).await?;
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
        team_brand_ids: Set(brands),
        team_scopes: Set(Some(scopes)),
        cron: Set(Some(0)),
        auth_enabled: Set(Some(0)),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Change a member's name, brands and scopes. Their sessions pick the new
/// access up on the next request; their API keys stay narrowed by it.
pub async fn update_team_member<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    user_id: i32,
    name: Option<String>,
    access: MemberAccess,
) -> AppResult<login::Model> {
    actor.require(Scope::TeamWrite)?;
    let user = authz::sub_user(db, actor, user_id).await?;
    if !can_manage(actor, &user) {
        return Err(AppError::Forbidden);
    }
    let (brands, scopes) = grant(db, actor, access).await?;
    let mut a: login::ActiveModel = user.into();
    if let Some(n) = name {
        a.name = Set(Some(n.trim().to_string()).filter(|n| !n.is_empty()));
    }
    a.team_brand_ids = Set(brands);
    a.team_scopes = Set(Some(scopes));
    Ok(a.update(db).await?)
}

pub async fn delete_team_member<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    user_id: i32,
) -> AppResult<()> {
    actor.require(Scope::TeamWrite)?;
    let user = authz::sub_user(db, actor, user_id).await?;
    if !can_manage(actor, &user) {
        return Err(AppError::Forbidden);
    }
    sessions::revoke_all(db, user.id, None).await?;
    crate::services::api_keys::delete_for_user(db, user.id).await?;
    login::Entity::delete_by_id(user.id).exec(db).await?;
    Ok(())
}

#[cfg(test)]
mod team_tests {
    use super::*;
    use crate::auth::{BrandScope, ScopeSet};

    fn member(brands: Option<serde_json::Value>, scopes: &[Scope]) -> login::Model {
        login::Model {
            id: 5,
            tied_to: Some(1),
            team_brand_ids: brands,
            team_scopes: Some(scopes.iter().copied().collect::<ScopeSet>().to_json()),
            ..Default::default()
        }
    }

    fn admin(brands: BrandScope, scopes: &[Scope]) -> Actor {
        Actor {
            user_id: 2,
            owner_id: 1,
            kind: ActorKind::ApiKey,
            scope: brands,
            scopes: scopes.iter().copied().collect(),
            account_owner: false,
        }
    }

    #[test]
    fn managers_cannot_exceed_their_own_access() {
        let a = admin(
            BrandScope::Some(vec![1, 2]),
            &[Scope::TeamWrite, Scope::ListsRead],
        );
        assert!(can_manage(
            &a,
            &member(Some(serde_json::json!([1])), &[Scope::ListsRead])
        ));
        assert!(!can_manage(
            &a,
            &member(Some(serde_json::json!([3])), &[Scope::ListsRead])
        ));
        assert!(!can_manage(&a, &member(None, &[Scope::ListsRead])));
        assert!(!can_manage(
            &a,
            &member(Some(serde_json::json!([1])), &[Scope::ListsWrite])
        ));
        let owner = Actor::from_user(
            &login::Model {
                id: 1,
                ..Default::default()
            },
            ActorKind::ApiKey,
        );
        assert!(can_manage(&owner, &member(None, &[Scope::TeamWrite])));
    }
}

#[cfg(test)]
mod security_tests {
    use super::*;
    use crate::auth::{BrandScope, ScopeSet};
    use sea_orm::DatabaseConnection;

    fn owner(kind: ActorKind) -> Actor {
        Actor {
            user_id: 1,
            owner_id: 1,
            kind,
            scope: BrandScope::Owned,
            scopes: ScopeSet::all(),
            account_owner: true,
        }
    }

    /// Every account-security mutation refuses an API key before touching
    /// the database (even a full-scope owner key).
    #[tokio::test]
    async fn api_keys_cannot_change_account_security() {
        let db = DatabaseConnection::default();
        let key = owner(ActorKind::ApiKey);
        let forbidden = |r: AppResult<()>| assert!(matches!(r, Err(AppError::Forbidden)));
        forbidden(
            update_profile(
                &db,
                &key,
                ProfileInput {
                    email: "evil@example.com".into(),
                    ..Default::default()
                },
            )
            .await
            .map(drop),
        );
        forbidden(change_password(&db, &key, "a", "b").await);
        forbidden(begin_totp(&db, &key).await.map(drop));
        forbidden(confirm_totp(&db, &key, "000000").await.map(drop));
        forbidden(disable_totp(&db, &key, "000000").await.map(drop));
        forbidden(revoke_session(&db, &key, "x").await.map(drop));
        forbidden(revoke_other_sessions(&db, &key).await.map(drop));
        forbidden(
            update_ses_credentials(&db, &key, SesCredentials::default())
                .await
                .map(drop),
        );
        forbidden(owner(ActorKind::System).require_session());
    }

    /// Changing the login email needs the current password. Needs
    /// `MAILER_TEST_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_email_change_requires_current_password() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let n = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
        let email = format!("acct-{n}@example.com");
        let user = login::ActiveModel {
            username: Set(Some(email.clone())),
            password: Set(Some(hash_password("correct horse battery").unwrap())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let actor = Actor {
            user_id: user.id,
            ..owner(ActorKind::Session {
                session_id: "s".into(),
            })
        };
        let input = |email: &str, pw: Option<&str>| ProfileInput {
            name: Some("New name".into()),
            email: email.into(),
            current_password: pw.map(str::to_string),
            ..Default::default()
        };
        let field_err = |r: AppResult<login::Model>| match r {
            Err(AppError::Validation { field, .. }) => field,
            other => panic!("expected validation error, got {other:?}"),
        };
        let new_email = format!("acct-{n}-new@example.com");
        // Same email: no password needed.
        let u = update_profile(&db, &actor, input(&email, None))
            .await
            .unwrap();
        assert_eq!(u.name.as_deref(), Some("New name"));
        // New email: missing or wrong password is refused.
        assert_eq!(
            field_err(update_profile(&db, &actor, input(&new_email, None)).await),
            "currentPassword"
        );
        assert_eq!(
            field_err(update_profile(&db, &actor, input(&new_email, Some("nope"))).await),
            "currentPassword"
        );
        let u = update_profile(
            &db,
            &actor,
            input(&new_email, Some("correct horse battery")),
        )
        .await
        .unwrap();
        assert_eq!(u.username.as_deref(), Some(new_email.as_str()));
        login::Entity::delete_by_id(user.id)
            .exec(&db)
            .await
            .unwrap();
    }
}
