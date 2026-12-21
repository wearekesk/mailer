//! Automation rule tools.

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
use super::common::{Ack, actor, err};
use crate::database::entities::rules;
use crate::services::pagination::PageRequest;
use crate::services::rules::{self as svc, Action, Trigger};
use crate::utils::opaque_id::{Autoresponder, Brand, Form, List, OpaqueId, Rule};

#[derive(Debug, Serialize, JsonSchema)]
pub struct RuleOut {
    pub id: OpaqueId<Rule>,
    pub brand_id: Option<OpaqueId<Brand>>,
    /// `subscribe`, `unsubscribe`, `campaign_sending`, `campaign_sent` or
    /// `form_submitted`.
    pub trigger: Option<Trigger>,
    /// `notify` or `webhook`.
    pub action: Option<Action>,
    pub notification_email: Option<String>,
    pub webhook_url: Option<String>,
    pub list_id: Option<OpaqueId<List>>,
    pub autoresponder_id: Option<OpaqueId<Autoresponder>>,
    pub form_id: Option<OpaqueId<Form>>,
    pub enabled: bool,
}

impl From<rules::Model> for RuleOut {
    fn from(r: rules::Model) -> Self {
        Self {
            id: OpaqueId::new(r.id),
            brand_id: r.brand.or(r.app).map(OpaqueId::new),
            trigger: svc::trigger_of(&r),
            action: svc::action_of(&r),
            enabled: svc::is_enabled(&r),
            notification_email: r.notification_email.filter(|s| !s.is_empty()),
            webhook_url: r.endpoint.filter(|s| !s.is_empty()),
            list_id: r.list.map(OpaqueId::new),
            autoresponder_id: r.ares_id.map(OpaqueId::new),
            form_id: r.form.map(OpaqueId::new),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RuleList {
    pub rules: Vec<RuleOut>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RuleEnabled {
    /// The rule's enabled state after the call.
    pub enabled: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BrandArg {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RuleArg {
    /// Opaque rule id.
    pub rule_id: OpaqueId<Rule>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RuleFields {
    /// Event that fires the rule.
    pub trigger: Trigger,
    /// What the rule does.
    pub action: Action,
    /// Required for `notify`.
    pub notification_email: Option<String>,
    /// Required for `webhook` (http or https).
    pub webhook_url: Option<String>,
    /// Optional list scope (opaque list id of the same brand).
    pub list_id: Option<OpaqueId<List>>,
    /// Optional autoresponder scope (opaque id of the same brand).
    pub autoresponder_id: Option<OpaqueId<Autoresponder>>,
    /// Optional form scope (opaque form id of the same brand); only for
    /// `form_submitted`.
    pub form_id: Option<OpaqueId<Form>>,
}

impl From<RuleFields> for svc::RuleInput {
    fn from(f: RuleFields) -> Self {
        Self {
            trigger: f.trigger,
            action: f.action,
            notification_email: f.notification_email,
            webhook_url: f.webhook_url,
            list_id: f.list_id.map(|id| id.raw()),
            autoresponder_id: f.autoresponder_id.map(|id| id.raw()),
            form_id: f.form_id.map(|id| id.raw()),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateRuleArgs {
    pub brand_id: OpaqueId<Brand>,
    #[serde(flatten)]
    pub rule: RuleFields,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateRuleArgs {
    pub rule_id: OpaqueId<Rule>,
    /// The full new definition (replaces the old one; enabled state kept).
    #[serde(flatten)]
    pub rule: RuleFields,
}

#[tool_router(router = rules_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_rules",
        description = "List the automation rules of a brand.",
        title = "List rules",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_rules(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<RuleList>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list(&self.state.db, &actor, a.brand_id.raw(), PageRequest::all())
            .await
            .map_err(err)?;
        Ok(Json(RuleList {
            rules: page.items.into_iter().map(RuleOut::from).collect(),
        }))
    }

    #[tool(
        name = "get_rule",
        description = "Get one automation rule.",
        title = "Get rule",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_rule(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<RuleArg>,
    ) -> Result<Json<RuleOut>, ErrorData> {
        let actor = actor(&parts)?;
        let r = svc::get(&self.state.db, &actor, a.rule_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(r.into()))
    }

    #[tool(
        name = "create_rule",
        description = "Create an enabled automation rule in a brand. `notify` needs \
                       notification_email; `webhook` needs an http(s) webhook_url. A \
                       `form_submitted` rule needs forms:read and may be limited to one form with form_id.",
        title = "Create rule",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_rule(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateRuleArgs>,
    ) -> Result<Json<RuleOut>, ErrorData> {
        let actor = actor(&parts)?;
        let r = svc::create(&self.state.db, &actor, a.brand_id.raw(), a.rule.into())
            .await
            .map_err(err)?;
        Ok(Json(r.into()))
    }

    #[tool(
        name = "update_rule",
        description = "Replace the definition of an automation rule.",
        title = "Update rule",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_rule(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateRuleArgs>,
    ) -> Result<Json<RuleOut>, ErrorData> {
        let actor = actor(&parts)?;
        let r = svc::update(&self.state.db, &actor, a.rule_id.raw(), a.rule.into())
            .await
            .map_err(err)?;
        Ok(Json(r.into()))
    }

    #[tool(
        name = "toggle_rule",
        description = "Enable a disabled rule or disable an enabled one; returns the new state.",
        title = "Toggle rule on/off",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn toggle_rule(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<RuleArg>,
    ) -> Result<Json<RuleEnabled>, ErrorData> {
        let actor = actor(&parts)?;
        let enabled = svc::toggle(&self.state.db, &actor, a.rule_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(RuleEnabled { enabled }))
    }

    #[tool(
        name = "delete_rule",
        description = "Delete an automation rule.",
        title = "Delete rule",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_rule(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<RuleArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(&self.state.db, &actor, a.rule_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }
}
