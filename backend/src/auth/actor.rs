//! The authenticated caller of an operation.

use super::scopes::{Scope, ScopeSet};
use crate::database::entities::{apps, login};
use crate::utils::errors::{AppError, AppResult};

/// How the caller authenticated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActorKind {
    /// Browser session; `session_id` is the hashed token (sessions.id).
    Session { session_id: String },
    /// `X-Api-Key` / `Authorization: Bearer` (GraphQL API clients and MCP).
    ApiKey,
    /// Internal jobs (scheduler, webhooks) — unrestricted.
    System,
}

/// Which brands the caller may touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrandScope {
    /// Every brand owned by `Actor::owner_id`.
    Owned,
    /// Only these brands (still owned by `Actor::owner_id`): team members
    /// and brand-limited API keys.
    Some(Vec<i32>),
    /// System actor: every brand in the install.
    All,
}

impl BrandScope {
    /// Brands allowed by both scopes.
    pub fn intersect(&self, other: &BrandScope) -> BrandScope {
        match (self, other) {
            (BrandScope::All, x) | (x, BrandScope::All) => x.clone(),
            (BrandScope::Owned, x) | (x, BrandScope::Owned) => x.clone(),
            (BrandScope::Some(a), BrandScope::Some(b)) => {
                BrandScope::Some(a.iter().copied().filter(|id| b.contains(id)).collect())
            }
        }
    }

    /// From a stored JSON array of brand ids (`None` = every owned brand).
    pub fn from_json(v: Option<&serde_json::Value>) -> BrandScope {
        match v.and_then(|v| v.as_array()) {
            None => BrandScope::Owned,
            Some(a) => BrandScope::Some(
                a.iter()
                    .filter_map(|x| x.as_i64().and_then(|i| i32::try_from(i).ok()))
                    .collect(),
            ),
        }
    }

