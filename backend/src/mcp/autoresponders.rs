//! Autoresponder tools.

use std::path::Path;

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
use crate::database::entities::{ares, ares_emails};
use crate::services::autoresponders::{self as svc, AresType, DelayUnit};
use crate::services::campaigns::{EmailContent, parse_ids};
use crate::services::pagination::PageRequest;
use crate::utils::opaque_id::{AresEmail, Autoresponder, Brand, List, OpaqueId, Segment};

fn unit_str(u: DelayUnit) -> &'static str {
    match u {
        DelayUnit::Minutes => "minutes",
        DelayUnit::Hours => "hours",
        DelayUnit::Days => "days",
        DelayUnit::Weeks => "weeks",
        DelayUnit::Months => "months",
    }
}

fn parse_unit(s: &str) -> Result<DelayUnit, ErrorData> {
    Ok(match s.trim().to_ascii_lowercase().trim_end_matches('s') {
        "minute" => DelayUnit::Minutes,
        "hour" => DelayUnit::Hours,
        "day" => DelayUnit::Days,
        "week" => DelayUnit::Weeks,
        "month" => DelayUnit::Months,
        _ => {
            return Err(ErrorData::invalid_params(
                "delay_unit must be one of minutes, hours, days, weeks, months",
                None,
            ));
        }
    })
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AutoresponderOut {
    pub id: OpaqueId<Autoresponder>,
    pub list_id: Option<OpaqueId<List>>,
    pub name: String,
    /// signup | custom_field_date
    #[serde(rename = "type")]
    pub kind: String,
    pub custom_field: Option<String>,
}

impl From<ares::Model> for AutoresponderOut {
    fn from(a: ares::Model) -> Self {
        Self {
            id: OpaqueId::new(a.id),
            list_id: a.list.map(OpaqueId::new),
            kind: match AresType::of(&a) {
                AresType::Signup => "signup",
                AresType::CustomFieldDate => "custom_field_date",
            }
            .into(),
            name: a.name.unwrap_or_default(),
            custom_field: a.custom_field,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AresEmailOut {
    pub id: OpaqueId<AresEmail>,
    pub autoresponder_id: Option<OpaqueId<Autoresponder>>,
    pub subject: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub delay_amount: i32,
    pub delay_unit: String,
    pub timezone: Option<String>,
    pub enabled: bool,
    pub track_opens: bool,
    pub track_clicks: bool,
    pub segment_ids: Vec<OpaqueId<Segment>>,
    pub excluded_segment_ids: Vec<OpaqueId<Segment>>,
    pub recipients: i32,
    pub html: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text).
    pub format: FormatArg,
}

impl From<ares_emails::Model> for AresEmailOut {
    fn from(e: ares_emails::Model) -> Self {
        let (amount, unit) = svc::parse_delay(e.time_condition.as_deref().unwrap_or(""));
        Self {
            id: OpaqueId::new(e.id),
            autoresponder_id: e.ares_id.map(OpaqueId::new),
            subject: e.title.unwrap_or_default(),
            from_name: e.from_name,
            from_email: e.from_email,
            reply_to: e.reply_to,
            delay_amount: amount,
            delay_unit: unit_str(unit).into(),
            timezone: e.timezone,
            enabled: e.enabled.unwrap_or(0) == 1,
            track_opens: e.opens_tracking.unwrap_or(1) != 0,
            track_clicks: e.links_tracking.unwrap_or(1) != 0,
            segment_ids: parse_ids(e.segs.as_deref())
                .into_iter()
                .map(OpaqueId::new)
                .collect(),
            excluded_segment_ids: parse_ids(e.segs_excl.as_deref())
                .into_iter()
                .map(OpaqueId::new)
                .collect(),
            recipients: e.recipients.unwrap_or(0),
            html: e.html_text,
            plain_text: e.plain_text,
            format: e.body_format.into(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AutoresponderList {
    pub autoresponders: Vec<AutoresponderOut>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AutoresponderDetail {
    #[serde(flatten)]
    pub autoresponder: AutoresponderOut,
    /// Ordered by delay.
    pub emails: Vec<AresEmailOut>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListAutorespondersArgs {
    /// Either a brand id (all lists) …
    pub brand_id: Option<OpaqueId<Brand>>,
    /// … or a list id.
    pub list_id: Option<OpaqueId<List>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AutoresponderArg {
    pub autoresponder_id: OpaqueId<Autoresponder>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AresEmailArg {
    pub autoresponder_email_id: OpaqueId<AresEmail>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateAutoresponderArgs {
    pub list_id: OpaqueId<List>,
    pub name: String,
    /// signup (default) | custom_field_date
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// DATE custom field name, for custom_field_date.
    pub custom_field: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RenameAutoresponderArgs {
    pub autoresponder_id: OpaqueId<Autoresponder>,
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EmailFields {
    pub subject: Option<String>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    /// 0 = immediately.
    pub delay_amount: Option<i32>,
    /// minutes | hours | days | weeks | months
    pub delay_unit: Option<String>,
    pub timezone: Option<String>,
    pub track_opens: Option<bool>,
    pub track_clicks: Option<bool>,
    pub segment_ids: Option<Vec<OpaqueId<Segment>>>,
    pub excluded_segment_ids: Option<Vec<OpaqueId<Segment>>>,
    pub html: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text). New emails default to `plain`
    /// when only `plain_text` is given, else `both`.
    pub format: Option<FormatArg>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateEmailArgs {
    pub autoresponder_id: OpaqueId<Autoresponder>,
    #[serde(flatten)]
    pub fields: EmailFields,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateEmailArgs {
    pub autoresponder_email_id: OpaqueId<AresEmail>,
    /// Omitted fields are unchanged.
    #[serde(flatten)]
    pub fields: EmailFields,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EnableEmailArgs {
    pub autoresponder_email_id: OpaqueId<AresEmail>,
    pub enabled: bool,
}

/// Merge `f` over an existing email (or defaults for a new one).
fn email_input(
    f: EmailFields,
    cur: Option<&ares_emails::Model>,
) -> Result<svc::EmailInput, ErrorData> {
    let (cur_amount, cur_unit) =
        svc::parse_delay(cur.and_then(|c| c.time_condition.as_deref()).unwrap_or(""));
    let delay_unit = match f.delay_unit {
        Some(u) => parse_unit(&u)?,
        None => cur_unit,
    };
    let ids = |v: Option<Vec<OpaqueId<Segment>>>| v.map(|v| v.iter().map(|s| s.raw()).collect());
    let content = if f.html.is_some() || f.plain_text.is_some() || f.format.is_some() {
        let format = match (f.format, cur) {
            (Some(fmt), _) => fmt.into(),
            (None, Some(c)) => c.body_format,
            (None, None) => new_content_format(None, f.html.as_deref(), f.plain_text.as_deref()),
        };
        let regenerate = f.html.is_some() && f.plain_text.is_none();
        Some(EmailContent {
            template_json: if f.html.is_some() {
                None
            } else {
                cur.and_then(|c| c.template_json.clone())
            },
            html: f
                .html
                .or_else(|| cur.and_then(|c| c.html_text.clone()))
                .unwrap_or_default(),
            plain_text: if regenerate {
                None
            } else {
                f.plain_text
                    .or_else(|| cur.and_then(|c| c.plain_text.clone()))
            },
            format,
        })
    } else {
        None
    };
    Ok(svc::EmailInput {
        subject: f
            .subject
            .or_else(|| cur.and_then(|c| c.title.clone()))
            .unwrap_or_default(),
        from_name: f
            .from_name
            .or_else(|| cur.and_then(|c| c.from_name.clone())),
        from_email: f
            .from_email
            .or_else(|| cur.and_then(|c| c.from_email.clone())),
        reply_to: f.reply_to.or_else(|| cur.and_then(|c| c.reply_to.clone())),
        delay_amount: f.delay_amount.unwrap_or(cur_amount),
        delay_unit,
        timezone: f.timezone.or_else(|| cur.and_then(|c| c.timezone.clone())),
        track_opens: f.track_opens.unwrap_or(
            cur.map(|c| c.opens_tracking.unwrap_or(1) != 0)
                .unwrap_or(true),
        ),
        track_clicks: f.track_clicks.unwrap_or(
            cur.map(|c| c.links_tracking.unwrap_or(1) != 0)
                .unwrap_or(true),
        ),
        segment_ids: ids(f.segment_ids),
        excluded_segment_ids: ids(f.excluded_segment_ids),
        content,
    })
}

#[tool_router(router = autoresponders_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_autoresponders",
        description = "List autoresponders of a brand (brand_id) or of one list (list_id).",
        title = "List autoresponders",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_autoresponders(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListAutorespondersArgs>,
    ) -> Result<Json<AutoresponderList>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let page = match (a.list_id, a.brand_id) {
            (Some(l), _) => svc::list_for_list(db, &actor, l.raw(), PageRequest::all()).await,
            (None, Some(b)) => svc::list_for_brand(db, &actor, b.raw(), PageRequest::all()).await,
            (None, None) => {
                return Err(ErrorData::invalid_params("Pass brand_id or list_id", None));
            }
        }
        .map_err(err)?;
        Ok(Json(AutoresponderList {
            autoresponders: page.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "get_autoresponder",
        description = "Get an autoresponder with its emails (ordered by delay).",
        title = "Get autoresponder",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_autoresponder(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AutoresponderArg>,
    ) -> Result<Json<AutoresponderDetail>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let (ar, _) = svc::get(db, &actor, a.autoresponder_id.raw())
            .await
            .map_err(err)?;
        let emails = svc::list_emails(db, &actor, ar.id, PageRequest::all())
            .await
            .map_err(err)?;
        Ok(Json(AutoresponderDetail {
            autoresponder: ar.into(),
            emails: emails.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "create_autoresponder",
        description = "Create an autoresponder on a list (relative to signup date, or to a DATE custom field).",
        title = "Create autoresponder",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_autoresponder(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateAutoresponderArgs>,
    ) -> Result<Json<AutoresponderOut>, ErrorData> {
        let actor = actor(&parts)?;
        let kind = match a.kind.as_deref().map(str::trim) {
            None | Some("") | Some("signup") => AresType::Signup,
            Some("custom_field_date") => AresType::CustomFieldDate,
            Some(_) => {
                return Err(ErrorData::invalid_params(
                    "type must be signup or custom_field_date",
                    None,
                ));
            }
        };
        let ar = svc::create(
            &self.state.db,
            &actor,
            svc::CreateAutoresponder {
                list_id: a.list_id.raw(),
                name: a.name,
                kind: Some(kind),
                custom_field: a.custom_field,
            },
        )
        .await
        .map_err(err)?;
        Ok(Json(ar.into()))
    }

    #[tool(
        name = "rename_autoresponder",
        description = "Rename an autoresponder.",
        title = "Rename autoresponder",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn rename_autoresponder(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<RenameAutoresponderArgs>,
    ) -> Result<Json<AutoresponderOut>, ErrorData> {
        let actor = actor(&parts)?;
        let ar = svc::rename(&self.state.db, &actor, a.autoresponder_id.raw(), &a.name)
            .await
            .map_err(err)?;
        Ok(Json(ar.into()))
    }

    #[tool(
        name = "delete_autoresponder",
        description = "Delete an autoresponder and all of its emails.",
        title = "Delete autoresponder",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_autoresponder(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AutoresponderArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(
            &self.state.db,
            &actor,
            Path::new(&self.state.config.uploads_dir),
            a.autoresponder_id.raw(),
        )
        .await
        .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "create_autoresponder_email",
        description = "Add an email to an autoresponder (created disabled; enable it with set_autoresponder_email_enabled). Personalize subject, HTML and plain text with Liquid: {{ subscriber.first_name | default: \"there\" }}, {{ subscriber.email }}, {{ subscriber.<field_slug> }}, {{ list.name }}, {{ brand.name }}, {{ campaign.subject }}, {{ links.unsubscribe }}, {{ links.webversion }}, {{ links.preferences }}, {{ today | date: \"%B %-d, %Y\" }}, and {% if subscriber.segments contains \"<segment_id>\" %}…{% endif %}; legacy [Name] / [unsubscribe] tags still work. Call get_personalization_tags for the exact tags of a brand or list. Liquid syntax errors are rejected.",
        title = "Create autoresponder email",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_autoresponder_email(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateEmailArgs>,
    ) -> Result<Json<AresEmailOut>, ErrorData> {
        let actor = actor(&parts)?;
        let input = email_input(a.fields, None)?;
        let e = svc::create_email(&self.state.db, &actor, a.autoresponder_id.raw(), input)
            .await
            .map_err(err)?;
        Ok(Json(e.into()))
    }

    #[tool(
        name = "update_autoresponder_email",
        description = "Update an autoresponder email; omitted fields are unchanged. Personalize subject, HTML and plain text with Liquid: {{ subscriber.first_name | default: \"there\" }}, {{ subscriber.email }}, {{ subscriber.<field_slug> }}, {{ list.name }}, {{ brand.name }}, {{ campaign.subject }}, {{ links.unsubscribe }}, {{ links.webversion }}, {{ links.preferences }}, {{ today | date: \"%B %-d, %Y\" }}, and {% if subscriber.segments contains \"<segment_id>\" %}…{% endif %}; legacy [Name] / [unsubscribe] tags still work. Call get_personalization_tags for the exact tags of a brand or list. Liquid syntax errors are rejected.",
        title = "Update autoresponder email",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_autoresponder_email(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateEmailArgs>,
    ) -> Result<Json<AresEmailOut>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let id = a.autoresponder_email_id.raw();
        let (cur, _, _) = svc::get_email(db, &actor, id).await.map_err(err)?;
        let input = email_input(a.fields, Some(&cur))?;
        let e = svc::update_email(db, &actor, id, input)
            .await
            .map_err(err)?;
        Ok(Json(e.into()))
    }

    #[tool(
        name = "set_autoresponder_email_enabled",
        description = "Enable or disable an autoresponder email.",
        title = "Enable or disable autoresponder email",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn set_autoresponder_email_enabled(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<EnableEmailArgs>,
    ) -> Result<Json<AresEmailOut>, ErrorData> {
        let actor = actor(&parts)?;
        let e = svc::set_email_enabled(
            &self.state.db,
            &actor,
            a.autoresponder_email_id.raw(),
            a.enabled,
        )
        .await
        .map_err(err)?;
        Ok(Json(e.into()))
    }

    #[tool(
        name = "delete_autoresponder_email",
        description = "Delete an autoresponder email.",
        title = "Delete autoresponder email",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_autoresponder_email(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AresEmailArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete_email(
            &self.state.db,
            &actor,
            Path::new(&self.state.config.uploads_dir),
            a.autoresponder_email_id.raw(),
        )
        .await
        .map_err(err)?;
        Ok(Json(Ack::ok()))
    }
}
