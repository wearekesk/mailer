//! Personalization tools: the Liquid tags available in email content.

use rmcp::{
    ErrorData,
    handler::server::{
        tool::Extension,
        wrapper::{Json, Parameters},
    },
    schemars::JsonSchema,
    tool, tool_router,
};
use serde::Deserialize;

use super::MailerMcpServer;
use super::common::{actor, err};
use crate::services::personalization::{self as svc, PersonalizationTags};
use crate::utils::opaque_id::{Brand, List, OpaqueId};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PersonalizationArgs {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
    /// Opaque list id (a list of the brand): adds its custom fields and
    /// segments to the built-in tags.
    pub list_id: Option<OpaqueId<List>>,
}

#[tool_router(router = personalization_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "get_personalization_tags",
        description = "Liquid personalization available in campaign, template and autoresponder content: merge tags (values such as {{ subscriber.first_name }}), logic tags (open/close pairs such as {% if subscriber.<field> != blank %} … {% endif %}; an empty close is a standalone tag like {% else %}) and display conditions (before/after wrappers per segment and custom field). Built-ins for a brand; with list_id also that list's custom fields and segments.",
        title = "Get personalization tags",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_personalization_tags(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<PersonalizationArgs>,
    ) -> Result<Json<PersonalizationTags>, ErrorData> {
        let actor = actor(&parts)?;
        let tags = svc::tags_for(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            a.list_id.map(|l| l.raw()),
        )
        .await
        .map_err(err)?;
        Ok(Json(tags))
    }
}
