//! Permissions: the `Scope` enum, API keys (`Me.apiKeys`, `createApiKey`,
//! `updateApiKey`, `revokeApiKey`) and team-member access types.

use async_graphql::{Context, Enum, InputObject, Object, Result, SimpleObject};

use super::brands::Brand;
use super::context::{actor, db};
use crate::auth::{self, BrandScope, ScopeSet};
use crate::database::entities::api_keys;
use crate::services::{api_keys as svc, authz};
use crate::utils::opaque_id::{ApiKey as ApiKeyTag, Brand as BrandTag, OpaqueId, User as UserTag};

macro_rules! scope_enum {
    ($($v:ident),* $(,)?) => {
        /// A permission: an area with read or write access, or
        /// `CAMPAIGNS_SEND` (send / schedule / stop campaigns). Account
        /// owners hold every scope.
        #[derive(Enum, Copy, Clone, Eq, PartialEq)]
        pub enum Scope { $($v),* }

        impl From<auth::Scope> for Scope {
            fn from(s: auth::Scope) -> Self {
                match s { $(auth::Scope::$v => Scope::$v),* }
            }
        }

        impl From<Scope> for auth::Scope {
            fn from(s: Scope) -> Self {
                match s { $(Scope::$v => auth::Scope::$v),* }
            }
        }
    };
}

scope_enum!(
    BrandsRead,
    BrandsWrite,
    ListsRead,
    ListsWrite,
    SubscribersRead,
    SubscribersWrite,
    SegmentsRead,
    SegmentsWrite,
    CampaignsRead,
    CampaignsWrite,
    CampaignsSend,
    TemplatesRead,
    TemplatesWrite,
    AutorespondersRead,
    AutorespondersWrite,
    RulesRead,
    RulesWrite,
    DeliverabilityRead,
    DeliverabilityWrite,
    ReportsRead,
    ReportsWrite,
    TeamRead,
    TeamWrite,
    MediaRead,
    MediaWrite,
    FormsRead,
    FormsWrite,
);

pub fn scopes_out(set: ScopeSet) -> Vec<Scope> {
    set.iter().map(Into::into).collect()
}

pub fn scopes_in(v: Vec<Scope>) -> Vec<auth::Scope> {
    v.into_iter().map(Into::into).collect()
}

/// Brand ids of a scope (`None` = every brand of the account).
pub fn brand_ids_out(scope: &BrandScope) -> Option<Vec<OpaqueId<BrandTag>>> {
    match scope {
        BrandScope::Some(ids) => Some(ids.iter().map(|id| OpaqueId::new(*id)).collect()),
        _ => None,
    }
}

/// Brands of a brand list the caller can see (others are omitted).
pub async fn visible_brands(ctx: &Context<'_>, scope: &BrandScope) -> Result<Option<Vec<Brand>>> {
    let BrandScope::Some(ids) = scope else {
        return Ok(None);
    };
    let (db, actor) = (db(ctx), actor(ctx)?);
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Ok(b) = authz::brand(db, actor, *id).await {
            out.push(Brand(b));
        }
    }
    Ok(Some(out))
}

// ── API keys ────────────────────────────────────────────────────────────────

/// A named API key. The key itself is only returned once, by `createApiKey`.
pub struct ApiKey(pub api_keys::Model);

fn ts(t: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(t, 0).unwrap_or_default()
}

#[Object]
impl ApiKey {
    async fn id(&self) -> OpaqueId<ApiKeyTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        &self.0.name
    }

    /// First 8 characters of the key (`mlr_xxxx`), for recognising it.
    async fn prefix(&self) -> &str {
        &self.0.key_prefix
    }

    /// The user the key acts as; it never exceeds their own access.
    async fn created_by(&self) -> OpaqueId<UserTag> {
        OpaqueId::new(self.0.created_by)
    }

    /// Null = every brand the creator can access.
    async fn brand_ids(&self) -> Option<Vec<OpaqueId<BrandTag>>> {
        brand_ids_out(&BrandScope::from_json(self.0.brand_ids.as_ref()))
    }

    /// Null = every brand the creator can access.
    async fn brands(&self, ctx: &Context<'_>) -> Result<Option<Vec<Brand>>> {
        visible_brands(ctx, &BrandScope::from_json(self.0.brand_ids.as_ref())).await
    }

    async fn scopes(&self) -> Vec<Scope> {
        scopes_out(ScopeSet::from_json(Some(&self.0.scopes)))
    }

    async fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        ts(self.0.created_at)
    }

    async fn expires_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.0.expires_at.map(ts)
    }

    /// Updated at most once a minute.
    async fn last_used_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.0.last_used_at.map(ts)
    }

    async fn revoked_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.0.revoked_at.map(ts)
    }

    /// Not revoked and not expired.
    async fn active(&self) -> bool {
        svc::is_active(&self.0, chrono::Utc::now().timestamp())
    }
}

#[derive(InputObject)]
pub struct ApiKeyInput {
    pub name: String,
    /// Null = every brand you can access (now and later).
    pub brand_ids: Option<Vec<OpaqueId<BrandTag>>>,
    /// At least one; only scopes you hold yourself.
    pub scopes: Vec<Scope>,
    /// Null = never expires.
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl From<ApiKeyInput> for svc::KeyInput {
    fn from(i: ApiKeyInput) -> Self {
        Self {
            name: i.name,
            brand_ids: i
                .brand_ids
                .map(|v| v.into_iter().map(|b| b.raw()).collect()),
            scopes: scopes_in(i.scopes),
            expires_at: i.expires_at.map(|t| t.timestamp()),
        }
    }
}

/// Result of `createApiKey`.
#[derive(SimpleObject)]
pub struct CreatedApiKey {
    /// The raw key (`mlr_…`). Shown only now; store it safely.
    pub key: String,
    pub api_key: ApiKey,
}

#[derive(Default)]
pub struct PermissionsMutation;

#[Object]
impl PermissionsMutation {
    /// Create an API key (browser session only).
    async fn create_api_key(&self, ctx: &Context<'_>, input: ApiKeyInput) -> Result<CreatedApiKey> {
        let (key, row) = svc::create(db(ctx), actor(ctx)?, input.into()).await?;
        Ok(CreatedApiKey {
            key,
            api_key: ApiKey(row),
        })
    }

    /// Change a key's name, brands, scopes or expiry (browser session only).
    async fn update_api_key(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<ApiKeyTag>,
        input: ApiKeyInput,
    ) -> Result<ApiKey> {
        Ok(ApiKey(
            svc::update(db(ctx), actor(ctx)?, id.raw(), input.into()).await?,
        ))
    }

    /// Revoke a key; it stops working immediately (browser session only).
    async fn revoke_api_key(&self, ctx: &Context<'_>, id: OpaqueId<ApiKeyTag>) -> Result<ApiKey> {
        Ok(ApiKey(svc::revoke(db(ctx), actor(ctx)?, id.raw()).await?))
    }
}
