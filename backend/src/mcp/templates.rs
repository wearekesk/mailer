//! Template tools.

use rmcp::{
    ErrorData,
    handler::server::{
        tool::Extension,
        wrapper::{Json, Parameters},
    },
    schemars::JsonSchema,
    tool, tool_router,
};
use serde::{Deserialize, Serialize};

use super::MailerMcpServer;
use super::common::{Ack, FormatArg, actor, err, new_content_format};
use crate::database::entities::template;
use crate::services::pagination::PageRequest;
use crate::services::templates as svc;
use crate::utils::opaque_id::{Brand, Campaign, OpaqueId, Template};

#[derive(Debug, Serialize, JsonSchema)]
pub struct TemplateOut {
    pub id: OpaqueId<Template>,
    pub brand_id: Option<OpaqueId<Brand>>,
    pub name: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub html_text: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text).
    pub format: FormatArg,
}

impl From<template::Model> for TemplateOut {
    fn from(t: template::Model) -> Self {
        Self {
            id: OpaqueId::new(t.id),
            brand_id: t.app.map(OpaqueId::new),
            name: t.template_name.unwrap_or_default(),
            from_name: t.from_name,
            from_email: t.from_email,
            reply_to: t.reply_to,
            html_text: t.html_text,
            plain_text: t.plain_text,
            format: t.body_format.into(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TemplateList {
    pub templates: Vec<TemplateSummary>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TemplateSummary {
    pub id: OpaqueId<Template>,
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BrandArg {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TemplateArg {
    /// Opaque template id.
    pub template_id: OpaqueId<Template>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateTemplateArgs {
    pub brand_id: OpaqueId<Brand>,
    pub name: String,
    /// Compiled HTML body (MJML is also accepted and compiled at send time).
    pub html_text: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text). Defaults to `plain` when only
    /// `plain_text` is given, else `both`.
    pub format: Option<FormatArg>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateTemplateArgs {
    pub template_id: OpaqueId<Template>,
    /// Omitted fields are left unchanged.
    pub name: Option<String>,
    pub html_text: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text).
    pub format: Option<FormatArg>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CampaignCreated {
    pub campaign_id: OpaqueId<Campaign>,
}

#[tool_router(router = templates_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_templates",
        description = "List the email templates of a brand (id and name).",
        title = "List templates",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_templates(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<TemplateList>, ErrorData> {
        let actor = actor(&parts)?;
        let rows = svc::list(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            None,
            PageRequest::all(),
        )
        .await
        .map_err(err)?
        .items;
        Ok(Json(TemplateList {
            templates: rows
                .into_iter()
                .map(|t| TemplateSummary {
                    id: OpaqueId::new(t.id),
                    name: t.template_name.unwrap_or_default(),
                })
                .collect(),
        }))
    }

    #[tool(
        name = "get_template",
        description = "Get a template including its HTML and plain-text bodies.",
        title = "Get template",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_template(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<TemplateArg>,
    ) -> Result<Json<TemplateOut>, ErrorData> {
        let actor = actor(&parts)?;
        let t = svc::get(&self.state.db, &actor, a.template_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(t.into()))
    }

    #[tool(
        name = "create_template",
        description = "Create an email template in a brand. Personalize HTML and plain text with Liquid: {{ subscriber.first_name | default: \"there\" }}, {{ subscriber.email }}, {{ subscriber.<field_slug> }}, {{ list.name }}, {{ brand.name }}, {{ campaign.subject }}, {{ links.unsubscribe }}, {{ links.webversion }}, {{ links.preferences }}, {{ today | date: \"%B %-d, %Y\" }}, and {% if subscriber.segments contains \"<segment_id>\" %}…{% endif %}; legacy [Name] / [unsubscribe] tags still work. Call get_personalization_tags for the exact tags of a brand or list. Liquid syntax errors are rejected.",
        title = "Create template",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_template(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateTemplateArgs>,
    ) -> Result<Json<TemplateOut>, ErrorData> {
        let actor = actor(&parts)?;
        let t = svc::create(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            svc::TemplateInput {
                name: a.name,
                format: new_content_format(
                    a.format,
                    a.html_text.as_deref(),
                    a.plain_text.as_deref(),
                ),
                html_text: a.html_text,
                plain_text: a.plain_text,
                template_json: None,
                from_name: a.from_name,
                from_email: a.from_email,
                reply_to: a.reply_to,
            },
        )
        .await
        .map_err(err)?;
        Ok(Json(t.into()))
    }

    #[tool(
        name = "update_template",
        description = "Update fields of an email template; omitted fields are unchanged. Personalize HTML and plain text with Liquid: {{ subscriber.first_name | default: \"there\" }}, {{ subscriber.email }}, {{ subscriber.<field_slug> }}, {{ list.name }}, {{ brand.name }}, {{ campaign.subject }}, {{ links.unsubscribe }}, {{ links.webversion }}, {{ links.preferences }}, {{ today | date: \"%B %-d, %Y\" }}, and {% if subscriber.segments contains \"<segment_id>\" %}…{% endif %}; legacy [Name] / [unsubscribe] tags still work. Call get_personalization_tags for the exact tags of a brand or list. Liquid syntax errors are rejected.",
        title = "Update template",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_template(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateTemplateArgs>,
    ) -> Result<Json<TemplateOut>, ErrorData> {
        let actor = actor(&parts)?;
        let t = svc::update(
            &self.state.db,
            &actor,
            a.template_id.raw(),
            svc::TemplatePatch {
                name: a.name,
                html_text: a.html_text,
                plain_text: a.plain_text,
                template_json: None,
                format: a.format.map(Into::into),
                from_name: a.from_name,
                from_email: a.from_email,
                reply_to: a.reply_to,
            },
        )
        .await
        .map_err(err)?;
        Ok(Json(t.into()))
    }

    #[tool(
        name = "delete_template",
        description = "Delete an email template.",
        title = "Delete template",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_template(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<TemplateArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(&self.state.db, &actor, a.template_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "create_campaign_from_template",
        description = "Create a draft campaign pre-filled from a template.",
        title = "Create campaign from template",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_campaign_from_template(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<TemplateArg>,
    ) -> Result<Json<CampaignCreated>, ErrorData> {
        let actor = actor(&parts)?;
        let c = svc::create_campaign_from(&self.state.db, &actor, a.template_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(CampaignCreated {
            campaign_id: OpaqueId::new(c.id),
        }))
    }
}
