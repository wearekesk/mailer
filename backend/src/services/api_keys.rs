//! API keys: named, hashed, per-key brands and scopes, optional expiry.
//!
//! A key (`mlr_…`) is shown once, at creation; only its SHA-256 is stored.
//! It authenticates as the user who created it, narrowed to the key's
//! brands and scopes, so it can never exceed its creator's current access.
//! Keys are managed from a browser session only (a key cannot mint keys).

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder,
};
use sha2::{Digest, Sha256};

use crate::auth::{Actor, ActorKind, BrandScope, Scope, ScopeSet};
use crate::database::entities::{api_keys, login};
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

pub const KEY_PREFIX: &str = "mlr_";
/// `last_used_at` is written at most this often per key.
pub const TOUCH_EVERY_SECS: i64 = 60;
const MAX_NAME: usize = 100;

/// A fresh raw key.
pub fn generate() -> String {
    format!(
        "{KEY_PREFIX}{}",
        crate::utils::crypto::random_alphanumeric(40)
    )
}

/// Hex SHA-256 of a raw key.
pub fn hash_key(key: &str) -> String {
    hex::encode(Sha256::digest(key.as_bytes()))
}

/// Usable now: not revoked and not expired.
pub fn is_active(k: &api_keys::Model, now: i64) -> bool {
    k.revoked_at.is_none() && k.expires_at.is_none_or(|e| e > now)
}

/// Whether to record a use at `now`.
pub fn should_touch(last_used_at: Option<i64>, now: i64) -> bool {
    last_used_at.is_none_or(|t| now - t >= TOUCH_EVERY_SECS)
}

/// The actor for a raw key, or `None` when it is unknown, revoked, expired
/// or its creator is gone.
pub async fn actor_for_key<C: ConnectionTrait>(db: &C, raw: &str) -> AppResult<Option<Actor>> {
    let raw = raw.trim();
    if raw.len() < 20 {
        return Ok(None);
    }
    let Some(key) = api_keys::Entity::find()
        .filter(api_keys::Column::KeyHash.eq(hash_key(raw)))
        .one(db)
        .await?
    else {
        return Ok(None);
    };
    let now = chrono::Utc::now().timestamp();
    if !is_active(&key, now) {
        return Ok(None);
    }
    let Some(user) = login::Entity::find_by_id(key.created_by).one(db).await? else {
        return Ok(None);
    };
    if user.tied_to.unwrap_or(user.id) != key.owner_user_id {
        return Ok(None);
    }
    if should_touch(key.last_used_at, now) {
        api_keys::Entity::update_many()
            .col_expr(
                api_keys::Column::LastUsedAt,
                sea_orm::sea_query::Expr::value(now),
            )
            .filter(api_keys::Column::Id.eq(key.id))
            .exec(db)
            .await?;
    }
    Ok(Some(Actor::from_user(&user, ActorKind::ApiKey).narrowed(
        &BrandScope::from_json(key.brand_ids.as_ref()),
        ScopeSet::from_json(Some(&key.scopes)),
    )))
}

// ── Management ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct KeyInput {
    pub name: String,
    /// `None` = every brand the creator can access.
    pub brand_ids: Option<Vec<i32>>,
    pub scopes: Vec<Scope>,
    /// Unix seconds; `None` = never.
    pub expires_at: Option<i64>,
}

/// Validate `input` against the caller's own access.
async fn validated<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: KeyInput,
) -> AppResult<(String, Option<serde_json::Value>, ScopeSet, Option<i64>)> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::validation("name", "Name is required"));
    }
    if name.chars().count() > MAX_NAME {
        return Err(AppError::validation(
            "name",
            format!("Must be at most {MAX_NAME} characters"),
        ));
    }
    let scopes: ScopeSet = input.scopes.into_iter().collect();
    if scopes.is_empty() {
        return Err(AppError::validation("scopes", "Choose at least one scope"));
    }
    if !scopes.is_subset(actor.scopes) {
        return Err(AppError::validation(
            "scopes",
            "A key can't have scopes you don't have",
        ));
    }
    let brands = match input.brand_ids {
        None => None,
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
    let now = chrono::Utc::now().timestamp();
    if input.expires_at.is_some_and(|e| e <= now) {
        return Err(AppError::validation("expiresAt", "Must be in the future"));
    }
    Ok((name, brands, scopes, input.expires_at))
}

