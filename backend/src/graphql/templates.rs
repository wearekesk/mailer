//! Templates: type, queries and mutations.

use async_graphql::{Context, InputObject, Json, Object, Result};

use super::brands::Brand;
use super::context::{actor, db};
use crate::database::entities::template;
use crate::services::{authz, templates as svc};
use crate::utils::opaque_id::{OpaqueId, Template as TemplateTag};

pub struct Template(pub template::Model);

#[Object]
impl Template {
    async fn id(&self) -> OpaqueId<TemplateTag> {
        OpaqueId::new(self.0.id)
    }

    async fn brand(&self, ctx: &Context<'_>) -> Result<Brand> {
        let b = authz::brand(db(ctx), actor(ctx)?, self.0.app.unwrap_or_default()).await?;
        Ok(Brand(b))
    }

    async fn name(&self) -> &str {
        self.0.template_name.as_deref().unwrap_or_default()
    }

    async fn html(&self) -> Option<&str> {
        self.0.html_text.as_deref()
    }

    /// Which body parts are sent.
    async fn format(&self) -> crate::graphql::common::EmailFormat {
        self.0.body_format.into()
    }

    async fn plain_text(&self) -> Option<&str> {
        self.0.plain_text.as_deref()
    }

    async fn template_json(&self) -> Option<Json<serde_json::Value>> {
        self.0.template_json.clone().map(Json)
    }

    /// Version history, newest first.
    async fn versions(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<super::connection::Conn<super::content_versions::ContentVersion>> {
        super::content_versions::versions(
            ctx,
            crate::services::content_versions::Owner::template(self.0.id),
            super::connection::Args::new(after, before, first, last),
        )
        .await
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

    /// Rendered HTML preview (authenticated GET).
    async fn preview_url(&self) -> String {
        format!(
            "/files/templates/{}/preview",
            OpaqueId::<TemplateTag>::new(self.0.id)
        )
    }

    async fn updated_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        None
    }
}

/// Email body as stored by the Templatical editor: JSON + compiled HTML.
#[derive(InputObject)]
pub struct EmailContentInput {
    /// Templatical TemplateContent JSON. Null for legacy HTML-only content.
    pub template_json: Option<Json<serde_json::Value>>,
    /// Compiled, sendable HTML. May be empty for `PLAIN` (the stored design
    /// is kept).
    #[graphql(default)]
    pub html: String,
    /// Text body. Null/empty under `BOTH` generates it from the HTML.
    pub plain_text: Option<String>,
    /// Defaults to `BOTH`.
    #[graphql(default)]
    pub format: crate::graphql::common::EmailFormat,
}

#[derive(InputObject)]
pub struct CreateTemplateInput {
    pub name: String,
    pub content: Option<EmailContentInput>,
}

#[derive(InputObject)]
pub struct UpdateTemplateInput {
    pub name: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
}

#[derive(Default)]
pub struct TemplatesQuery;

#[Object]
impl TemplatesQuery {
    /// Plain-text version of an HTML email body (what's sent as the
    /// text/plain part when no custom text is written).
    async fn plain_text_from_html(&self, ctx: &Context<'_>, html: String) -> Result<String> {
        actor(ctx)?;
        if html.len() > crate::services::remote_fetch::MAX_BODY_BYTES {
            return Err(
                crate::utils::errors::AppError::validation("html", "Content is too large").into(),
            );
        }
        Ok(crate::services::plain_text::from_html(&html))
    }

    async fn template(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<TemplateTag>,
    ) -> Result<Option<Template>> {
        match svc::get(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(t) => Ok(Some(Template(t))),
            Err(crate::utils::errors::AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[derive(Default)]
pub struct TemplatesMutation;

#[Object]
impl TemplatesMutation {
    async fn create_template(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<crate::utils::opaque_id::Brand>,
        input: CreateTemplateInput,
    ) -> Result<Template> {
        let content = input.content;
        let t = svc::create(
            db(ctx),
            actor(ctx)?,
            brand_id.raw(),
            svc::TemplateInput {
                name: input.name,
                html_text: content.as_ref().map(|c| c.html.clone()),
                plain_text: content.as_ref().and_then(|c| c.plain_text.clone()),
                format: content
                    .as_ref()
                    .map(|c| c.format.into())
                    .unwrap_or_default(),
                template_json: content.and_then(|c| c.template_json.map(|j| j.0)),
                ..Default::default()
            },
        )
        .await?;
        Ok(Template(t))
    }

    async fn update_template(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<TemplateTag>,
        input: UpdateTemplateInput,
    ) -> Result<Template> {
        let t = svc::update(
            db(ctx),
            actor(ctx)?,
            id.raw(),
            svc::TemplatePatch {
                name: Some(input.name),
                from_name: Some(input.from_name.unwrap_or_default()),
                from_email: Some(input.from_email.unwrap_or_default()),
                reply_to: Some(input.reply_to.unwrap_or_default()),
                ..Default::default()
            },
        )
        .await?;
        Ok(Template(t))
    }

    async fn update_template_content(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<TemplateTag>,
        content: EmailContentInput,
    ) -> Result<Template> {
        let t = svc::update(
            db(ctx),
            actor(ctx)?,
            id.raw(),
            svc::TemplatePatch {
                html_text: Some(content.html),
                plain_text: Some(content.plain_text.unwrap_or_default()),
                template_json: content.template_json.map(|j| j.0),
                format: Some(content.format.into()),
                ..Default::default()
            },
        )
        .await?;
        Ok(Template(t))
    }

    async fn duplicate_template(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<TemplateTag>,
    ) -> Result<Template> {
        Ok(Template(
            svc::duplicate(db(ctx), actor(ctx)?, id.raw()).await?,
        ))
    }

    async fn delete_template(&self, ctx: &Context<'_>, id: OpaqueId<TemplateTag>) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }
}
