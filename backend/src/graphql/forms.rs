//! Forms: types, `Query.form`, form mutations and `submitForm`. Forms are
//! listed through `Brand.forms`.

use async_graphql::{Context, Enum, InputObject, Json, Object, Result, SimpleObject};

use super::connection::{Args, Conn, paginate};
use super::context::{actor, db, state};
use super::lists::List;
use super::public::SubscribeOutcome;
use super::subscribers::Subscriber;
use crate::database::entities::{form_submissions, forms};
use crate::services::forms as svc;
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{
    Brand as BrandTag, Form as FormTag, FormSubmission as FormSubmissionTag, List as ListTag,
    OpaqueId,
};

fn ts(t: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(t, 0).unwrap_or_default()
}

/// When a submission subscribes the submitter to the form's list.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
pub enum FormSubscribeMode {
    /// Every submission subscribes the submitter.
    Always,
    /// Only submissions with `consent.marketing` subscribe.
    WithMarketingConsent,
    /// Submissions are stored; nobody is subscribed.
    Never,
}

impl From<svc::SubscribeMode> for FormSubscribeMode {
    fn from(m: svc::SubscribeMode) -> Self {
        match m {
            svc::SubscribeMode::Always => Self::Always,
            svc::SubscribeMode::WithMarketingConsent => Self::WithMarketingConsent,
            svc::SubscribeMode::Never => Self::Never,
        }
    }
}

impl From<FormSubscribeMode> for svc::SubscribeMode {
    fn from(m: FormSubscribeMode) -> Self {
        match m {
            FormSubscribeMode::Always => Self::Always,
            FormSubscribeMode::WithMarketingConsent => Self::WithMarketingConsent,
            FormSubscribeMode::Never => Self::Never,
        }
    }
}

/// Type of a form field's value.
#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
pub enum FormFieldKind {
    /// One line of text (a string), at most 2000 characters.
    Text,
    /// Multi-line text (a string), at most 10000 characters.
    LongText,
    /// An email address, stored lowercased.
    Email,
    /// A phone number (a string): digits, spaces and `+-()`, 5 to 40
    /// characters.
    Phone,
    /// A number (JSON number or numeric string), stored as a JSON number.
    Number,
    /// An absolute http(s) URL.
    Url,
    /// A calendar date, sent as `YYYY-MM-DD` or a Unix epoch and stored as
    /// `YYYY-MM-DD`.
    Date,
    /// A single yes/no checkbox: a JSON boolean. A required checkbox must be
    /// `true`, like HTML `required`.
    Checkbox,
    /// One of the field's option values (exact match), shown as a dropdown.
    Select,
    /// One of the field's option values (exact match), shown as radio
    /// buttons.
    Radio,
    /// Any of the field's options: a JSON array of distinct option values.
    /// Exported to CSV joined with `; `.
    MultiSelect,
}

macro_rules! kinds {
    ($($v:ident),*) => {
        impl From<svc::FieldKind> for FormFieldKind {
            fn from(k: svc::FieldKind) -> Self {
                match k { $(svc::FieldKind::$v => Self::$v),* }
            }
        }

        impl From<FormFieldKind> for svc::FieldKind {
            fn from(k: FormFieldKind) -> Self {
                match k { $(FormFieldKind::$v => Self::$v),* }
            }
        }
    };
}

kinds!(
    Text,
    LongText,
    Email,
    Phone,
    Number,
    Url,
    Date,
    Checkbox,
    Select,
    Radio,
    MultiSelect
);

/// A choice of a SELECT, RADIO or MULTI_SELECT field.
#[derive(SimpleObject)]
pub struct FormFieldOption {
    /// The value submitted and stored.
    pub value: String,
    /// Text shown for the choice; null means show the value.
    pub label: Option<String>,
}