/// Keys the caller manages: the account owner sees every key of the
/// account, a team member their own.
fn visible(actor: &Actor) -> sea_orm::Select<api_keys::Entity> {
    let q = api_keys::Entity::find().filter(api_keys::Column::OwnerUserId.eq(actor.owner_id));
    if actor.account_owner {
        q
    } else {
        q.filter(api_keys::Column::CreatedBy.eq(actor.user_id))
    }
}

async fn load<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<api_keys::Model> {
    visible(actor)
        .filter(api_keys::Column::Id.eq(id))
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found("API key"))
}

pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    page: PageRequest,
) -> AppResult<Page<api_keys::Model>> {
    actor.require_session()?;
    pagination::fetch(db, visible(actor).order_by_desc(api_keys::Column::Id), page).await
}

/// Create a key; returns the raw key (shown once) and the stored row.
pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: KeyInput,
) -> AppResult<(String, api_keys::Model)> {
    actor.require_session()?;
    let (name, brands, scopes, expires_at) = validated(db, actor, input).await?;
    let raw = generate();
    let row = api_keys::ActiveModel {
        owner_user_id: Set(actor.owner_id),
        created_by: Set(actor.user_id),
        name: Set(name),
        key_prefix: Set(raw.chars().take(8).collect()),
        key_hash: Set(hash_key(&raw)),
        brand_ids: Set(brands),
        scopes: Set(scopes.to_json()),
        expires_at: Set(expires_at),
        created_at: Set(chrono::Utc::now().timestamp()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok((raw, row))
}

pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    input: KeyInput,
) -> AppResult<api_keys::Model> {
    actor.require_session()?;
    let row = load(db, actor, id).await?;
    if row.revoked_at.is_some() {
        return Err(AppError::Conflict("The key was revoked".into()));
    }
    let (name, brands, scopes, expires_at) = validated(db, actor, input).await?;
    let mut a: api_keys::ActiveModel = row.into();
    a.name = Set(name);
    a.brand_ids = Set(brands);
    a.scopes = Set(scopes.to_json());
    a.expires_at = Set(expires_at);
    Ok(a.update(db).await?)
}

/// Revoke a key (idempotent).
pub async fn revoke<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<api_keys::Model> {
    actor.require_session()?;
    let row = load(db, actor, id).await?;
    if row.revoked_at.is_some() {
        return Ok(row);
    }
    let mut a: api_keys::ActiveModel = row.into();
    a.revoked_at = Set(Some(chrono::Utc::now().timestamp()));
    Ok(a.update(db).await?)
}

/// Delete every key a user created (when the user is removed).
pub(crate) async fn delete_for_user<C: ConnectionTrait>(db: &C, user_id: i32) -> AppResult<()> {
    api_keys::Entity::delete_many()
        .filter(api_keys::Column::CreatedBy.eq(user_id))
        .exec(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(revoked: Option<i64>, expires: Option<i64>) -> api_keys::Model {
        api_keys::Model {
            id: 1,
            owner_user_id: 1,
            created_by: 1,
            name: "k".into(),
            key_prefix: "mlr_abcd".into(),
            key_hash: String::new(),
            brand_ids: None,
            scopes: serde_json::json!([]),
            expires_at: expires,
            last_used_at: None,
            created_at: 0,
            revoked_at: revoked,
        }
    }

    #[test]
    fn generated_keys_and_hashes() {
        let k = generate();
        assert!(k.starts_with("mlr_") && k.len() == 44);
        assert_ne!(k, generate());
        let h = hash_key(&k);
        assert_eq!(h.len(), 64);
        assert_eq!(h, hash_key(&k));
        assert_ne!(h, hash_key("mlr_other"));
        assert_eq!(
            hash_key("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn expiry_and_revocation() {
        assert!(is_active(&key(None, None), 100));
        assert!(is_active(&key(None, Some(101)), 100));
        assert!(!is_active(&key(None, Some(100)), 100));
        assert!(!is_active(&key(Some(50), None), 100));
    }

    /// Migration + keys + scopes end to end. Needs an EMPTY database in
    /// `MAILER_TEST_EMPTY_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_migration_keys_and_scopes() {
        use crate::auth::Actor;
        use crate::database::migrations::Migrator;
        use crate::services::{brands, campaigns, lists};
        use sea_orm::sea_query::{Alias, Query};
        use sea_orm_migration::MigratorTrait;

        let Ok(url) = std::env::var("MAILER_TEST_EMPTY_DATABASE_URL") else {
            eprintln!("MAILER_TEST_EMPTY_DATABASE_URL unset; skipping");
            return;
        };
        let db = sea_orm::Database::connect(&url).await.unwrap();
        // Everything before the permissions migration.
        let before = Migrator::migrations()
            .iter()
            .position(|m| m.name() == "m20261209_000060_permissions")
            .unwrap() as u32;
        Migrator::up(&db, Some(before)).await.unwrap();

        // Pre-permissions data: two brands (one "campaigns only"), an owner
        // and a team member, both with legacy API keys.
        let ins = |table: &str, cols: &[&str], vals: Vec<sea_orm::sea_query::SimpleExpr>| {
            Query::insert()
                .into_table(Alias::new(table))
                .columns(cols.iter().map(|c| Alias::new(*c)))
                .values_panic(vals)
                .returning_col(Alias::new("id"))
                .to_owned()
        };
        let id_of = |r: Option<sea_orm::QueryResult>| r.unwrap().try_get::<i32>("", "id").unwrap();
        let owner = id_of(
            db.query_one(&ins(
                "login",
                &["username", "api_key"],
                vec![
                    "owner@example.com".into(),
                    "legacyownerkey000000000000".into(),
                ],
            ))
            .await
            .unwrap(),
        );
        let b1 = id_of(
            db.query_one(&ins(
                "apps",
                &["user_id", "app_name", "campaigns_only"],
                vec![owner.into(), "B1".into(), 1i16.into()],
            ))
            .await
            .unwrap(),
        );
        let b2 = id_of(
            db.query_one(&ins(
                "apps",
                &["user_id", "app_name"],
                vec![owner.into(), "B2".into()],
            ))
            .await
            .unwrap(),
        );
        let member = id_of(
            db.query_one(&ins(
                "login",
                &["username", "tied_to", "app", "api_key"],
                vec![
                    "member@example.com".into(),
                    owner.into(),
                    b1.into(),
                    "legacymemberkey00000000000".into(),
                ],
            ))
            .await
            .unwrap(),
        );

        Migrator::up(&db, None).await.unwrap();

        // Flags → scopes, pin → brand list.
        let m = login::Entity::find_by_id(member)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(m.team_brand_ids, Some(serde_json::json!([b1])));
        assert_eq!(
            ScopeSet::from_json(m.team_scopes.as_ref()),
            ScopeSet::from_legacy_restriction(true, false, false)
        );

        // Legacy keys still work, narrowed to their user.
        let o = actor_for_key(&db, "legacyownerkey000000000000")
            .await
            .unwrap()
            .unwrap();
        assert!(o.is_main_user() && o.can(Scope::TeamWrite));
        let mk = actor_for_key(&db, "legacymemberkey00000000000")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(mk.scope, BrandScope::Some(vec![b1]));
        assert!(mk.can(Scope::CampaignsWrite) && !mk.can(Scope::ListsRead));
        let stored = api_keys::Entity::find()
            .filter(api_keys::Column::CreatedBy.eq(member))
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.key_prefix, "legacyme");
        assert!(stored.last_used_at.is_some());

        // Team member: in-scope brand + scope OK; missing scope FORBIDDEN;
        // other brand NOT_FOUND.
        let p = PageRequest::all();
        campaigns::list(&db, &mk, b1, None, None, p).await.unwrap();
        assert!(matches!(
            lists::list_for_brand(&db, &mk, b1, true, None, p).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            campaigns::list(&db, &mk, b2, None, None, p).await,
            Err(AppError::NotFound(_))
        ));
        let visible: Vec<i32> = brands::list(&db, &mk, None, p)
            .await
            .unwrap()
            .items
            .into_iter()
            .map(|b| b.id)
            .collect();
        assert_eq!(visible, vec![b1]);

        // New keys: session only, within the creator's access.
        let owner_row = login::Entity::find_by_id(owner)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        let session = Actor::from_user(
            &owner_row,
            ActorKind::Session {
                session_id: "s".into(),
            },
        );
        let input = |brands: Option<Vec<i32>>, scopes: Vec<Scope>| KeyInput {
            name: "CI".into(),
            brand_ids: brands,
            scopes,
            expires_at: None,
        };
        assert!(matches!(
            create(&db, &o, input(None, vec![Scope::ListsRead])).await,
            Err(AppError::Forbidden)
        ));
        let (raw, row) = create(&db, &session, input(Some(vec![b2]), vec![Scope::ListsRead]))
            .await
            .unwrap();
        assert!(raw.starts_with("mlr_"));
        assert_eq!(row.key_hash, hash_key(&raw));
        let k = actor_for_key(&db, &raw).await.unwrap().unwrap();
        assert_eq!(k.scope, BrandScope::Some(vec![b2]));
        lists::list_for_brand(&db, &k, b2, true, None, p)
            .await
            .unwrap();
        assert!(matches!(
            lists::create(&db, &k, b2, "Nope", None).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            lists::list_for_brand(&db, &k, b1, true, None, p).await,
            Err(AppError::NotFound(_))
        ));
        let member_session = Actor::from_user(
            &m,
            ActorKind::Session {
                session_id: "m".into(),
            },
        );
        assert!(matches!(
            create(&db, &member_session, input(None, vec![Scope::ListsRead])).await,
            Err(AppError::Validation { .. })
        ));
        assert!(matches!(
            create(
                &db,
                &member_session,
                input(Some(vec![b2]), vec![Scope::CampaignsRead])
            )
            .await,
            Err(AppError::NotFound(_))
        ));

        // Expiry and revocation.
        let mut a: api_keys::ActiveModel = row.clone().into();
        a.expires_at = Set(Some(chrono::Utc::now().timestamp() - 1));
        a.update(&db).await.unwrap();
        assert!(actor_for_key(&db, &raw).await.unwrap().is_none());
        let mut a: api_keys::ActiveModel = row.clone().into();
        a.expires_at = Set(None);
        a.update(&db).await.unwrap();
        assert!(actor_for_key(&db, &raw).await.unwrap().is_some());
        revoke(&db, &session, row.id).await.unwrap();
        assert!(actor_for_key(&db, &raw).await.unwrap().is_none());
        assert!(
            actor_for_key(&db, "mlr_unknown000000000000000")
                .await
                .unwrap()
                .is_none()
        );
        // A member can't see or revoke the owner's key.
        assert!(matches!(
            revoke(&db, &member_session, row.id).await,
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn last_used_is_throttled() {
        assert!(should_touch(None, 100));
        assert!(!should_touch(Some(50), 100));
        assert!(should_touch(Some(40), 100));
    }
}
