//! The authenticated caller of an operation.

use sea_orm::{ConnectionTrait, EntityTrait};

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
    /// Sub-users are pinned to a single brand (`login.app`).
    Only(i32),
    /// System actor: every brand in the install.
    All,
}

/// Sub-user UI/API restriction configured on the brand
/// (`apps.campaigns_only` / `templates_only` / `lists_only`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restriction {
    None,
    CampaignsOnly,
    TemplatesOnly,
    ListsOnly,
}

impl Restriction {
    pub fn from_brand(brand: &apps::Model) -> Self {
        if brand.campaigns_only.unwrap_or(0) == 1 {
            Self::CampaignsOnly
        } else if brand.templates_only.unwrap_or(0) == 1 {
            Self::TemplatesOnly
        } else if brand.lists_only.unwrap_or(0) == 1 {
            Self::ListsOnly
        } else {
            Self::None
        }
    }
}

/// Functional areas used for sub-user restrictions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    /// Campaigns and their reports.
    Campaigns,
    Templates,
    /// Lists, subscribers, segments, autoresponders, imports, housekeeping.
    Lists,
    /// Automation rules.
    Rules,
    /// Suppression list and blocked domains.
    Deliverability,
    /// Brand settings, SMTP/SES, logo, team — main users only.
    BrandAdmin,
}

#[derive(Debug, Clone)]
pub struct Actor {
    /// The `login.id` of the caller.
    pub user_id: i32,
    /// The account that owns the data: the main user's id (`tied_to` for
    /// sub-users, the caller's own id otherwise).
    pub owner_id: i32,
    pub kind: ActorKind,
    pub scope: BrandScope,
    /// Only meaningful for sub-users (`BrandScope::Only`).
    pub restriction: Restriction,
}

impl Actor {
    /// Internal, unrestricted actor for background jobs.
    pub fn system() -> Self {
        Self {
            user_id: 0,
            owner_id: 0,
            kind: ActorKind::System,
            scope: BrandScope::All,
            restriction: Restriction::None,
        }
    }

    /// Build the actor for an authenticated `login` row.
    pub async fn from_user<C: ConnectionTrait>(
        db: &C,
        user: &login::Model,
        kind: ActorKind,
    ) -> AppResult<Self> {
        match user.tied_to {
            None => Ok(Self {
                user_id: user.id,
                owner_id: user.id,
                kind,
                scope: BrandScope::Owned,
                restriction: Restriction::None,
            }),
            Some(main_id) => {
                let brand_id = user.app.ok_or(AppError::Unauthorized)?;
                let brand = apps::Entity::find_by_id(brand_id)
                    .one(db)
                    .await?
                    .ok_or(AppError::Unauthorized)?;
                Ok(Self {
                    user_id: user.id,
                    owner_id: main_id,
                    kind,
                    scope: BrandScope::Only(brand_id),
                    restriction: Restriction::from_brand(&brand),
                })
            }
        }
    }

    pub fn is_system(&self) -> bool {
        self.kind == ActorKind::System
    }

    /// Main (non sub-) user or system.
    pub fn is_main_user(&self) -> bool {
        !matches!(self.scope, BrandScope::Only(_))
    }

    /// Whether the caller may use `area` at all (brand ownership is checked
    /// separately by `services::authz`).
    pub fn can(&self, area: Area) -> bool {
        if self.is_main_user() {
            return true;
        }
        if area == Area::BrandAdmin {
            return false;
        }
        match self.restriction {
            Restriction::None => true,
            Restriction::CampaignsOnly => area == Area::Campaigns,
            Restriction::TemplatesOnly => area == Area::Templates,
            Restriction::ListsOnly => area == Area::Lists,
        }
    }

    /// `Err(Forbidden)` unless [`Actor::can`] allows `area`.
    pub fn require(&self, area: Area) -> AppResult<()> {
        if self.can(area) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    /// Whether this actor may see the brand row `brand` (ownership only).
    pub fn owns_brand(&self, brand: &apps::Model) -> bool {
        match self.scope {
            BrandScope::All => true,
            BrandScope::Only(id) => brand.id == id && brand.user_id == Some(self.owner_id),
            BrandScope::Owned => brand.user_id == Some(self.owner_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(restriction: Restriction) -> Actor {
        Actor {
            user_id: 2,
            owner_id: 1,
            kind: ActorKind::ApiKey,
            scope: BrandScope::Only(7),
            restriction,
        }
    }

    fn brand(id: i32, owner: i32) -> apps::Model {
        apps::Model {
            id,
            user_id: Some(owner),
            ..Default::default()
        }
    }

    #[test]
    fn main_user_can_everything() {
        let a = Actor {
            user_id: 1,
            owner_id: 1,
            kind: ActorKind::ApiKey,
            scope: BrandScope::Owned,
            restriction: Restriction::None,
        };
        assert!(a.can(Area::BrandAdmin));
        assert!(a.owns_brand(&brand(3, 1)));
        assert!(!a.owns_brand(&brand(3, 9)));
    }

    #[test]
    fn sub_user_is_pinned_and_restricted() {
        let a = sub(Restriction::CampaignsOnly);
        assert!(a.can(Area::Campaigns));
        assert!(!a.can(Area::Lists));
        assert!(!a.can(Area::BrandAdmin));
        assert!(a.owns_brand(&brand(7, 1)));
        assert!(!a.owns_brand(&brand(8, 1)));
        assert!(!a.owns_brand(&brand(7, 5)));
        assert!(sub(Restriction::None).can(Area::Rules));
    }
}
