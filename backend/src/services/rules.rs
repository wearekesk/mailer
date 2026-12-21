//! Automation rules: when a trigger fires (subscribe, unsubscribe, campaign
//! sending/sent, form submitted) run an action (notification email or JSON
//! webhook).
//!
//! CRUD operations take the calling [`Actor`]; ownership is enforced through
//! [`authz`] and the sub-user area via `rules:*` scopes. The `dispatch*`
//! helpers are internal: they are called by the subscriber service and the
//! scheduler as the system and never exposed to API callers.

use std::collections::HashMap;

use schemars::JsonSchema;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    QueryFilter, QueryOrder, QuerySelect,
};
use serde::{Deserialize, Serialize};

use crate::auth::{Actor, Scope};
use crate::database::entities::{
    apps, ares, campaigns, form_submissions, forms, lists, rules, subscribers, webhooks_log,
};
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

/// Event a rule listens to (stored in `rules.trigger`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Subscribe,
    Unsubscribe,
    CampaignSending,
    CampaignSent,
    FormSubmitted,
}

impl Trigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Subscribe => "subscribe",
            Self::Unsubscribe => "unsubscribe",
            Self::CampaignSending => "campaign_sending",
            Self::CampaignSent => "campaign_sent",
            Self::FormSubmitted => "form_submitted",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "subscribe" => Self::Subscribe,
            "unsubscribe" => Self::Unsubscribe,
            "campaign_sending" => Self::CampaignSending,
            "campaign_sent" => Self::CampaignSent,
            "form_submitted" => Self::FormSubmitted,
            _ => return None,
        })
    }
}

/// What a rule does (stored in `rules.action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Send a notification email to `notification_email`.
    Notify,
    /// POST a JSON body to `webhook_url`.
    Webhook,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::Webhook => "webhook",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "notify" => Self::Notify,
            "webhook" => Self::Webhook,
            _ => return None,
        })
    }
}

/// Typed accessors over the stored row.
pub fn trigger_of(r: &rules::Model) -> Option<Trigger> {
    r.trigger_col.as_deref().and_then(Trigger::parse)
}

pub fn action_of(r: &rules::Model) -> Option<Action> {
    r.action.as_deref().and_then(Action::parse)
}

pub fn is_enabled(r: &rules::Model) -> bool {
    r.enabled.unwrap_or(0) == 1
}

/// Full rule definition (create and replace).
#[derive(Debug, Clone)]
pub struct RuleInput {
    pub trigger: Trigger,
    pub action: Action,
    pub notification_email: Option<String>,
    pub webhook_url: Option<String>,
    /// Optional list scope (must belong to the rule's brand).
    pub list_id: Option<i32>,
    /// Optional autoresponder scope (must belong to the rule's brand).
    pub autoresponder_id: Option<i32>,
    /// Optional form scope of a `FormSubmitted` rule (must belong to the
    /// rule's brand).
    pub form_id: Option<i32>,
}

/// Validated, normalized action target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub notification_email: Option<String>,
    pub webhook_url: Option<String>,
}