/// A field of a form. Submissions send its value under `fields.<name>`.
#[derive(SimpleObject)]
pub struct FormField {
    /// Key of the value in a submission's `fields`.
    pub name: String,
    /// Human-readable label.
    pub label: Option<String>,
    /// Type of the value.
    pub kind: FormFieldKind,
    /// Submissions without a value (missing, null, an empty string or an
    /// empty array) are rejected, and a required CHECKBOX must be true.
    pub required: bool,
    /// Help text shown with the field.
    pub hint: Option<String>,
    /// Placeholder shown in an empty input.
    pub placeholder: Option<String>,
    /// The choices of a SELECT, RADIO or MULTI_SELECT field; empty for other
    /// kinds.
    pub options: Vec<FormFieldOption>,
    /// When the submission subscribes, the value is copied to the list's
    /// custom field of the same name (DATE to a Date field, every other kind
    /// to a Text field; MULTI_SELECT choices joined with `, `).
    pub sync_to_list: bool,
}

impl From<svc::FieldDef> for FormField {
    fn from(f: svc::FieldDef) -> Self {
        Self {
            name: f.name,
            label: f.label,
            kind: f.kind.into(),
            required: f.required,
            hint: f.hint,
            placeholder: f.placeholder,
            options: f
                .options
                .into_iter()
                .map(|o| FormFieldOption {
                    value: o.value,
                    label: o.label,
                })
                .collect(),
            sync_to_list: f.sync_to_list,
        }
    }
}

pub struct Form(pub forms::Model);

/// A form of a brand. Every submission is stored; subscribing the submitter
/// to the form's list depends on `subscribeMode`.
#[Object]
impl Form {
    /// Pass this to `submitForm` as `formId`.
    async fn id(&self) -> OpaqueId<FormTag> {
        OpaqueId::new(self.0.id)
    }

    /// Name shown in the app.
    async fn name(&self) -> &str {
        &self.0.name
    }

    /// The list submitters are subscribed to. Null when the form has none,
    /// its list was deleted, or the caller cannot read lists.
    async fn list(&self, ctx: &Context<'_>) -> Result<Option<List>> {
        Ok(svc::list_of(db(ctx), actor(ctx)?, &self.0).await?.map(List))
    }

    /// When a submission subscribes the submitter.
    async fn subscribe_mode(&self) -> FormSubscribeMode {
        svc::mode_of(&self.0).into()
    }

    /// The form's fields, in order.
    async fn fields(&self) -> Vec<FormField> {
        svc::fields_of(&self.0)
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// When the form was created.
    async fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        ts(self.0.created_at)
    }

    /// When the form's definition last changed.
    async fn updated_at(&self) -> chrono::DateTime<chrono::Utc> {
        ts(self.0.updated_at)
    }

    /// Number of stored submissions.
    async fn submission_count(&self, ctx: &Context<'_>) -> Result<i64> {
        Ok(svc::count_submissions(db(ctx), actor(ctx)?, self.0.id).await? as i64)
    }

    /// Stored submissions, newest first. `search` matches email or name.
    async fn submissions(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<FormSubmission>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let form_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(
                    svc::list_submissions(db, actor, form_id, search.as_deref(), page)
                        .await?
                        .map(FormSubmission),
                )
            }
        })
        .await
    }
}

/// The consent recorded with a submission.
#[derive(SimpleObject)]
pub struct FormConsent {
    /// Consent to storing and processing the submission (always true).
    pub processing: bool,
    /// Consent to marketing email.
    pub marketing: bool,
    /// When the consent was given.
    pub given_at: chrono::DateTime<chrono::Utc>,
    /// The consent wording shown to the person.
    pub text: Option<String>,
}

pub struct FormSubmission(pub form_submissions::Model);

/// One stored submission of a form.
#[Object]
impl FormSubmission {
    /// Identifier of the stored submission.
    async fn id(&self) -> OpaqueId<FormSubmissionTag> {
        OpaqueId::new(self.0.id)
    }

    /// The form, or null when the caller cannot read forms.
    async fn form(&self, ctx: &Context<'_>) -> Result<Option<Form>> {
        Ok(svc::form_of(db(ctx), actor(ctx)?, &self.0).await?.map(Form))
    }

