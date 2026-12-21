//! Form tools: form definitions, their submissions, and submitting.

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
use crate::database::entities::{form_submissions, forms};
use crate::services::forms::{self as svc, FieldDef, SubscribeMode};
use crate::services::pagination::PageRequest;
use crate::services::public::public_base;
use crate::services::subscribers::SubscribeOutcome;
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{Brand, Form, FormSubmission, List, OpaqueId};

fn rfc3339(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0)
        .unwrap_or_default()
        .to_rfc3339()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FormOut {
    pub id: OpaqueId<Form>,
    pub brand_id: OpaqueId<Brand>,
    pub name: String,
    /// The list submitters are subscribed to.
    pub list_id: Option<OpaqueId<List>>,
    /// When a submission subscribes the submitter to the list.
    pub subscribe_mode: SubscribeMode,
    /// The form's fields, in order.
    pub fields: Vec<FieldDef>,
    /// RFC 3339.
    pub created_at: String,
    /// RFC 3339.
    pub updated_at: String,
}

impl From<forms::Model> for FormOut {
    fn from(f: forms::Model) -> Self {
        Self {
            id: OpaqueId::new(f.id),
            brand_id: OpaqueId::new(f.brand_id),
            subscribe_mode: svc::mode_of(&f),
            fields: svc::fields_of(&f),
            list_id: f.list_id.map(OpaqueId::new),
            created_at: rfc3339(f.created_at),
            updated_at: rfc3339(f.updated_at),
            name: f.name,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FormList {
    pub forms: Vec<FormOut>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ConsentOut {
    /// Consent to storing and processing the submission (always true).
    pub processing: bool,
    /// Consent to marketing email.
    pub marketing: bool,
    /// RFC 3339.
    pub given_at: String,
    /// The consent wording shown to the person.
    pub text: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SubmissionOut {
    pub id: OpaqueId<FormSubmission>,
    pub form_id: OpaqueId<Form>,
    /// Lowercased.
    pub email: String,
    pub name: Option<String>,
    pub locale: Option<String>,
    /// Field name → value as validated against the form: text as strings,
    /// dates as `YYYY-MM-DD`, numbers and checkboxes as JSON numbers and
    /// booleans, multi-select as an array of option values.
    pub fields: serde_json::Value,
    pub message: Option<String>,
    pub consent: ConsentOut,
    pub page_url: Option<String>,
    pub referrer: Option<String>,
    /// Any of `source`, `medium`, `campaign`, `term` and `content`.
    pub utm: Option<serde_json::Value>,
    /// ISO 3166-1 alpha-2 country of the client IP, when known.
    pub country: Option<String>,
    /// Result of subscribing the submitter; null when the form did not
    /// subscribe them or the subscribe step has not finished.
    pub outcome: Option<SubscribeOutcome>,
    /// RFC 3339.
    pub created_at: String,
}

impl From<form_submissions::Model> for SubmissionOut {
    fn from(s: form_submissions::Model) -> Self {
        Self {
            id: OpaqueId::new(s.id),
            form_id: OpaqueId::new(s.form_id),
            outcome: svc::outcome_of(&s),
            consent: ConsentOut {
                processing: s.consent_processing,
                marketing: s.consent_marketing,
                given_at: rfc3339(s.consent_given_at),
                text: s.consent_text,
            },
            created_at: rfc3339(s.created_at),
            email: s.email,
            name: s.name,
            locale: s.locale,
            fields: s.fields,
            message: s.message,
            page_url: s.page_url,
            referrer: s.referrer,
            utm: s.utm,
            country: s.country,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SubmissionPage {
    pub submissions: Vec<SubmissionOut>,
    pub total: u64,
    pub offset: u64,
    pub has_more: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SubmitOut {
    /// The stored submission (the original one on an idempotent retry).
    pub submission: SubmissionOut,
    /// Result of subscribing the submitter; null when the form's mode did
    /// not subscribe them, or on a retry while the first attempt is still
    /// subscribing them.
    pub outcome: Option<SubscribeOutcome>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BrandArg {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FormArg {
    /// Opaque form id.
    pub form_id: OpaqueId<Form>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FormFields {
    /// At most 150 characters.
    pub name: String,
    /// List of the same brand to subscribe people to. Required unless
    /// subscribe_mode is `never`; with any other mode the key also needs
    /// subscribers:write and lists:read.
    pub list_id: Option<OpaqueId<List>>,
    /// When a submission subscribes the submitter.
    pub subscribe_mode: SubscribeMode,
    /// At most 50 fields, in display order. Names are unique
    /// (case-insensitive); `email`, `name`, `locale` and `message` are
    /// reserved. `select`, `radio` and `multi_select` need 1 to 100 options;
    /// other kinds take none. A `sync_to_list` field needs a list custom
    /// field of the same name (Date for `date`, Text otherwise).
    #[serde(default)]
    pub fields: Vec<FieldDef>,
}

impl From<FormFields> for svc::FormInput {
    fn from(f: FormFields) -> Self {
        Self {
            name: f.name,
            list_id: f.list_id.map(|id| id.raw()),
            subscribe_mode: f.subscribe_mode,
            fields: f.fields,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateFormArgs {
    pub brand_id: OpaqueId<Brand>,
    #[serde(flatten)]
    pub form: FormFields,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateFormArgs {
    pub form_id: OpaqueId<Form>,
    /// The full new definition (replaces the old one).
    #[serde(flatten)]
    pub form: FormFields,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubmissionsArgs {
    pub form_id: OpaqueId<Form>,
    /// Case-insensitive substring of email or name.
    pub search: Option<String>,
    pub offset: Option<u64>,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ConsentArg {
    /// Consent to storing and processing the submission. Must be true.
    pub processing: bool,
    /// Consent to marketing email. A `with_marketing_consent` form only
    /// subscribes when this is true.
    #[serde(default)]
    pub marketing: bool,
    /// When the person gave consent (RFC 3339).
    pub given_at: String,
    /// The consent wording shown to the person (at most 5000 characters).
    pub text: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SourceArg {
    /// Page the form was submitted from.
    pub page_url: Option<String>,
    /// Referrer of that page.
    pub referrer: Option<String>,
    pub utm_source: Option<String>,
    pub utm_medium: Option<String>,
    pub utm_campaign: Option<String>,
    pub utm_term: Option<String>,
    pub utm_content: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubmitFormArgs {
    pub form_id: OpaqueId<Form>,
    /// The submitter's email. At most 100 characters when the submission
    /// subscribes them, 254 otherwise.
    pub email: String,
    /// At most 150 characters; also set on the subscriber, cut to 100.
    pub name: Option<String>,
    /// Language tag such as `en` or `pt-BR`.
    pub locale: Option<String>,
    /// JSON object of field name → value, matching the form's fields.
    pub fields: Option<serde_json::Value>,
    /// Free-text message (at most 5000 characters).
    pub message: Option<String>,
    /// The consent the submitter gave.
    pub consent: ConsentArg,
    /// Page, referrer and UTM parameters (trimmed and cut to length).
    pub source: Option<SourceArg>,
    /// The submitter's IP address, used for the country.
    pub client_ip: Option<String>,
    /// Unique per form (at most 128 characters). A retry with the same key
    /// returns the stored submission without storing or subscribing again.
    pub idempotency_key: Option<String>,
}

impl SubmitFormArgs {
    fn into_input(self) -> Result<svc::SubmitInput, AppError> {
        let given_at = chrono::DateTime::parse_from_rfc3339(self.consent.given_at.trim())
            .map_err(|_| {
                AppError::validation("consent.givenAt", "Enter an RFC 3339 date and time")
            })?
            .timestamp();
        let src = self.source.unwrap_or_default();
        Ok(svc::SubmitInput {
            form_id: self.form_id.raw(),
            email: self.email,
            name: self.name,
            locale: self.locale,
            fields: self.fields,
            message: self.message,
            consent: svc::Consent {
                processing: self.consent.processing,
                marketing: self.consent.marketing,
                given_at,
                text: self.consent.text,
            },
            source: svc::SubmitSource {
                page_url: src.page_url,
                referrer: src.referrer,
                utm_source: src.utm_source,
                utm_medium: src.utm_medium,
                utm_campaign: src.utm_campaign,
                utm_term: src.utm_term,
                utm_content: src.utm_content,
            },
            client_ip: self.client_ip,
            idempotency_key: self.idempotency_key,
        })
    }
}

#[tool_router(router = forms_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_forms",
        description = "List the forms of a brand, by name.",
        title = "List forms",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_forms(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<FormList>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list(&self.state.db, &actor, a.brand_id.raw(), PageRequest::all())
            .await
            .map_err(err)?;
        Ok(Json(FormList {
            forms: page.items.into_iter().map(FormOut::from).collect(),
        }))
    }

    #[tool(
        name = "get_form",
        description = "Get one form with its field definitions.",
        title = "Get form",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_form(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<FormArg>,
    ) -> Result<Json<FormOut>, ErrorData> {
        let actor = actor(&parts)?;
        let f = svc::get(&self.state.db, &actor, a.form_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(f.into()))
    }

    #[tool(
        name = "create_form",
        description = "Create a form in a brand. Every submission is stored; subscribe_mode \
                       decides whether the submitter also joins list_id: `always`, \
                       `with_marketing_consent` or `never` (the only mode without a list).",
        title = "Create form",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_form(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateFormArgs>,
    ) -> Result<Json<FormOut>, ErrorData> {
        let actor = actor(&parts)?;
        let f = svc::create(&self.state.db, &actor, a.brand_id.raw(), a.form.into())
            .await
            .map_err(err)?;
        Ok(Json(f.into()))
    }

    #[tool(
        name = "update_form",
        description = "Replace the definition of a form. Stored submissions keep their values.",
        title = "Update form",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_form(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateFormArgs>,
    ) -> Result<Json<FormOut>, ErrorData> {
        let actor = actor(&parts)?;
        let f = svc::update(&self.state.db, &actor, a.form_id.raw(), a.form.into())
            .await
            .map_err(err)?;
        Ok(Json(f.into()))
    }

    #[tool(
        name = "delete_form",
        description = "Delete a form with all its submissions and the rules limited to it.",
        title = "Delete form",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_form(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<FormArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(&self.state.db, &actor, a.form_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "list_form_submissions",
        description = "Page through a form's stored submissions, newest first, with an optional \
                       search on email or name.",
        title = "List form submissions",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_form_submissions(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SubmissionsArgs>,
    ) -> Result<Json<SubmissionPage>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list_submissions(
            &self.state.db,
            &actor,
            a.form_id.raw(),
            a.search.as_deref(),
            PageRequest::new(a.offset.unwrap_or(0), a.limit.unwrap_or(50)),
        )
        .await
        .map_err(err)?;
        Ok(Json(SubmissionPage {
            has_more: page.has_next(),
            total: page.total,
            offset: page.offset,
            submissions: page.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "submit_form",
        description = "Store a submission to a form on a person's behalf and, when the form's \
                       subscribe_mode says so, subscribe them to its list (double opt-in, \
                       confirmation or thank-you email and `subscribe` rules apply; someone \
                       already subscribed only gets their name and synced fields updated). \
                       consent.processing must be true. Someone who unsubscribed from the \
                       list is only resubscribed with consent.marketing (outcome \
                       `unsubscribed` otherwise). Needs forms:write only: whoever bound the \
                       form to its list granted the right to subscribe through it. \
                       Everything is validated before anything is written. With an idempotency_key, a retry returns the \
                       stored submission instead of storing it again.",
        title = "Submit form",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn submit_form(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SubmitFormArgs>,
    ) -> Result<Json<SubmitOut>, ErrorData> {
        let actor = actor(&parts)?;
        let input = a.into_input().map_err(err)?;
        let base = public_base(&self.state.config);
        let (row, outcome) = svc::submit(&self.state.db, &actor, &base, input)
            .await
            .map_err(err)?;
        Ok(Json(SubmitOut {
            submission: row.into(),
            outcome,
        }))
    }
}
