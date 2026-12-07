//! Content version history for the Templatical `versionHistory` provider:
//! `versions` on `Campaign` / `Template` / `AutoresponderEmail`,
//! `contentVersion(id)`, `createContentVersion` and `restoreContentVersion`.
//! (The provider contract has no delete.)

use async_graphql::{Context, Enum, InputObject, Json, Object, Result};

use super::connection::{Args, Conn, paginate};
use super::context::{actor, db};
use crate::services::content_versions::{self as svc, Owner, OwnerKind, VersionView};
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{
    AresEmail, Campaign, ContentVersion as ContentVersionTag, OpaqueId, Template, User,
};

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ContentOwnerKind {
    Campaign,
    Template,
    AresEmail,
}

impl From<OwnerKind> for ContentOwnerKind {
    fn from(k: OwnerKind) -> Self {
        match k {
            OwnerKind::Campaign => Self::Campaign,
            OwnerKind::Template => Self::Template,
            OwnerKind::AresEmail => Self::AresEmail,
        }
    }
}

/// Who recorded a version (Templatical `TemplateVersion.author`).
pub struct ContentVersionAuthor {
    id: i32,
    name: Option<String>,
}

#[Object]
impl ContentVersionAuthor {
    async fn id(&self) -> OpaqueId<User> {
        OpaqueId::new(self.id)
    }

    async fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// A stored state of email content (Templatical `TemplateVersion`).
pub struct ContentVersion(pub VersionView);

#[Object]
impl ContentVersion {
    async fn id(&self) -> OpaqueId<ContentVersionTag> {
        OpaqueId::new(self.0.version.id)
    }

    async fn owner_kind(&self) -> ContentOwnerKind {
        self.0.owner_kind().into()
    }

    async fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::from_timestamp(self.0.version.created_at, 0).unwrap_or_default()
    }

    /// Recorded by a content save (`true`) rather than asked for.
    async fn is_automatic(&self) -> bool {
        self.0.version.is_automatic
    }

    async fn label(&self) -> Option<&str> {
        self.0.version.label.as_deref()
    }

    async fn author(&self) -> Option<ContentVersionAuthor> {
        self.0.version.created_by.map(|id| ContentVersionAuthor {
            id,
            name: self.0.author_name.clone(),
        })
    }

    /// Templatical `TemplateContent` (null for legacy HTML-only content).
    async fn content(&self) -> Option<Json<serde_json::Value>> {
        self.0.version.template_json.clone().map(Json)
    }

    async fn html(&self) -> Option<&str> {
        self.0.version.html.as_deref()
    }

    async fn plain_text(&self) -> Option<&str> {
        self.0.version.plain_text.as_deref()
    }

    /// Body format at the time (`BOTH` for versions from before formats).
    async fn format(&self) -> crate::graphql::common::EmailFormat {
        self.0.version.body_format.unwrap_or_default().into()
    }

    /// Subject at the time (campaigns and autoresponder emails).
    async fn subject(&self) -> Option<&str> {
        self.0.version.subject.as_deref()
    }
}

/// Resolver for the `versions` connection of an owner, newest first.
pub async fn versions(ctx: &Context<'_>, owner: Owner, args: Args) -> Result<Conn<ContentVersion>> {
    let (db, actor) = (db(ctx), actor(ctx)?);
    paginate(args, |page| async move {
        Ok(svc::list(db, actor, owner, page).await?.map(ContentVersion))
    })
    .await
}

/// Exactly one owner id.
#[derive(InputObject)]
pub struct CreateContentVersionInput {
    pub campaign_id: Option<OpaqueId<Campaign>>,
    pub template_id: Option<OpaqueId<Template>>,
    pub ares_email_id: Option<OpaqueId<AresEmail>>,
    /// Name of the checkpoint (≤ 200 characters).
    pub label: Option<String>,
}

impl CreateContentVersionInput {
    fn owner(&self) -> Result<Owner, AppError> {
        match (self.campaign_id, self.template_id, self.ares_email_id) {
            (Some(c), None, None) => Ok(Owner::campaign(c.raw())),
            (None, Some(t), None) => Ok(Owner::template(t.raw())),
            (None, None, Some(e)) => Ok(Owner::ares_email(e.raw())),
            _ => Err(AppError::validation(
                "owner",
                "Give exactly one of campaignId, templateId, aresEmailId",
            )),
        }
    }
}

#[derive(Default)]
pub struct ContentVersionsQuery;

#[Object]
impl ContentVersionsQuery {
    /// One version (Templatical `versionHistory.get`); null when it doesn't
    /// exist or isn't the caller's.
    async fn content_version(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<ContentVersionTag>,
    ) -> Result<Option<ContentVersion>> {
        match svc::get(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(v) => Ok(Some(ContentVersion(v))),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[derive(Default)]
pub struct ContentVersionsMutation;

#[Object]
impl ContentVersionsMutation {
    /// Named checkpoint of the owner's saved content (Templatical
    /// `versionHistory.create`). Save first: the stored content is versioned.
    async fn create_content_version(
        &self,
        ctx: &Context<'_>,
        input: CreateContentVersionInput,
    ) -> Result<ContentVersion> {
        let owner = input.owner()?;
        Ok(ContentVersion(
            svc::create(db(ctx), actor(ctx)?, owner, input.label).await?,
        ))
    }

    /// Write a version back as the owner's current content and record it as
    /// a new version, which is returned (Templatical
    /// `versionHistory.restore`).
    async fn restore_content_version(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<ContentVersionTag>,
    ) -> Result<ContentVersion> {
        Ok(ContentVersion(
            svc::restore(db(ctx), actor(ctx)?, id.raw()).await?,
        ))
    }
}