    /// Lowercased email address.
    async fn email(&self) -> &str {
        &self.0.email
    }

    /// The submitter's name, when given.
    async fn name(&self) -> Option<&str> {
        self.0.name.as_deref()
    }

    /// Language tag sent with the submission, e.g. `en` or `pt-BR`.
    async fn locale(&self) -> Option<&str> {
        self.0.locale.as_deref()
    }

    /// Field name → value, as validated against the form: text as strings,
    /// dates as `YYYY-MM-DD`, numbers and checkboxes as JSON numbers and
    /// booleans, MULTI_SELECT as an array of option values.
    async fn fields(&self) -> Json<serde_json::Value> {
        Json(self.0.fields.clone())
    }

    /// Free-text message.
    async fn message(&self) -> Option<&str> {
        self.0.message.as_deref()
    }

    /// The consent given with the submission.
    async fn consent(&self) -> FormConsent {
        FormConsent {
            processing: self.0.consent_processing,
            marketing: self.0.consent_marketing,
            given_at: ts(self.0.consent_given_at),
            text: self.0.consent_text.clone(),
        }
    }

    /// Page the form was submitted from.
    async fn page_url(&self) -> Option<&str> {
        self.0.page_url.as_deref()
    }

    /// Referrer of that page.
    async fn referrer(&self) -> Option<&str> {
        self.0.referrer.as_deref()
    }

    /// UTM parameters: an object with any of `source`, `medium`,
    /// `campaign`, `term` and `content`.
    async fn utm(&self) -> Option<Json<serde_json::Value>> {
        self.0.utm.clone().map(Json)
    }

    /// ISO 3166-1 alpha-2 country of the client IP, when known.
    async fn country(&self) -> Option<&str> {
        self.0.country.as_deref()
    }

    /// The subscriber the submission created or updated. Null when nobody
    /// was subscribed, the subscriber was deleted, or the caller cannot read
    /// subscribers.
    async fn subscriber(&self, ctx: &Context<'_>) -> Result<Option<Subscriber>> {
        Ok(svc::subscriber_of(db(ctx), actor(ctx)?, &self.0)
            .await?
            .map(Subscriber))
    }

    /// Result of subscribing the submitter; null when the form did not
    /// subscribe them or the subscribe step has not finished.
    async fn outcome(&self) -> Option<SubscribeOutcome> {
        svc::outcome_of(&self.0).map(Into::into)
    }

    /// When the submission was stored.
    async fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        ts(self.0.created_at)
    }
}

/// Result of `submitForm`.
#[derive(SimpleObject)]
pub struct SubmitFormResult {
    /// The stored submission (the original one on an idempotent retry).
    pub submission: FormSubmission,
    /// Result of subscribing the submitter; null when the form's mode did
    /// not subscribe them, or on a retry while the first attempt is still
    /// subscribing them.
    pub outcome: Option<SubscribeOutcome>,
}

/// A choice of a SELECT, RADIO or MULTI_SELECT field.
#[derive(InputObject)]
pub struct FormFieldOptionInput {
    /// The value submitted and stored: at most 100 characters, unique within
    /// the field (case-sensitive).
    pub value: String,
    /// Text shown for the choice, at most 150 characters (defaults to the
    /// value).
    pub label: Option<String>,
}

/// A form field definition.
#[derive(InputObject)]
pub struct FormFieldInput {
    /// Key of the value in submissions: letters, digits and most
    /// punctuation except `:`, `[`, `]`; unique (case-insensitive). `email`,
    /// `name`, `locale` and `message` are reserved.
    pub name: String,
    /// Human-readable label (at most 200 characters).
    pub label: Option<String>,
    /// Type of the value.
    pub kind: FormFieldKind,
    /// Reject submissions without a value (missing, null, an empty string or
    /// an empty array); a required CHECKBOX must be true.
    #[graphql(default)]
    pub required: bool,
    /// Help text shown with the field (at most 500 characters).
    pub hint: Option<String>,
    /// Placeholder shown in an empty input (at most 150 characters).
    pub placeholder: Option<String>,
    /// Choices, required for SELECT, RADIO and MULTI_SELECT (1 to 100) and
    /// not allowed for other kinds.
    #[graphql(default)]
    pub options: Vec<FormFieldOptionInput>,
    /// Copy the value to the list's custom field of the same name when the
    /// submission subscribes. The list must have that field (DATE needs a
    /// Date field; every other kind a Text field).
    #[graphql(default)]
    pub sync_to_list: bool,
}