fn non_empty(v: Option<&str>) -> Option<&str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// Validate a webhook URL: absolute `http`/`https` with a host and no
/// embedded credentials.
pub fn validate_webhook_url(raw: &str) -> AppResult<String> {
    let bad = |m: &str| AppError::validation("webhookUrl", m);
    let url = url::Url::parse(raw.trim()).map_err(|_| bad("Webhook URL is not a valid URL"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(bad("Webhook URL must use http or https"));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(bad("Webhook URL must include a host"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(bad("Webhook URL must not contain credentials"));
    }
    if raw.len() > 2048 {
        return Err(bad("Webhook URL is too long"));
    }
    Ok(url.to_string())
}

/// Check the fields the action needs and drop the ones it doesn't.
pub fn validate_target(
    action: Action,
    notification_email: Option<&str>,
    webhook_url: Option<&str>,
) -> AppResult<Target> {
    match action {
        Action::Notify => {
            let email = non_empty(notification_email).ok_or_else(|| {
                AppError::validation("notificationEmail", "Notification email is required")
            })?;
            if !crate::services::subscribers::is_valid_email(email) {
                return Err(AppError::validation(
                    "notificationEmail",
                    "Notification email is not a valid email address",
                ));
            }
            Ok(Target {
                notification_email: Some(email.to_lowercase()),
                webhook_url: None,
            })
        }
        Action::Webhook => {
            let url = non_empty(webhook_url)
                .ok_or_else(|| AppError::validation("webhookUrl", "Webhook URL is required"))?;
            Ok(Target {
                notification_email: None,
                webhook_url: Some(validate_webhook_url(url)?),
            })
        }
    }
}

/// Validate the input against `brand_id`: the target fields, and that the
/// referenced list / autoresponder / form belong to the brand (`NOT_FOUND`
/// otherwise). Only `FormSubmitted` rules may name a form, and they need
/// `forms:read` with or without one, since they send submissions out.
async fn validate<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: &RuleInput,
) -> AppResult<Target> {
    if input.trigger == Trigger::FormSubmitted {
        actor.require(Scope::FormsRead)?;
    }
    let target = validate_target(
        input.action,
        input.notification_email.as_deref(),
        input.webhook_url.as_deref(),
    )?;
    if let Some(list_id) = input.list_id {
        authz::lists_in_brand(db, brand_id, &[list_id]).await?;
    }
    if let Some(ares_id) = input.autoresponder_id {
        let (a, l) = authz::autoresponder(db, actor, ares_id).await?;
        if l.app != Some(brand_id) {
            return Err(AppError::not_found(format!("autoresponder {ares_id}")));
        }
        if let Some(list_id) = input.list_id
            && a.list != Some(list_id)
        {
            return Err(AppError::validation(
                "autoresponderId",
                "The autoresponder does not belong to the selected list",
            ));
        }
    }
    if let Some(form_id) = input.form_id {
        if input.trigger != Trigger::FormSubmitted {
            return Err(AppError::validation(
                "formId",
                "Only form-submitted rules can be limited to a form",
            ));
        }
        if authz::form(db, actor, form_id).await?.brand_id != brand_id {
            return Err(AppError::not_found(format!("form {form_id}")));
        }
    }
    Ok(target)
}

fn brand_of(r: &rules::Model) -> i32 {
    r.brand.or(r.app).unwrap_or_default()
}

pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<rules::Model>> {
    actor.require(Scope::RulesRead)?;
    authz::brand(db, actor, brand_id).await?;
    let select = rules::Entity::find()
        .filter(
            Condition::any().add(rules::Column::Brand.eq(brand_id)).add(
                Condition::all()
                    .add(rules::Column::Brand.is_null())
                    .add(rules::Column::App.eq(brand_id)),
            ),
        )
        .order_by_asc(rules::Column::Id);
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<rules::Model> {
    actor.require(Scope::RulesRead)?;
    authz::rule(db, actor, id).await
}

/// Create an (enabled) rule in `brand_id`.
pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: RuleInput,
) -> AppResult<rules::Model> {
    actor.require(Scope::RulesWrite)?;
    authz::brand(db, actor, brand_id).await?;
    let target = validate(db, actor, brand_id, &input).await?;
    Ok(rules::ActiveModel {
        brand: Set(Some(brand_id)),
        app: Set(Some(brand_id)),
        trigger_col: Set(Some(input.trigger.as_str().to_string())),
        action: Set(Some(input.action.as_str().to_string())),
        notification_email: Set(target.notification_email),
        endpoint: Set(target.webhook_url),
        list: Set(input.list_id),
        ares_id: Set(input.autoresponder_id),
        form: Set(input.form_id),
        enabled: Set(Some(1)),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Replace a rule's definition (its enabled state is kept).
pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    input: RuleInput,
) -> AppResult<rules::Model> {
    actor.require(Scope::RulesWrite)?;
    let row = authz::rule(db, actor, id).await?;
    let target = validate(db, actor, brand_of(&row), &input).await?;
    let mut active: rules::ActiveModel = row.into();
    active.trigger_col = Set(Some(input.trigger.as_str().to_string()));
    active.action = Set(Some(input.action.as_str().to_string()));
    active.notification_email = Set(target.notification_email);
    active.endpoint = Set(target.webhook_url);
    active.list = Set(input.list_id);
    active.ares_id = Set(input.autoresponder_id);
    active.form = Set(input.form_id);
    Ok(active.update(db).await?)
}

pub async fn set_enabled<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    enabled: bool,
) -> AppResult<rules::Model> {
    actor.require(Scope::RulesWrite)?;
    let row = authz::rule(db, actor, id).await?;
    let mut active: rules::ActiveModel = row.into();
    active.enabled = Set(Some(i16::from(enabled)));
    Ok(active.update(db).await?)
}

/// Flip the enabled flag; returns the new state.
pub async fn toggle<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<bool> {
    actor.require(Scope::RulesWrite)?;
    let row = authz::rule(db, actor, id).await?;
    let enabled = !is_enabled(&row);
    set_enabled(db, actor, id, enabled).await?;
    Ok(enabled)
}

pub async fn delete<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Scope::RulesWrite)?;
    authz::rule(db, actor, id).await?;
    rules::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

/// The rule's list scope, if set and still visible to `actor`.
pub async fn list_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    rule: &rules::Model,
) -> AppResult<Option<lists::Model>> {
    let Some(id) = rule.list else {
        return Ok(None);
    };
    match authz::list(db, actor, id).await {
        Ok(l) => Ok(Some(l)),
        Err(AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The rule's autoresponder scope, if set and still visible to `actor`.
pub async fn autoresponder_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    rule: &rules::Model,
) -> AppResult<Option<ares::Model>> {
    let Some(id) = rule.ares_id else {
        return Ok(None);
    };
    match authz::autoresponder(db, actor, id).await {
        Ok((a, _)) => Ok(Some(a)),
        Err(AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The rule's form scope, if set and still visible to `actor` (needs
/// `forms:read`).
pub async fn form_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    rule: &rules::Model,
) -> AppResult<Option<forms::Model>> {
    let Some(id) = rule.form else {
        return Ok(None);
    };
    match crate::services::forms::get(db, actor, id).await {
        Ok(f) => Ok(Some(f)),
        Err(AppError::NotFound(_) | AppError::Forbidden) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Rules limited to `form_id`, with their webhook logs (form delete; the
/// caller owns the transaction).
pub(crate) async fn delete_for_form<C: ConnectionTrait>(db: &C, form_id: i32) -> AppResult<()> {
    let ids: Vec<i32> = rules::Entity::find()
        .select_only()
        .column(rules::Column::Id)
        .filter(rules::Column::Form.eq(form_id))
        .into_tuple()
        .all(db)
        .await?;
    if ids.is_empty() {
        return Ok(());
    }
    webhooks_log::Entity::delete_many()
        .filter(webhooks_log::Column::Rule.is_in(ids.clone()))
        .exec(db)
        .await?;
    rules::Entity::delete_many()
        .filter(rules::Column::Id.is_in(ids))
        .exec(db)
        .await?;
    Ok(())
}

// ── Event dispatch (internal) ───────────────────────────────────────────────

/// NULL (any) or `id`.
fn scope(col: rules::Column, id: Option<i32>) -> Condition {
    let any = Condition::any().add(col.is_null());
    match id {
        Some(id) => any.add(col.eq(id)),
        None => any,
    }
}

/// Every enabled rule of `brand_id` with this trigger whose list and form
/// scopes are unset or match `list_id` / `form_id`.
pub(crate) async fn matching<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    trigger: &str,
    list_id: Option<i32>,
    form_id: Option<i32>,
) -> AppResult<Vec<rules::Model>> {
    Ok(rules::Entity::find()
        .filter(rules::Column::Brand.eq(brand_id))
        .filter(rules::Column::TriggerCol.eq(trigger))
        .filter(rules::Column::Enabled.eq(1))
        .filter(scope(rules::Column::List, list_id))
        .filter(scope(rules::Column::Form, form_id))
        .order_by_asc(rules::Column::Id)
        .all(db)
        .await?)
}

/// Fire every rule [`matching`] the event. `context` is a flat key/value bag
/// rendered into notification emails and posted as JSON to webhooks.
pub(crate) async fn dispatch<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    trigger: &str,
    list_id: Option<i32>,
    form_id: Option<i32>,
    context: HashMap<String, String>,
) -> AppResult<()> {
    for rule in matching(db, brand_id, trigger, list_id, form_id).await? {
        match action_of(&rule) {
            Some(Action::Notify) => fire_notify(db, brand_id, &rule, trigger, &context).await,
            Some(Action::Webhook) => fire_webhook(&rule, trigger, &context).await,
            None => tracing::debug!(action = ?rule.action, "rules::dispatch: unknown action"),
        }
    }
    Ok(())
}

async fn fire_notify<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    rule: &rules::Model,
    trigger: &str,
    context: &HashMap<String, String>,
) {
    let Some(to) = rule.notification_email.as_deref().filter(|s| !s.is_empty()) else {
        return;
    };

    let brand = apps::Entity::find_by_id(brand_id)
        .one(db)
        .await
        .ok()
        .flatten();
    let from_name = brand
        .as_ref()
        .and_then(|b| b.from_name.clone())
        .unwrap_or_else(|| "Mailer".to_string());
    let from_email = brand
        .as_ref()
        .and_then(|b| b.from_email.clone())
        .unwrap_or_else(|| "no-reply@mailer.local".to_string());
    let reply_to = brand
        .as_ref()
        .and_then(|b| b.reply_to.clone())
        .unwrap_or(from_email.clone());

    let mut keys: Vec<_> = context.keys().collect();
    keys.sort();
    let subject = format!("[{trigger}] notification");
    let mut body = format!("<h2>Mailer event: {trigger}</h2><ul>");
    let mut plain = format!("Mailer event: {trigger}\n");
    for k in keys {
        let v = &context[k];
        body.push_str(&format!(
            "<li><strong>{}:</strong> {}</li>",
            html_escape::encode_safe(k),
            html_escape::encode_safe(v)
        ));
        plain.push_str(&format!("{k}: {v}\n"));
    }
    body.push_str("</ul>");

    let outbound = crate::services::mailer::OutboundEmail {
        from_name,
        from_email,
        to_email: to.to_string(),
        to_name: None,
        reply_to,
        subject,
        html: body,
        plain,
        attachments: Vec::new(),
        ..Default::default()
    };

    let mailer: Box<dyn crate::services::mailer::EmailProvider> = brand
        .as_ref()
        .map(crate::services::mailer::mailer_for_brand)
        .unwrap_or_else(|| Box::new(crate::services::mailer::StubMailer));

    if let Err(e) = mailer.send(outbound).await {
        tracing::warn!(error = ?e, rule = rule.id, "rule notify send failed");
    }
}

async fn fire_webhook(rule: &rules::Model, trigger: &str, context: &HashMap<String, String>) {
    let Some(url) = rule.endpoint.as_deref().filter(|s| !s.is_empty()) else {
        return;
    };
    // Rows created before validation existed may hold anything.
    if validate_webhook_url(url).is_err() {
        tracing::warn!(rule = rule.id, "rule webhook URL invalid; skipped");
        return;
    }
    let mut body = serde_json::Map::new();
    body.insert(
        "trigger".into(),
        serde_json::Value::String(trigger.to_string()),
    );
    for (k, v) in context {
        body.insert(k.clone(), serde_json::Value::String(v.clone()));
    }
    // SSRF-guarded: private/loopback/link-local destinations are refused.
    if let Err(e) = crate::services::remote_fetch::post_json(
        url,
        &serde_json::Value::Object(body),
        std::time::Duration::from_secs(10),
    )
    .await
    {
        tracing::warn!(error = ?e, rule = rule.id, "rule webhook failed");
    }
}

/// Build a context for subscribe/unsubscribe events and dispatch.
pub(crate) async fn dispatch_subscriber_event<C: ConnectionTrait>(
    db: &C,
    trigger: &str,
    subscriber: &subscribers::Model,
) -> AppResult<()> {
    let list_id = subscriber.list.unwrap_or_default();
    let list = lists::Entity::find_by_id(list_id).one(db).await?;
    let brand_id = list.as_ref().and_then(|l| l.app).unwrap_or_default();
    if brand_id == 0 {
        return Ok(());
    }

    let mut ctx = HashMap::new();
    ctx.insert("name".into(), subscriber.name.clone().unwrap_or_default());
    ctx.insert("email".into(), subscriber.email.clone().unwrap_or_default());
    if let Some(l) = list {
        ctx.insert("list_name".into(), l.name.unwrap_or_default());
        ctx.insert(
            "list_id".into(),
            crate::utils::opaque_id::OpaqueId::<crate::utils::opaque_id::List>::new(l.id)
                .to_string(),
        );
    }
    dispatch(db, brand_id, trigger, Some(list_id), None, ctx).await
}

/// Build a context for campaign events and dispatch.
pub(crate) async fn dispatch_campaign<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    campaign: &campaigns::Model,
    trigger: &str,
) -> AppResult<()> {
    use crate::utils::opaque_id::{Brand, Campaign, OpaqueId};
    let mut ctx = HashMap::new();
    ctx.insert(
        "campaign_title".into(),
        campaign.title.clone().unwrap_or_default(),
    );
    ctx.insert(
        "subject".into(),
        campaign.subject.clone().unwrap_or_default(),
    );
    ctx.insert(
        "from_name".into(),
        campaign.from_name.clone().unwrap_or_default(),
    );
    ctx.insert(
        "from_email".into(),
        campaign.from_email.clone().unwrap_or_default(),
    );
    ctx.insert(
        "brand_id".into(),
        OpaqueId::<Brand>::new(brand_id).to_string(),
    );
    ctx.insert(
        "campaign_id".into(),
        OpaqueId::<Campaign>::new(campaign.id).to_string(),
    );
    ctx.insert(
        "no_of_recipients".into(),
        campaign.recipients.unwrap_or(0).to_string(),
    );
    dispatch(db, brand_id, trigger, None, None, ctx).await
}

/// Context of a form submission: the subscriber keys (`name`, `email`, and
/// `list_name` / `list_id` when the form has a list), the form and
/// submission, and one `field_<name>` per submitted field.
pub(crate) fn form_context(
    form: &forms::Model,
    list: Option<&lists::Model>,
    submission: &form_submissions::Model,
) -> HashMap<String, String> {
    use crate::utils::opaque_id::{Form, FormSubmission, List, OpaqueId};
    let mut ctx = HashMap::new();
    ctx.insert("name".into(), submission.name.clone().unwrap_or_default());
    ctx.insert("email".into(), submission.email.clone());
    if let Some(l) = list {
        ctx.insert("list_name".into(), l.name.clone().unwrap_or_default());
        ctx.insert("list_id".into(), OpaqueId::<List>::new(l.id).to_string());
    }
    ctx.insert("form_name".into(), form.name.clone());
    ctx.insert("form_id".into(), OpaqueId::<Form>::new(form.id).to_string());
    ctx.insert(
        "submission_id".into(),
        OpaqueId::<FormSubmission>::new(submission.id).to_string(),
    );
    for (key, value) in [
        ("locale", &submission.locale),
        ("message", &submission.message),
        ("page_url", &submission.page_url),
    ] {
        ctx.insert(key.into(), value.clone().unwrap_or_default());
    }
    if let Some(fields) = submission.fields.as_object() {
        for (name, value) in fields {
            ctx.insert(
                format!("field_{name}"),
                crate::services::forms::value_display(value),
            );
        }
    }
    ctx
}

/// Dispatch `form_submitted` for a newly stored submission.
pub(crate) async fn dispatch_form_event<C: ConnectionTrait>(
    db: &C,
    form: &forms::Model,
    submission: &form_submissions::Model,
) -> AppResult<()> {
    let list = match form.list_id {
        Some(id) => lists::Entity::find_by_id(id).one(db).await?,
        None => None,
    };
    let ctx = form_context(form, list.as_ref(), submission);
    dispatch(
        db,
        form.brand_id,
        Trigger::FormSubmitted.as_str(),
        form.list_id,
        Some(form.id),
        ctx,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_and_action_round_trip() {
        for t in [
            Trigger::Subscribe,
            Trigger::Unsubscribe,
            Trigger::CampaignSending,
            Trigger::CampaignSent,
            Trigger::FormSubmitted,
        ] {
            assert_eq!(Trigger::parse(t.as_str()), Some(t));
        }
        assert_eq!(Trigger::FormSubmitted.as_str(), "form_submitted");
        assert_eq!(
            Trigger::parse("form_submitted"),
            Some(Trigger::FormSubmitted)
        );
        for a in [Action::Notify, Action::Webhook] {
            assert_eq!(Action::parse(a.as_str()), Some(a));
        }
        assert!(Trigger::parse("bogus").is_none());
    }

    #[test]
    fn webhook_url_validation() {
        assert_eq!(
            validate_webhook_url(" https://hooks.example.com/x?y=1 ").unwrap(),
            "https://hooks.example.com/x?y=1"
        );
        assert!(validate_webhook_url("http://example.com").is_ok());
        for bad in [
            "ftp://example.com/x",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "not a url",
            "https://user:pw@example.com/",
            "/relative/path",
        ] {
            let err = validate_webhook_url(bad).unwrap_err();
            assert!(
                matches!(err, AppError::Validation { ref field, .. } if field == "webhookUrl"),
                "{bad}"
            );
        }
    }

    #[test]
    fn notify_requires_valid_email_and_drops_url() {
        let t = validate_target(
            Action::Notify,
            Some(" Ops@Example.com "),
            Some("https://ignored.example.com"),
        )
        .unwrap();
        assert_eq!(t.notification_email.as_deref(), Some("ops@example.com"));
        assert!(t.webhook_url.is_none());
        assert!(validate_target(Action::Notify, None, None).is_err());
        let err = validate_target(Action::Notify, Some("nope"), None).unwrap_err();
        assert!(
            matches!(err, AppError::Validation { ref field, .. } if field == "notificationEmail")
        );
    }

    #[test]
    fn webhook_requires_url_and_drops_email() {
        let t = validate_target(
            Action::Webhook,
            Some("ops@example.com"),
            Some("https://h.example.com/"),
        )
        .unwrap();
        assert!(t.notification_email.is_none());
        assert_eq!(t.webhook_url.as_deref(), Some("https://h.example.com/"));
        assert!(validate_target(Action::Webhook, None, Some("  ")).is_err());
    }

    fn form_row(id: i32, list_id: Option<i32>) -> forms::Model {
        forms::Model {
            id,
            brand_id: 1,
            name: "Enquiries".into(),
            list_id,
            subscribe_mode: "never".into(),
            fields_def: serde_json::json!([]),
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn form_context_carries_the_submission() {
        use crate::utils::opaque_id::{Form, FormSubmission, List, OpaqueId};
        let list = lists::Model {
            id: 7,
            app: Some(1),
            user_id: Some(1),
            name: Some("Waitlist".into()),
            opt_in: None,
            confirm_url: None,
            subscribed_url: None,
            unsubscribed_url: None,
            no_consent_url: None,
            already_subscribed_url: None,
            reconsent_success_url: None,
            thankyou: None,
            thankyou_subject: None,
            thankyou_message: None,
            goodbye: None,
            goodbye_subject: None,
            goodbye_message: None,
            unsubscribe_all_list: None,
            unsubscribe_confirm: None,
            confirmation_subject: None,
            confirmation_email: None,
            custom_fields: None,
            prev_count: None,
            currently_processing: None,
            total_records: None,
            gdpr_enabled: None,
            marketing_permission: None,
            what_to_expect: None,
            gdpr: None,
            hide: None,
        };
        let submission = form_submissions::Model {
            id: 9,
            brand_id: 1,
            form_id: 3,
            email: "jane@example.com".into(),
            name: None,
            locale: Some("pt-BR".into()),
            fields: serde_json::json!({"Company": "Acme", "Days": ["Mon", "Tue"], "Seats": 3, "Ok": true}),
            message: Some("Hello".into()),
            consent_processing: true,
            consent_marketing: false,
            consent_given_at: 0,
            consent_text: None,
            page_url: None,
            referrer: None,
            utm: None,
            ip: None,
            country: None,
            subscribe_list_id: None,
            subscriber_id: None,
            outcome: None,
            idempotency_key: None,
            created_at: 0,
        };
        let ctx = form_context(&form_row(3, Some(7)), Some(&list), &submission);
        let get = |k: &str| ctx.get(k).map(String::as_str);
        assert_eq!(get("email"), Some("jane@example.com"));
        assert_eq!(get("name"), Some(""));
        assert_eq!(get("list_name"), Some("Waitlist"));
        assert_eq!(
            get("list_id"),
            Some(OpaqueId::<List>::new(7).to_string().as_str())
        );
        assert_eq!(get("form_name"), Some("Enquiries"));
        assert_eq!(
            get("form_id"),
            Some(OpaqueId::<Form>::new(3).to_string().as_str())
        );
        assert_eq!(
            get("submission_id"),
            Some(OpaqueId::<FormSubmission>::new(9).to_string().as_str())
        );
        assert_eq!(get("locale"), Some("pt-BR"));
        assert_eq!(get("message"), Some("Hello"));
        assert_eq!(get("page_url"), Some(""));
        assert_eq!(get("field_Company"), Some("Acme"));
        assert_eq!(get("field_Days"), Some("Mon, Tue"));
        assert_eq!(get("field_Seats"), Some("3"));
        assert_eq!(get("field_Ok"), Some("true"));
        assert_eq!(ctx.len(), 14);
        // Without a list there are no list keys.
        let ctx = form_context(&form_row(3, None), None, &submission);
        assert!(!ctx.contains_key("list_name") && !ctx.contains_key("list_id"));
    }

    // ── Database tests (`MAILER_TEST_DATABASE_URL`; skipped otherwise) ──────

    use crate::auth::{ActorKind, BrandScope, ScopeSet};
    use crate::database::entities::login;
    use crate::services::forms::{self as form_svc, FormInput, SubscribeMode};
    use sea_orm::DatabaseConnection;

    struct Env {
        db: DatabaseConnection,
        owner: Actor,
        brand: i32,
        list: i32,
    }

    async fn env() -> Option<Env> {
        let db = crate::database::test_db().await?;
        let tag = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
        let user = login::ActiveModel {
            name: Set(Some("owner".into())),
            username: Set(Some(format!("rules-{tag}@example.com"))),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let brand = apps::ActiveModel {
            user_id: Set(Some(user.id)),
            app_name: Set(Some("Example".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let list = lists::ActiveModel {
            app: Set(Some(brand.id)),
            user_id: Set(Some(user.id)),
            name: Set(Some("Waitlist".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let owner = Actor {
            user_id: user.id,
            owner_id: user.id,
            kind: ActorKind::ApiKey,
            scope: BrandScope::Owned,
            scopes: ScopeSet::all(),
            account_owner: true,
        };
        Some(Env {
            db,
            owner,
            brand: brand.id,
            list: list.id,
        })
    }

    impl Env {
        async fn form(&self, name: &str) -> forms::Model {
            form_svc::create(
                &self.db,
                &self.owner,
                self.brand,
                FormInput {
                    name: name.into(),
                    list_id: Some(self.list),
                    subscribe_mode: SubscribeMode::Never,
                    fields: Vec::new(),
                },
            )
            .await
            .unwrap()
        }

        async fn rule(&self, trigger: Trigger, form_id: Option<i32>) -> AppResult<rules::Model> {
            create(
                &self.db,
                &self.owner,
                self.brand,
                RuleInput {
                    trigger,
                    action: Action::Notify,
                    notification_email: Some("ops@example.com".into()),
                    webhook_url: None,
                    list_id: None,
                    autoresponder_id: None,
                    form_id,
                },
            )
            .await
        }

        async fn matched(&self, trigger: Trigger, form_id: Option<i32>) -> Vec<i32> {
            matching(
                &self.db,
                self.brand,
                trigger.as_str(),
                Some(self.list),
                form_id,
            )
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect()
        }
    }

    #[tokio::test]
    async fn db_form_filter_fires_only_for_its_form() {
        let Some(e) = env().await else {
            return;
        };
        let (a, b) = (e.form("A").await, e.form("B").await);
        let only_a = e.rule(Trigger::FormSubmitted, Some(a.id)).await.unwrap();
        let any_form = e.rule(Trigger::FormSubmitted, None).await.unwrap();
        let on_subscribe = e.rule(Trigger::Subscribe, None).await.unwrap();
        assert_eq!(only_a.form, Some(a.id));
        assert_eq!(
            get(&e.db, &e.owner, only_a.id).await.unwrap().form,
            Some(a.id)
        );

        assert_eq!(
            e.matched(Trigger::FormSubmitted, Some(a.id)).await,
            [only_a.id, any_form.id]
        );
        assert_eq!(
            e.matched(Trigger::FormSubmitted, Some(b.id)).await,
            [any_form.id]
        );
        // Other triggers are untouched by form rules.
        assert_eq!(e.matched(Trigger::Subscribe, None).await, [on_subscribe.id]);
        // A disabled rule does not match.
        set_enabled(&e.db, &e.owner, only_a.id, false)
            .await
            .unwrap();
        assert_eq!(
            e.matched(Trigger::FormSubmitted, Some(a.id)).await,
            [any_form.id]
        );
        // The form scope resolves for a caller who can read forms.
        assert_eq!(
            form_of(&e.db, &e.owner, &only_a)
                .await
                .unwrap()
                .map(|f| f.id),
            Some(a.id)
        );
    }

    #[tokio::test]
    async fn db_form_filter_needs_the_form_trigger_and_brand() {
        let Some(e) = env().await else {
            return;
        };
        let f = e.form("A").await;
        for trigger in [
            Trigger::Subscribe,
            Trigger::Unsubscribe,
            Trigger::CampaignSending,
            Trigger::CampaignSent,
        ] {
            match e.rule(trigger, Some(f.id)).await {
                Err(AppError::Validation { field, .. }) => assert_eq!(field, "formId"),
                other => panic!("expected VALIDATION on formId, got {other:?}"),
            }
        }
        // Switching a form rule to another trigger without dropping the form
        // fails too; dropping it clears the scope.
        let r = e.rule(Trigger::FormSubmitted, Some(f.id)).await.unwrap();
        let mut input = RuleInput {
            trigger: Trigger::Subscribe,
            action: Action::Notify,
            notification_email: Some("ops@example.com".into()),
            webhook_url: None,
            list_id: None,
            autoresponder_id: None,
            form_id: Some(f.id),
        };
        assert!(matches!(
            update(&e.db, &e.owner, r.id, input.clone()).await,
            Err(AppError::Validation { .. })
        ));
        input.form_id = None;
        assert_eq!(
            update(&e.db, &e.owner, r.id, input).await.unwrap().form,
            None
        );
        // A form of another brand is NOT_FOUND.
        let other = env().await.unwrap();
        let foreign = other.form("Theirs").await;
        assert!(matches!(
            e.rule(Trigger::FormSubmitted, Some(foreign.id)).await,
            Err(AppError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn db_form_delete_removes_its_rules() {
        let Some(e) = env().await else {
            return;
        };
        let (a, b) = (e.form("A").await, e.form("B").await);
        let on_a = e.rule(Trigger::FormSubmitted, Some(a.id)).await.unwrap();
        let on_b = e.rule(Trigger::FormSubmitted, Some(b.id)).await.unwrap();
        let any_form = e.rule(Trigger::FormSubmitted, None).await.unwrap();
        form_svc::delete(&e.db, &e.owner, a.id).await.unwrap();
        assert!(matches!(
            get(&e.db, &e.owner, on_a.id).await,
            Err(AppError::NotFound(_))
        ));
        assert!(get(&e.db, &e.owner, on_b.id).await.is_ok());
        assert!(get(&e.db, &e.owner, any_form.id).await.is_ok());
    }

    #[tokio::test]
    async fn db_form_rules_need_forms_read() {
        let Some(e) = env().await else {
            return;
        };
        let f = e.form("A").await;
        let no_forms = Actor {
            scopes: ScopeSet::all()
                .iter()
                .filter(|s| *s != Scope::FormsRead)
                .collect(),
            ..e.owner.clone()
        };
        let input = |trigger, form_id| RuleInput {
            trigger,
            action: Action::Notify,
            notification_email: Some("ops@example.com".into()),
            webhook_url: None,
            list_id: None,
            autoresponder_id: None,
            form_id,
        };
        let forbidden = |r: AppResult<rules::Model>| matches!(r, Err(AppError::Forbidden));
        // With or without a form.
        for form_id in [None, Some(f.id)] {
            let r = create(
                &e.db,
                &no_forms,
                e.brand,
                input(Trigger::FormSubmitted, form_id),
            )
            .await;
            assert!(forbidden(r), "{form_id:?}");
        }
        // Nor may an existing rule be saved as, or switched to, a form rule.
        let on_form = e.rule(Trigger::FormSubmitted, None).await.unwrap();
        let r = update(
            &e.db,
            &no_forms,
            on_form.id,
            input(Trigger::FormSubmitted, None),
        )
        .await;
        assert!(forbidden(r));
        let on_subscribe = create(&e.db, &no_forms, e.brand, input(Trigger::Subscribe, None))
            .await
            .unwrap();
        let r = update(
            &e.db,
            &no_forms,
            on_subscribe.id,
            input(Trigger::FormSubmitted, None),
        )
        .await;
        assert!(forbidden(r));
        // Other rules are unaffected, including turning a form rule into one.
        assert!(
            update(
                &e.db,
                &no_forms,
                on_form.id,
                input(Trigger::Subscribe, None)
            )
            .await
            .is_ok()
        );
    }
}
