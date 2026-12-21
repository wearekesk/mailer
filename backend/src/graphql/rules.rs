//! Automation rules: type, enums and mutations. Rules are listed through
//! `Brand.rules`.

use async_graphql::{Context, Enum, InputObject, Object, Result};

use super::autoresponders::Autoresponder;
use super::context::{actor, db};
use super::forms::Form;
use super::lists::List;
use crate::database::entities::rules;
use crate::services::rules as svc;
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{
    Autoresponder as AutoresponderTag, Brand as BrandTag, Form as FormTag, List as ListTag,
    OpaqueId, Rule as RuleTag,
};

#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
pub enum RuleTrigger {
    Subscribe,
    Unsubscribe,
    CampaignSending,
    CampaignSent,
    /// A form of the brand stored a new submission. Creating or saving such
    /// a rule needs `forms:read`.
    FormSubmitted,
}

impl From<svc::Trigger> for RuleTrigger {
    fn from(t: svc::Trigger) -> Self {
        match t {
            svc::Trigger::Subscribe => Self::Subscribe,
            svc::Trigger::Unsubscribe => Self::Unsubscribe,
            svc::Trigger::CampaignSending => Self::CampaignSending,
            svc::Trigger::CampaignSent => Self::CampaignSent,
            svc::Trigger::FormSubmitted => Self::FormSubmitted,
        }
    }
}

impl From<RuleTrigger> for svc::Trigger {
    fn from(t: RuleTrigger) -> Self {
        match t {
            RuleTrigger::Subscribe => Self::Subscribe,
            RuleTrigger::Unsubscribe => Self::Unsubscribe,
            RuleTrigger::CampaignSending => Self::CampaignSending,
            RuleTrigger::CampaignSent => Self::CampaignSent,
            RuleTrigger::FormSubmitted => Self::FormSubmitted,
        }
    }
}

#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
pub enum RuleAction {
    /// Send a notification email.
    Notify,
    /// POST JSON to a webhook URL.
    Webhook,
}

impl From<svc::Action> for RuleAction {
    fn from(a: svc::Action) -> Self {
        match a {
            svc::Action::Notify => Self::Notify,
            svc::Action::Webhook => Self::Webhook,
        }
    }
}

impl From<RuleAction> for svc::Action {
    fn from(a: RuleAction) -> Self {
        match a {
            RuleAction::Notify => Self::Notify,
            RuleAction::Webhook => Self::Webhook,
        }
    }
}

pub struct Rule(pub rules::Model);

#[Object]
impl Rule {
    async fn id(&self) -> OpaqueId<RuleTag> {
        OpaqueId::new(self.0.id)
    }

    async fn trigger(&self) -> Result<RuleTrigger> {
        svc::trigger_of(&self.0).map(Into::into).ok_or_else(|| {
            AppError::Internal(format!("rule {} has unknown trigger", self.0.id)).into()
        })
    }

    async fn action(&self) -> Result<RuleAction> {
        svc::action_of(&self.0).map(Into::into).ok_or_else(|| {
            AppError::Internal(format!("rule {} has unknown action", self.0.id)).into()
        })
    }

    async fn notification_email(&self) -> Option<&str> {
        self.0
            .notification_email
            .as_deref()
            .filter(|s| !s.is_empty())
    }

    async fn webhook_url(&self) -> Option<&str> {
        self.0.endpoint.as_deref().filter(|s| !s.is_empty())
    }

    /// Optional list scope.
    async fn list(&self, ctx: &Context<'_>) -> Result<Option<List>> {
        Ok(svc::list_of(db(ctx), actor(ctx)?, &self.0).await?.map(List))
    }

    /// Optional autoresponder scope.
    async fn autoresponder(&self, ctx: &Context<'_>) -> Result<Option<Autoresponder>> {
        Ok(svc::autoresponder_of(db(ctx), actor(ctx)?, &self.0)
            .await?
            .map(Autoresponder))
    }

    /// Optional form scope of a FORM_SUBMITTED rule. Null when unset, the
    /// form is gone, or the caller cannot read forms.
    async fn form(&self, ctx: &Context<'_>) -> Result<Option<Form>> {
        Ok(svc::form_of(db(ctx), actor(ctx)?, &self.0).await?.map(Form))
    }

    async fn enabled(&self) -> bool {
        svc::is_enabled(&self.0)
    }
}

#[derive(InputObject)]
pub struct RuleInput {
    pub trigger: RuleTrigger,
    pub action: RuleAction,
    pub notification_email: Option<String>,
    pub webhook_url: Option<String>,
    pub list_id: Option<OpaqueId<ListTag>>,
    pub autoresponder_id: Option<OpaqueId<AutoresponderTag>>,
    /// Limit a FORM_SUBMITTED rule to one form of the brand. Any other
    /// trigger fails with VALIDATION on `formId`.
    pub form_id: Option<OpaqueId<FormTag>>,
}

impl From<RuleInput> for svc::RuleInput {
    fn from(i: RuleInput) -> Self {
        Self {
            trigger: i.trigger.into(),
            action: i.action.into(),
            notification_email: i.notification_email,
            webhook_url: i.webhook_url,
            list_id: i.list_id.map(|id| id.raw()),
            autoresponder_id: i.autoresponder_id.map(|id| id.raw()),
            form_id: i.form_id.map(|id| id.raw()),
        }
    }
}

#[derive(Default)]
pub struct RulesMutation;

#[Object]
impl RulesMutation {
    async fn create_rule(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        input: RuleInput,
    ) -> Result<Rule> {
        let r = svc::create(db(ctx), actor(ctx)?, brand_id.raw(), input.into()).await?;
        Ok(Rule(r))
    }

    async fn update_rule(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<RuleTag>,
        input: RuleInput,
    ) -> Result<Rule> {
        let r = svc::update(db(ctx), actor(ctx)?, id.raw(), input.into()).await?;
        Ok(Rule(r))
    }

    async fn set_rule_enabled(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<RuleTag>,
        enabled: bool,
    ) -> Result<Rule> {
        let r = svc::set_enabled(db(ctx), actor(ctx)?, id.raw(), enabled).await?;
        Ok(Rule(r))
    }

    async fn delete_rule(&self, ctx: &Context<'_>, id: OpaqueId<RuleTag>) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }
}