impl From<FormFieldInput> for svc::FieldDef {
    fn from(f: FormFieldInput) -> Self {
        Self {
            name: f.name,
            label: f.label,
            kind: f.kind.into(),
            required: f.required,
            hint: f.hint,
            placeholder: f.placeholder,
            options: f
                .options
                .into_iter()
                .map(|o| svc::FieldOption {
                    value: o.value,
                    label: o.label,
                })
                .collect(),
            sync_to_list: f.sync_to_list,
        }
    }
}

/// A form's full definition (create and replace).
#[derive(InputObject)]
pub struct FormInput {
    /// At most 150 characters.
    pub name: String,
    /// List of the form's brand to subscribe people to. Required unless the
    /// mode is NEVER. With any other mode the caller also needs
    /// `subscribers:write` and `lists:read` (FORBIDDEN otherwise): binding
    /// the list is what lets `submitForm` subscribe people with only
    /// `forms:write`.
    pub list_id: Option<OpaqueId<ListTag>>,
    /// When a submission subscribes the submitter.
    pub subscribe_mode: FormSubscribeMode,
    /// At most 50 fields, in display order.
    #[graphql(default)]
    pub fields: Vec<FormFieldInput>,
}

impl From<FormInput> for svc::FormInput {
    fn from(i: FormInput) -> Self {
        Self {
            name: i.name,
            list_id: i.list_id.map(|id| id.raw()),
            subscribe_mode: i.subscribe_mode.into(),
            fields: i.fields.into_iter().map(Into::into).collect(),
        }
    }
}

/// Consent given with a submission.
#[derive(InputObject)]
pub struct FormConsentInput {
    /// Consent to storing and processing the submission. Must be true.
    pub processing: bool,
    /// Consent to marketing email. A WITH_MARKETING_CONSENT form only
    /// subscribes when this is true.
    pub marketing: bool,
    /// When the person gave consent.
    pub given_at: chrono::DateTime<chrono::Utc>,
    /// The consent wording shown to the person (at most 5000 characters).
    pub text: Option<String>,
}

/// Where a submission came from. Values are trimmed and cut to length
/// (page URL 2000 characters, the rest 500), never rejected.
#[derive(InputObject, Default)]
pub struct FormSourceInput {
    /// Page the form was submitted from; also stored as the subscriber's
    /// referrer.
    pub page_url: Option<String>,
    /// Referrer of that page.
    pub referrer: Option<String>,
    /// `utm_source` of the page URL.
    pub utm_source: Option<String>,
    /// `utm_medium` of the page URL.
    pub utm_medium: Option<String>,
    /// `utm_campaign` of the page URL.
    pub utm_campaign: Option<String>,
    /// `utm_term` of the page URL.
    pub utm_term: Option<String>,
    /// `utm_content` of the page URL.
    pub utm_content: Option<String>,
}

