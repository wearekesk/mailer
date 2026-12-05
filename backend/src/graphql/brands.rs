//! Brand type (other domains attach their brand-scoped collections here).

use async_graphql::{Context, Object, Result};

use super::connection::{Args, Conn, paginate};
use super::context::{actor, db};
use super::templates::Template;
use crate::database::entities::apps;
use crate::services::templates as templates_svc;
use crate::utils::opaque_id::{Brand as BrandTag, OpaqueId};

pub struct Brand(pub apps::Model);

#[Object]
impl Brand {
    async fn id(&self) -> OpaqueId<BrandTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        self.0.app_name.as_deref().unwrap_or_default()
    }

    async fn from_name(&self) -> Option<&str> {
        self.0.from_name.as_deref()
    }

    async fn from_email(&self) -> Option<&str> {
        self.0.from_email.as_deref()
    }

    async fn reply_to(&self) -> Option<&str> {
        self.0.reply_to.as_deref()
    }

    async fn templates(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<Template>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(
                    templates_svc::list(db, actor, brand_id, search.as_deref(), page)
                        .await?
                        .map(Template),
                )
            }
        })
        .await
    }

    // ── be-platform: rules & deliverability ─────────────────────────────────

    async fn rules(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<super::rules::Rule>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(crate::services::rules::list(db, actor, brand_id, page)
                .await?
                .map(super::rules::Rule))
        })
        .await
    }

    async fn suppressions(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<super::deliverability::Suppression>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(crate::services::deliverability::list_suppressions(
                    db,
                    actor,
                    brand_id,
                    search.as_deref(),
                    page,
                )
                .await?
                .map(super::deliverability::Suppression))
            }
        })
        .await
    }

    async fn blocked_domains(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<super::deliverability::BlockedDomain>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(crate::services::deliverability::list_blocked_domains(
                    db,
                    actor,
                    brand_id,
                    search.as_deref(),
                    page,
                )
                .await?
                .map(super::deliverability::BlockedDomain))
            }
        })
        .await
    }
    // ── end be-platform ─────────────────────────────────────────────────────
}