    /// Stored form (`None` = every owned brand).
    pub fn to_json(&self) -> Option<serde_json::Value> {
        match self {
            BrandScope::Some(ids) => Some(serde_json::json!(ids)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Actor {
    /// The `login.id` of the caller (for an API key: the user who created it).
    pub user_id: i32,
    /// The account that owns the data: the main user's id (`tied_to` for
    /// team members, the caller's own id otherwise).
    pub owner_id: i32,
    pub kind: ActorKind,
    pub scope: BrandScope,
    /// What the caller may do inside those brands.
    pub scopes: ScopeSet,
    /// The caller is (or acts for) the account owner rather than a team
    /// member.
    pub account_owner: bool,
}

impl Actor {
    /// Internal, unrestricted actor for background jobs.
    pub fn system() -> Self {
        Self {
            user_id: 0,
            owner_id: 0,
            kind: ActorKind::System,
            scope: BrandScope::All,
            scopes: ScopeSet::all(),
            account_owner: true,
        }
    }

    /// Build the actor for an authenticated `login` row: account owners get
    /// every brand and scope; team members get their `team_brand_ids` and
    /// `team_scopes`.
    pub fn from_user(user: &login::Model, kind: ActorKind) -> Self {
        match user.tied_to {
            None => Self {
                user_id: user.id,
                owner_id: user.id,
                kind,
                scope: BrandScope::Owned,
                scopes: ScopeSet::all(),
                account_owner: true,
            },
            Some(main_id) => Self {
                user_id: user.id,
                owner_id: main_id,
                kind,
                scope: BrandScope::from_json(user.team_brand_ids.as_ref()),
                scopes: ScopeSet::from_json(user.team_scopes.as_ref()),
                account_owner: false,
            },
        }
    }

    /// Narrow this (creator's) actor to an API key's brands and scopes.
    pub fn narrowed(mut self, brands: &BrandScope, scopes: ScopeSet) -> Self {
        self.scope = self.scope.intersect(brands);
        self.scopes = self.scopes.intersect(scopes);
        self.kind = ActorKind::ApiKey;
        self
    }

    pub fn is_system(&self) -> bool {
        self.kind == ActorKind::System
    }

    /// The account owner with unrestricted brand access (account-level
    /// settings: SES credentials, the scheduler lock, brand creation).
    pub fn is_main_user(&self) -> bool {
        self.account_owner && !matches!(self.scope, BrandScope::Some(_))
    }

    /// Whether the caller holds `scope` (brand access is checked separately
    /// by `services::authz`).
    pub fn can(&self, scope: Scope) -> bool {
        self.scopes.contains(scope)
    }

    /// `Err(Forbidden)` unless the caller holds `scope`.
    pub fn require(&self, scope: Scope) -> AppResult<()> {
        if self.can(scope) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    /// `Err(Forbidden)` unless the caller holds every one of `scopes`.
    pub fn require_all(&self, scopes: &[Scope]) -> AppResult<()> {
        scopes.iter().try_for_each(|s| self.require(*s))
    }

    /// `Err(Forbidden)` unless the caller is a browser session. Credential
    /// and account-security changes (password, email, 2FA, sessions, API
    /// keys, SES credentials) never accept an API key: a leaked key must not
    /// be able to take the account over.
    pub fn require_session(&self) -> AppResult<()> {
        match self.kind {
            ActorKind::Session { .. } => Ok(()),
            _ => Err(AppError::Forbidden),
        }
    }

    /// Account-level operations (main user with all brands).
    pub fn require_main_user(&self) -> AppResult<()> {
        if self.is_main_user() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    /// Whether this actor may see the brand row `brand` (ownership only).
    pub fn owns_brand(&self, brand: &apps::Model) -> bool {
        match &self.scope {
            BrandScope::All => true,
            BrandScope::Some(ids) => {
                ids.contains(&brand.id) && brand.user_id == Some(self.owner_id)
            }
            BrandScope::Owned => brand.user_id == Some(self.owner_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brand(id: i32, owner: i32) -> apps::Model {
        apps::Model {
            id,
            user_id: Some(owner),
            ..Default::default()
        }
    }

    fn user(
        id: i32,
        tied_to: Option<i32>,
        brands: Option<serde_json::Value>,
        scopes: &[Scope],
    ) -> login::Model {
        login::Model {
            id,
            tied_to,
            team_brand_ids: brands,
            team_scopes: Some(scopes.iter().copied().collect::<ScopeSet>().to_json()),
            ..Default::default()
        }
    }

    #[test]
    fn owner_has_everything() {
        let a = Actor::from_user(&user(1, None, None, &[]), ActorKind::ApiKey);
        assert!(a.is_main_user());
        assert!(Scope::ALL.iter().all(|s| a.can(*s)));
        assert!(a.owns_brand(&brand(3, 1)));
        assert!(!a.owns_brand(&brand(3, 9)));
    }

    #[test]
    fn team_member_is_limited_to_brands_and_scopes() {
        let a = Actor::from_user(
            &user(
                2,
                Some(1),
                Some(serde_json::json!([7, 8])),
                &[Scope::CampaignsRead],
            ),
            ActorKind::ApiKey,
        );
        assert!(!a.is_main_user());
        assert!(a.require(Scope::CampaignsRead).is_ok());
        assert!(matches!(
            a.require(Scope::CampaignsWrite),
            Err(AppError::Forbidden)
        ));
        assert!(a.owns_brand(&brand(7, 1)) && a.owns_brand(&brand(8, 1)));
        assert!(!a.owns_brand(&brand(9, 1)));
        assert!(!a.owns_brand(&brand(7, 5)));
        // NULL brand list = every brand of the account.
        let all = Actor::from_user(&user(3, Some(1), None, &[]), ActorKind::ApiKey);
        assert!(all.owns_brand(&brand(9, 1)) && !all.is_main_user());
    }

    #[test]
    fn api_key_never_exceeds_its_creator() {
        let member = Actor::from_user(
            &user(
                2,
                Some(1),
                Some(serde_json::json!([7, 8])),
                &[Scope::ListsRead],
            ),
            ActorKind::Session {
                session_id: "s".into(),
            },
        );
        let key = member.narrowed(
            &BrandScope::Some(vec![8, 9]),
            [Scope::ListsRead, Scope::ListsWrite].into_iter().collect(),
        );
        assert_eq!(key.scope, BrandScope::Some(vec![8]));
        assert!(key.can(Scope::ListsRead) && !key.can(Scope::ListsWrite));
        assert_eq!(key.kind, ActorKind::ApiKey);
        let owner = Actor::from_user(&user(1, None, None, &[]), ActorKind::ApiKey)
            .narrowed(&BrandScope::Some(vec![4]), ScopeSet::all());
        assert!(!owner.is_main_user());
        assert!(owner.owns_brand(&brand(4, 1)) && !owner.owns_brand(&brand(5, 1)));
    }
}