/// A submission, posted by a server on the submitter's behalf with an API
/// key.
#[derive(InputObject)]
pub struct SubmitFormInput {
    /// The form to submit to.
    pub form_id: OpaqueId<FormTag>,
    /// The submitter's email; trimmed and lowercased. At most 100 characters
    /// when the submission subscribes them, 254 otherwise.
    pub email: String,
    /// At most 150 characters; also set on the subscriber, cut to 100.
    pub name: Option<String>,
    /// Language tag such as `en` or `pt-BR` (at most 35 characters). Copied
    /// to the list's `locale` Text field when it has one.
    pub locale: Option<String>,
    /// JSON object of field name → value. Unknown names, missing required
    /// fields and values of the wrong type fail with VALIDATION and
    /// `extensions.field = "fields.<name>"`.
    pub fields: Option<Json<serde_json::Value>>,
    /// Free-text message (at most 5000 characters).
    pub message: Option<String>,
    /// The consent the submitter gave; `processing` must be true.
    pub consent: FormConsentInput,
    /// Page, referrer and UTM parameters of the submission.
    pub source: Option<FormSourceInput>,
    /// The submitter's IP address, used for the country and stored under the
    /// install's IP storage policy.
    pub client_ip: Option<String>,
    /// Unique per form (at most 128 characters). A retry with the same key
    /// returns the stored submission without storing or subscribing again.
    pub idempotency_key: Option<String>,
}

impl From<SubmitFormInput> for svc::SubmitInput {
    fn from(i: SubmitFormInput) -> Self {
        let src = i.source.unwrap_or_default();
        Self {
            form_id: i.form_id.raw(),
            email: i.email,
            name: i.name,
            locale: i.locale,
            fields: i.fields.map(|j| j.0),
            message: i.message,
            consent: svc::Consent {
                processing: i.consent.processing,
                marketing: i.consent.marketing,
                given_at: i.consent.given_at.timestamp(),
                text: i.consent.text,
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
            client_ip: i.client_ip,
            idempotency_key: i.idempotency_key,
        }
    }
}

#[derive(Default)]
pub struct FormsQuery;

#[Object]
impl FormsQuery {
    /// A form by id; null when it does not exist or is not visible.
    async fn form(&self, ctx: &Context<'_>, id: OpaqueId<FormTag>) -> Result<Option<Form>> {
        match svc::get(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(f) => Ok(Some(Form(f))),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[derive(Default)]
pub struct FormsMutation;

#[Object]
impl FormsMutation {
    /// Create a form in a brand (`forms:write`).
    async fn create_form(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        input: FormInput,
    ) -> Result<Form> {
        let f = svc::create(db(ctx), actor(ctx)?, brand_id.raw(), input.into()).await?;
        Ok(Form(f))
    }

    /// Replace a form's definition (`forms:write`). Stored submissions keep
    /// their values.
    async fn update_form(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<FormTag>,
        input: FormInput,
    ) -> Result<Form> {
        let f = svc::update(db(ctx), actor(ctx)?, id.raw(), input.into()).await?;
        Ok(Form(f))
    }

    /// Delete a form and all its submissions (`forms:write`).
    async fn delete_form(&self, ctx: &Context<'_>, id: OpaqueId<FormTag>) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }

    /// Store a submission and, when the form's mode says so, subscribe the
    /// submitter to its list through the normal pipeline (double opt-in,
    /// confirmation or thank-you email, `subscribe` rules). Someone already
    /// subscribed gets their name and synced fields updated, and no email.
    /// Everything is validated before anything is written.
    ///
    /// Submissions are server-to-server: your backend receives the person's
    /// form and calls this with an API key that has `forms:write`. Any other
    /// caller, including a signed-in browser session, gets FORBIDDEN. There
    /// is no public endpoint, hosted page or embed for forms.
    ///
    /// The key needs no `subscribers:write`: the authority to subscribe
    /// people through the form was granted by whoever bound it to its list,
    /// as with a public signup form. Someone who unsubscribed from the list
    /// is only resubscribed when `consent.marketing` is true; otherwise the
    /// outcome is UNSUBSCRIBED.
    async fn submit_form(
        &self,
        ctx: &Context<'_>,
        input: SubmitFormInput,
    ) -> Result<SubmitFormResult> {
        let app_url = crate::services::public::public_base(&state(ctx).config);
        let (row, outcome) = svc::submit(db(ctx), actor(ctx)?, &app_url, input.into()).await?;
        Ok(SubmitFormResult {
            submission: FormSubmission(row),
            outcome: outcome.map(Into::into),
        })
    }
}
