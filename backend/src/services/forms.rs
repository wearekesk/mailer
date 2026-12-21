//! Forms: brand-scoped forms and the submissions posted to them.
//!
//! Every submission is stored. Subscribing the submitter to the form's list
//! is a side effect governed by [`SubscribeMode`] and goes through
//! [`subscribers::subscribe`](crate::services::subscribers::subscribe), so
//! double opt-in, the confirmation / thank-you emails and `subscribe` rules
//! all apply. A resubmission by someone already subscribed only refreshes
//! their name and synced fields
//! ([`update_from_form`](crate::services::subscribers::update_from_form)).
//!
//! Operations take the calling [`Actor`]: `forms:*` scopes plus brand
//! ownership through [`authz`]; forms of other accounts are NOT_FOUND.

use std::collections::HashSet;

use schemars::JsonSchema;
use sea_orm::sea_query::{Expr, Func};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait,
    DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, SqlErr,
    TransactionTrait,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use crate::auth::{Actor, ActorKind, Scope};
use crate::database::entities::{form_submissions as fs, forms, lists, subscribers};
use crate::services::authz;
use crate::services::lists::{
    CustomField, CustomFieldType, custom_fields_of, like_contains, merge_values,
    validate_field_name,
};
use crate::services::pagination::{self, Page, PageRequest};
use crate::services::subscribers::{self as subs, Source, SubscribeOutcome, SubscribeParams};
use crate::utils::errors::{AppError, AppResult};

pub const MAX_NAME: usize = 150;
pub const MAX_FIELDS: usize = 50;
pub const MAX_LABEL: usize = 200;
pub const MAX_HINT: usize = 500;
pub const MAX_PLACEHOLDER: usize = 150;
pub const MAX_OPTIONS: usize = 100;
pub const MAX_OPTION_VALUE: usize = 100;
pub const MAX_OPTION_LABEL: usize = 150;
pub const MAX_VALUE: usize = 2000;
pub const MAX_LONG_TEXT: usize = 10000;
pub const MAX_MESSAGE: usize = 5000;
pub const MAX_LOCALE: usize = 35;
pub const MAX_PAGE_URL: usize = 2000;
pub const MAX_REFERRER: usize = 500;
/// `subscribers.email` and `subscribers.name` hold 100 characters.
pub const MAX_SUBSCRIBER_EMAIL: usize = 100;
pub const MAX_SUBSCRIBER_NAME: usize = 100;
pub const MAX_UTM: usize = 500;
pub const MAX_CONSENT_TEXT: usize = 5000;
pub const MAX_IDEMPOTENCY_KEY: usize = 128;
/// Top-level submission inputs, so no form field may use these names.
pub const RESERVED: [&str; 4] = ["email", "name", "locale", "message"];

/// When a submission subscribes the submitter to the form's list (stored in
/// `forms.subscribe_mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubscribeMode {
    /// Every submission subscribes.
    Always,
    /// Only submissions with marketing consent subscribe.
    WithMarketingConsent,
    /// Submissions are stored; nobody is subscribed.
    Never,
}

impl SubscribeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::WithMarketingConsent => "with_marketing_consent",
            Self::Never => "never",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "always" => Self::Always,
            "with_marketing_consent" => Self::WithMarketingConsent,
            "never" => Self::Never,
            _ => return None,
        })
    }
}

/// Type of a form field's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// One line of text (a string), at most 2000 characters.
    Text,
    /// Multi-line text (a string), at most 10000 characters.
    LongText,
    /// An email address (a string), stored lowercased.
    Email,
    /// A phone number (a string): digits, spaces and `+-()`, 5 to 40
    /// characters.
    Phone,
    /// A number (a JSON number or a string that parses as one), stored as a
    /// JSON number.
    Number,
    /// An absolute http(s) URL (a string).
    Url,
    /// A calendar date: `YYYY-MM-DD` or a Unix epoch, stored as `YYYY-MM-DD`.
    Date,
    /// A single yes/no checkbox: a JSON boolean. A required checkbox must be
    /// `true`, like HTML `required`.
    Checkbox,
    /// One of the field's option values (exact match), as a dropdown.
    Select,
    /// One of the field's option values (exact match), as radio buttons.
    Radio,
    /// Any of the field's options: a JSON array of distinct option values.
    MultiSelect,
}

impl FieldKind {
    /// Kinds whose values come from the field's options.
    pub fn has_options(self) -> bool {
        matches!(self, Self::Select | Self::Radio | Self::MultiSelect)
    }
}

/// A choice of a SELECT, RADIO or MULTI_SELECT field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FieldOption {
    /// The value submitted and stored.
    pub value: String,
    /// Text shown for the choice (defaults to the value).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// One field of a form (stored in `forms.fields_def`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FieldDef {
    /// Key of the value in a submission's `fields`.
    pub name: String,
    /// Human-readable label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub kind: FieldKind,
    /// A submission without a value is rejected.
    #[serde(default)]
    pub required: bool,
    /// Help text shown with the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Placeholder shown in an empty input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The choices of a SELECT, RADIO or MULTI_SELECT field; empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<FieldOption>,
    /// Copy the value to the list's custom field of the same name when the
    /// submission subscribes (DATE to a Date field, every other kind to a
    /// Text field).
    #[serde(default)]
    pub sync_to_list: bool,
}

/// A form's definition (create and replace).
#[derive(Debug, Clone)]
pub struct FormInput {
    pub name: String,
    pub list_id: Option<i32>,
    pub subscribe_mode: SubscribeMode,
    pub fields: Vec<FieldDef>,
}

/// The stored mode; unknown values subscribe nobody.
pub fn mode_of(form: &forms::Model) -> SubscribeMode {
    SubscribeMode::parse(&form.subscribe_mode).unwrap_or(SubscribeMode::Never)
}

pub fn fields_of(form: &forms::Model) -> Vec<FieldDef> {
    serde_json::from_value(form.fields_def.clone()).unwrap_or_default()
}

/// `outcome` of a stored submission whose planned subscribe has not run.
const PENDING: &str = "pending";
/// `outcome` while one caller runs the planned subscribe (see [`claim`]).
const PROCESSING: &str = "processing";

/// The stored subscribe outcome of a submission; `None` when no subscribe
/// was planned or it has not finished (the internal `pending` and
/// `processing` states are never exposed).
pub fn outcome_of(s: &fs::Model) -> Option<SubscribeOutcome> {
    match s.outcome.as_deref() {
        None | Some(PENDING | PROCESSING) => None,
        Some(v) => serde_json::from_value(Json::String(v.to_string())).ok(),
    }
}

fn outcome_str(o: SubscribeOutcome) -> Option<String> {
    serde_json::to_value(o)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
}

// ── Save-time validation (pure) ─────────────────────────────────────────────

fn clean_form_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::validation("name", "Form name is required"));
    }
    if name.chars().count() > MAX_NAME {
        return Err(AppError::validation(
            "name",
            format!("Form name must be at most {MAX_NAME} characters"),
        ));
    }
    Ok(name.to_string())
}

/// Check and normalise the options of field `i`.
fn validate_options(
    i: usize,
    kind: FieldKind,
    options: Vec<FieldOption>,
) -> AppResult<Vec<FieldOption>> {
    let at = format!("fields.{i}.options");
    if !kind.has_options() {
        if !options.is_empty() {
            return Err(AppError::validation(
                at,
                "Only SELECT, RADIO and MULTI_SELECT fields have options",
            ));
        }
        return Ok(options);
    }
    if options.is_empty() {
        return Err(AppError::validation(at, "Add at least one option"));
    }
    if options.len() > MAX_OPTIONS {
        return Err(AppError::validation(
            at,
            format!("A field can have at most {MAX_OPTIONS} options"),
        ));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(options.len());
    for (j, o) in options.into_iter().enumerate() {
        let vat = format!("fields.{i}.options.{j}.value");
        let value = o.value.trim().to_string();
        if value.is_empty() {
            return Err(AppError::validation(vat, "Option values are required"));
        }
        if value.chars().count() > MAX_OPTION_VALUE {
            return Err(AppError::validation(
                vat,
                format!("Option values must be at most {MAX_OPTION_VALUE} characters"),
            ));
        }
        // The list stores custom-field values joined with `%s%`.
        if value.contains("%s%") {
            return Err(AppError::validation(
                vat,
                "Option values may not contain %s%",
            ));
        }
        if !seen.insert(value.clone()) {
            return Err(AppError::validation(vat, "Option values must be unique"));
        }
        let label = clean_text(
            &format!("fields.{i}.options.{j}.label"),
            o.label,
            MAX_OPTION_LABEL,
        )?;
        out.push(FieldOption { value, label });
    }
    Ok(out)
}

/// Check and normalise field definitions. Errors name the offending row
/// (`fields.<index>.name`, `fields.<index>.label`, `fields.<index>.options`
/// …).
pub fn validate_defs(fields: Vec<FieldDef>) -> AppResult<Vec<FieldDef>> {
    if fields.len() > MAX_FIELDS {
        return Err(AppError::validation(
            "fields",
            format!("A form can have at most {MAX_FIELDS} fields"),
        ));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(fields.len());
    for (i, f) in fields.into_iter().enumerate() {
        let at = format!("fields.{i}.name");
        let trimmed = f.name.trim();
        if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(trimmed)) {
            return Err(AppError::validation(
                at,
                "email, name, locale and message are reserved field names",
            ));
        }
        let name = validate_field_name(trimmed).map_err(|e| match e {
            AppError::Validation { message, .. } => AppError::validation(&at, message),
            other => other,
        })?;
        if !seen.insert(name.to_lowercase()) {
            return Err(AppError::validation(at, "Field names must be unique"));
        }
        let label = clean_text(&format!("fields.{i}.label"), f.label, MAX_LABEL)?;
        let hint = clean_text(&format!("fields.{i}.hint"), f.hint, MAX_HINT)?;
        let placeholder = clean_text(
            &format!("fields.{i}.placeholder"),
            f.placeholder,
            MAX_PLACEHOLDER,
        )?;
        let options = validate_options(i, f.kind, f.options)?;
        out.push(FieldDef {
            name,
            label,
            kind: f.kind,
            required: f.required,
            hint,
            placeholder,
            options,
            sync_to_list: f.sync_to_list,
        });
    }
    Ok(out)
}

fn compatible(kind: FieldKind, list: CustomFieldType) -> bool {
    (kind == FieldKind::Date) == (list == CustomFieldType::Date)
}

/// The list field a synced form field writes to, when it exists with a
/// compatible type.
fn list_field_for<'a>(def: &FieldDef, list_fields: &'a [CustomField]) -> Option<&'a CustomField> {
    list_fields
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(&def.name) && compatible(def.kind, c.kind))
}

/// Every `sync_to_list` field must match a custom field of the list
/// (`list_fields` is `None` when the form has no list).
pub fn check_sync(defs: &[FieldDef], list_fields: Option<&[CustomField]>) -> AppResult<()> {
    for d in defs.iter().filter(|d| d.sync_to_list) {
        let at = format!("fields.{}", d.name);
        let Some(lf) = list_fields else {
            return Err(AppError::validation(
                at,
                "Choose a list to sync this field to",
            ));
        };
        if list_field_for(d, lf).is_none() {
            let want = if d.kind == FieldKind::Date {
                "Date"
            } else {
                "Text"
            };
            return Err(AppError::validation(
                at,
                format!("The list has no {want} field named {}", d.name),
            ));
        }
    }
    Ok(())
}

/// Validate `input` against `brand_id`; returns the clean name and fields.
/// Binding a subscribing form to a list needs `subscribers:write` and
/// `lists:read` on top of `forms:write` (FORBIDDEN otherwise): `submit`
/// then subscribes on that authority with `forms:write` alone, like a
/// public signup form.
async fn validate<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: FormInput,
) -> AppResult<(String, Vec<FieldDef>)> {
    if input.list_id.is_some() && input.subscribe_mode != SubscribeMode::Never {
        actor.require_all(&[Scope::SubscribersWrite, Scope::ListsRead])?;
    }
    let name = clean_form_name(&input.name)?;
    let fields = validate_defs(input.fields)?;
    let list = match input.list_id {
        Some(id) => {
            authz::lists_in_brand(db, brand_id, &[id]).await?;
            lists::Entity::find_by_id(id).one(db).await?
        }
        None => None,
    };
    if input.subscribe_mode != SubscribeMode::Never && list.is_none() {
        return Err(AppError::validation(
            "listId",
            "Choose a list to subscribe people to, or set the mode to never",
        ));
    }
    let list_fields = list.as_ref().map(custom_fields_of);
    check_sync(&fields, list_fields.as_deref())?;
    Ok((name, fields))
}

fn defs_json(fields: &[FieldDef]) -> AppResult<Json> {
    serde_json::to_value(fields).map_err(|e| AppError::Internal(e.to_string()))
}

// ── CRUD ────────────────────────────────────────────────────────────────────

/// Forms of a brand, by name.
pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<forms::Model>> {
    actor.require(Scope::FormsRead)?;
    authz::brand(db, actor, brand_id).await?;
    let select = forms::Entity::find()
        .filter(forms::Column::BrandId.eq(brand_id))
        .order_by_asc(Func::lower(Expr::col((forms::Entity, forms::Column::Name))))
        .order_by_asc(forms::Column::Id);
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<forms::Model> {
    actor.require(Scope::FormsRead)?;
    authz::form(db, actor, id).await
}

pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: FormInput,
) -> AppResult<forms::Model> {
    actor.require(Scope::FormsWrite)?;
    authz::brand(db, actor, brand_id).await?;
    let (list_id, mode) = (input.list_id, input.subscribe_mode);
    let (name, fields) = validate(db, actor, brand_id, input).await?;
    let now = chrono::Utc::now().timestamp();
    Ok(forms::ActiveModel {
        brand_id: Set(brand_id),
        name: Set(name),
        list_id: Set(list_id),
        subscribe_mode: Set(mode.as_str().to_string()),
        fields_def: Set(defs_json(&fields)?),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Replace a form's definition. Stored submissions keep their values.
pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    input: FormInput,
) -> AppResult<forms::Model> {
    actor.require(Scope::FormsWrite)?;
    let row = authz::form(db, actor, id).await?;
    let (list_id, mode) = (input.list_id, input.subscribe_mode);
    let (name, fields) = validate(db, actor, row.brand_id, input).await?;
    let mut active: forms::ActiveModel = row.into();
    active.name = Set(name);
    active.list_id = Set(list_id);
    active.subscribe_mode = Set(mode.as_str().to_string());
    active.fields_def = Set(defs_json(&fields)?);
    active.updated_at = Set(chrono::Utc::now().timestamp());
    Ok(active.update(db).await?)
}

/// Delete a form with its submissions and the rules limited to it,
/// atomically.
pub async fn delete(db: &DatabaseConnection, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Scope::FormsWrite)?;
    authz::form(db, actor, id).await?;
    let txn = db.begin().await?;
    crate::services::rules::delete_for_form(&txn, id).await?;
    fs::Entity::delete_many()
        .filter(fs::Column::FormId.eq(id))
        .exec(&txn)
        .await?;
    forms::Entity::delete_by_id(id).exec(&txn).await?;
    txn.commit().await?;
    Ok(())
}

/// The form's list, if set and visible to `actor` (needs `lists:read`).
pub async fn list_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    form: &forms::Model,
) -> AppResult<Option<lists::Model>> {
    let Some(id) = form.list_id else {
        return Ok(None);
    };
    match crate::services::lists::get(db, actor, id).await {
        Ok(l) => Ok(Some(l)),
        Err(AppError::NotFound(_) | AppError::Forbidden) => Ok(None),
        Err(e) => Err(e),
    }
}

// ── Cascades (internal; callers own the transaction) ────────────────────────

/// Forms whose list is deleted keep collecting submissions but subscribe
/// nobody.
pub(crate) async fn detach_lists<C: ConnectionTrait>(db: &C, list_ids: &[i32]) -> AppResult<()> {
    if list_ids.is_empty() {
        return Ok(());
    }
    forms::Entity::update_many()
        .col_expr(forms::Column::ListId, Expr::value(Option::<i32>::None))
        .col_expr(
            forms::Column::SubscribeMode,
            Expr::value(SubscribeMode::Never.as_str()),
        )
        .filter(forms::Column::ListId.is_in(list_ids.iter().copied()))
        .exec(db)
        .await?;
    Ok(())
}

/// Every form and submission of a brand (brand delete).
pub(crate) async fn delete_for_brand<C: ConnectionTrait>(db: &C, brand_id: i32) -> AppResult<()> {
    fs::Entity::delete_many()
        .filter(fs::Column::BrandId.eq(brand_id))
        .exec(db)
        .await?;
    forms::Entity::delete_many()
        .filter(forms::Column::BrandId.eq(brand_id))
        .exec(db)
        .await?;
    Ok(())
}

/// A person's submissions to a brand's forms (data deletion).
pub(crate) async fn delete_submissions_by_email<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    email: &str,
) -> AppResult<u64> {
    Ok(fs::Entity::delete_many()
        .filter(fs::Column::BrandId.eq(brand_id))
        .filter(fs::Column::Email.eq(email.trim().to_lowercase()))
        .exec(db)
        .await?
        .rows_affected)
}

// ── Submissions ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct Consent {
    /// Consent to storing and processing the submission; required.
    pub processing: bool,
    /// Consent to marketing email.
    pub marketing: bool,
    /// Unix seconds.
    pub given_at: i64,
    /// The consent wording shown to the person.
    pub text: Option<String>,
}

/// Where the submission came from.
#[derive(Debug, Clone, Default)]
pub struct SubmitSource {
    pub page_url: Option<String>,
    pub referrer: Option<String>,
    pub utm_source: Option<String>,
    pub utm_medium: Option<String>,
    pub utm_campaign: Option<String>,
    pub utm_term: Option<String>,
    pub utm_content: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SubmitInput {
    pub form_id: i32,
    pub email: String,
    pub name: Option<String>,
    pub locale: Option<String>,
    /// JSON object of field name → value.
    pub fields: Option<Json>,
    pub message: Option<String>,
    pub consent: Consent,
    pub source: SubmitSource,
    /// The submitter's IP, as seen by the calling server.
    pub client_ip: Option<String>,
    /// Retries with the same key return the stored submission.
    pub idempotency_key: Option<String>,
}

fn field_error(def: &FieldDef, message: impl Into<String>) -> AppError {
    AppError::validation(format!("fields.{}", def.name), message)
}

fn parse_date(v: &str) -> Option<chrono::NaiveDate> {
    if let Ok(epoch) = v.parse::<i64>() {
        return chrono::DateTime::from_timestamp(epoch, 0).map(|d| d.date_naive());
    }
    chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").ok()
}

/// Separator of MULTI_SELECT values in a list custom field.
const LIST_SEP: &str = ", ";
/// Separator of MULTI_SELECT values in a CSV cell.
const CSV_SEP: &str = "; ";

/// A stored value as text: strings as is, booleans as `true` / `false`,
/// MULTI_SELECT values joined with `sep`.
fn value_text(v: &Json, sep: &str) -> String {
    match v {
        Json::Null => String::new(),
        Json::String(s) => s.clone(),
        Json::Array(items) => items
            .iter()
            .map(|i| value_text(i, sep))
            .collect::<Vec<_>>()
            .join(sep),
        other => other.to_string(),
    }
}

/// A stored value as one line of text, as synced to a list.
pub(crate) fn value_display(v: &Json) -> String {
    value_text(v, LIST_SEP)
}

fn is_option(def: &FieldDef, v: &str) -> bool {
    def.options.iter().any(|o| o.value == v)
}

/// Digits, spaces and `+-()`, 5 to 40 characters, at least one digit.
fn is_phone(v: &str) -> bool {
    (5..=40).contains(&v.chars().count())
        && v.chars().any(|c| c.is_ascii_digit())
        && v.chars().all(|c| c.is_ascii_digit() || " +-()".contains(c))
}

fn parse_number(v: &str) -> Option<serde_json::Number> {
    if let Ok(i) = v.parse::<i64>() {
        return Some(i.into());
    }
    v.parse::<f64>()
        .ok()
        .filter(|f| f.is_finite())
        .and_then(serde_json::Number::from_f64)
}

/// A string value (trimmed, non-empty) of a string kind, normalised.
fn string_value(def: &FieldDef, text: String) -> AppResult<Json> {
    let n = &def.name;
    let max = if def.kind == FieldKind::LongText {
        MAX_LONG_TEXT
    } else {
        MAX_VALUE
    };
    if text.chars().count() > max {
        return Err(field_error(
            def,
            format!("{n} must be at most {max} characters"),
        ));
    }
    let ok = match def.kind {
        FieldKind::Email => {
            let e = text.to_lowercase();
            if subs::is_valid_email(&e) {
                return Ok(Json::String(e));
            }
            Err(format!("{n} must be an email address"))
        }
        FieldKind::Phone if !is_phone(&text) => Err(format!(
            "{n} must be a phone number (digits, spaces and + - ( ), 5 to 40 characters)"
        )),
        FieldKind::Number => {
            return parse_number(&text)
                .map(Json::Number)
                .ok_or_else(|| field_error(def, format!("{n} must be a number")));
        }
        FieldKind::Url => match url::Url::parse(&text) {
            Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => Ok(()),
            _ => Err(format!("{n} must be a full http(s):// URL")),
        },
        FieldKind::Date => {
            return parse_date(&text)
                .map(|d| Json::String(d.format("%Y-%m-%d").to_string()))
                .ok_or_else(|| field_error(def, format!("{n} must be a date (YYYY-MM-DD)")));
        }
        FieldKind::Select | FieldKind::Radio if !is_option(def, &text) => {
            Err(format!("{n} must be one of its options"))
        }
        _ => Ok(()),
    };
    ok.map(|()| Json::String(text))
        .map_err(|m| field_error(def, m))
}

/// One submitted value, normalised for storage; `None` when empty (an empty
/// string or array).
fn field_value(def: &FieldDef, v: &Json) -> AppResult<Option<Json>> {
    let n = &def.name;
    let out = match (def.kind, v) {
        (_, Json::Null) => return Ok(None),
        (FieldKind::Checkbox, Json::Bool(b)) => Json::Bool(*b),
        (FieldKind::Checkbox, _) => {
            return Err(field_error(def, format!("{n} must be true or false")));
        }
        (FieldKind::Number | FieldKind::Date, Json::Number(num)) => {
            string_value(def, num.to_string())?
        }
        (FieldKind::MultiSelect, Json::Array(items)) => {
            let mut picked: Vec<Json> = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Json::String(c) if is_option(def, c) && !picked.contains(item) => {
                        picked.push(item.clone());
                    }
                    Json::String(c) if is_option(def, c) => {
                        return Err(field_error(def, format!("{n} lists {c} twice")));
                    }
                    _ => {
                        return Err(field_error(def, format!("{n} must only hold its options")));
                    }
                }
            }
            if picked.is_empty() {
                return Ok(None);
            }
            Json::Array(picked)
        }
        (FieldKind::MultiSelect, _) => {
            return Err(field_error(
                def,
                format!("{n} must be an array of its options"),
            ));
        }
        (_, Json::String(s)) if s.trim().is_empty() => return Ok(None),
        (_, Json::String(s)) => string_value(def, s.trim().to_string())?,
        _ => {
            return Err(field_error(def, format!("{n} must be a string")));
        }
    };
    // The list stores custom-field values joined with `%s%`.
    if def.sync_to_list && value_text(&out, LIST_SEP).contains("%s%") {
        return Err(field_error(def, format!("{n} may not contain %s%")));
    }
    Ok(Some(out))
}

/// Validate submitted `fields` against the form: a JSON object (or absent)
/// whose keys are defined fields, every required field present, each value
/// of the right kind. Returns the normalised values of the fields given.
pub fn normalize_fields(defs: &[FieldDef], raw: Option<&Json>) -> AppResult<Map<String, Json>> {
    let empty = Map::new();
    let given = match raw {
        None | Some(Json::Null) => &empty,
        Some(Json::Object(m)) => m,
        Some(_) => {
            return Err(AppError::validation(
                "fields",
                "Fields must be a JSON object",
            ));
        }
    };
    if let Some(unknown) = given.keys().find(|k| !defs.iter().any(|d| d.name == **k)) {
        return Err(AppError::validation(
            format!("fields.{unknown}"),
            format!("The form has no field named {unknown}"),
        ));
    }
    let mut out = Map::new();
    for d in defs {
        let value = match given.get(&d.name) {
            Some(v) => field_value(d, v)?,
            None => None,
        };
        match value {
            // Like HTML `required` on a checkbox: it must be ticked.
            Some(Json::Bool(false)) if d.required && d.kind == FieldKind::Checkbox => {
                let label = d.label.as_deref().unwrap_or(&d.name);
                return Err(field_error(d, format!("{label} must be checked")));
            }
            Some(v) => {
                out.insert(d.name.clone(), v);
            }
            None if d.required => {
                let label = d.label.as_deref().unwrap_or(&d.name);
                return Err(field_error(d, format!("{label} is required")));
            }
            None => {}
        }
    }
    Ok(out)
}

/// Custom-field values a subscription writes to the list: the synced fields
/// that were given (MULTI_SELECT joined with `, `, CHECKBOX as `true` /
/// `false`), plus `locale` when the
/// list has a Text field of that name. Synced fields whose list field has
/// since been removed are skipped.
pub fn sync_pairs(
    defs: &[FieldDef],
    values: &Map<String, Json>,
    list_fields: &[CustomField],
    locale: Option<&str>,
) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    for d in defs.iter().filter(|d| d.sync_to_list) {
        let (Some(v), Some(lf)) = (values.get(&d.name), list_field_for(d, list_fields)) else {
            continue;
        };
        out.push((lf.name.clone(), Some(value_text(v, LIST_SEP))));
    }
    if let Some(loc) = locale
        && let Some(lf) = list_fields
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case("locale") && f.kind == CustomFieldType::Text)
    {
        out.push((lf.name.clone(), Some(loc.to_string())));
    }
    out
}

/// Trimmed text, `None` when empty, VALIDATION on `field` past `max` chars.
fn clean_text(field: &str, v: Option<String>, max: usize) -> AppResult<Option<String>> {
    match v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(s) if s.chars().count() > max => Err(AppError::validation(
            field,
            format!("Must be at most {max} characters"),
        )),
        other => Ok(other),
    }
}

/// Trimmed text cut to `max` chars, `None` when empty.
fn truncate(v: Option<String>, max: usize) -> Option<String> {
    v.map(|s| s.trim().chars().take(max).collect::<String>())
        .filter(|s| !s.is_empty())
}

/// A language tag such as `en` or `pt-BR`.
fn clean_locale(v: Option<String>) -> AppResult<Option<String>> {
    let v = clean_text("locale", v, MAX_LOCALE)?;
    if v.as_deref().is_some_and(|l| {
        !l.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    }) {
        return Err(AppError::validation(
            "locale",
            "Enter a language tag such as en or pt-BR",
        ));
    }
    Ok(v)
}

fn clean_ip(v: Option<String>) -> AppResult<Option<String>> {
    let Some(ip) = v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    ip.parse::<std::net::IpAddr>()
        .map(|a| Some(a.to_string()))
        .map_err(|_| AppError::validation("clientIp", "Enter a valid IP address"))
}

fn utm_json(src: &SubmitSource) -> Option<Json> {
    let mut m = Map::new();
    for (k, v) in [
        ("source", &src.utm_source),
        ("medium", &src.utm_medium),
        ("campaign", &src.utm_campaign),
        ("term", &src.utm_term),
        ("content", &src.utm_content),
    ] {
        if let Some(v) = truncate(v.clone(), MAX_UTM) {
            m.insert(k.to_string(), Json::String(v));
        }
    }
    (!m.is_empty()).then_some(Json::Object(m))
}

async fn find_by_key<C: ConnectionTrait>(
    db: &C,
    form_id: i32,
    key: &str,
) -> AppResult<Option<fs::Model>> {
    Ok(fs::Entity::find()
        .filter(fs::Column::FormId.eq(form_id))
        .filter(fs::Column::IdempotencyKey.eq(key))
        .one(db)
        .await?)
}

/// A planned subscribe: the list to join and the custom-field values to
/// write.
type Plan = (lists::Model, Vec<(String, Option<String>)>);

/// The plan for joining list `list_id` with the submitted `values`, or
/// `None` when the list no longer exists. Fails when a synced value cannot
/// be stored on the list.
async fn plan_for_list<C: ConnectionTrait>(
    db: &C,
    list_id: i32,
    defs: &[FieldDef],
    values: &Map<String, Json>,
    locale: Option<&str>,
) -> AppResult<Option<Plan>> {
    let Some(list) = lists::Entity::find_by_id(list_id).one(db).await? else {
        return Ok(None);
    };
    let list_fields = custom_fields_of(&list);
    let pairs = sync_pairs(defs, values, &list_fields, locale);
    // Guard: `subscribe` drops every custom field of a new row when one of
    // them fails to merge.
    merge_values(&list_fields, None, &pairs)?;
    Ok(Some((list, pairs)))
}

/// The list a submission subscribes to and the custom-field values to
/// write, or `None` when the form's mode does not subscribe it. Fails when
/// a synced value cannot be stored on the list, so this runs before
/// anything is written.
async fn subscribe_plan<C: ConnectionTrait>(
    db: &C,
    form: &forms::Model,
    defs: &[FieldDef],
    values: &Map<String, Json>,
    locale: Option<&str>,
    consent_marketing: bool,
) -> AppResult<Option<Plan>> {
    let subscribes = match mode_of(form) {
        SubscribeMode::Always => true,
        SubscribeMode::WithMarketingConsent => consent_marketing,
        SubscribeMode::Never => false,
    };
    let Some(list_id) = form.list_id.filter(|_| subscribes) else {
        return Ok(None);
    };
    plan_for_list(db, list_id, defs, values, locale).await
}

/// Subscribe the submitter of the stored `row` as planned and record the
/// subscriber and outcome on the row. Someone who unsubscribed from the
/// list is only resubscribed with marketing consent; otherwise they are
/// left alone and the outcome is UNSUBSCRIBED.
async fn finish_subscribe(
    db: &DatabaseConnection,
    app_url: &str,
    row: fs::Model,
    (list, pairs): Plan,
) -> AppResult<(fs::Model, Option<SubscribeOutcome>)> {
    let existing = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(&row.email))
        .filter(subscribers::Column::List.eq(list.id))
        .one(db)
        .await?;
    let unsubscribed = existing.as_ref().is_some_and(|s| s.unsubscribed == Some(1));
    // The submission keeps the full name; the subscriber gets what fits.
    let name = truncate(row.name.clone(), MAX_SUBSCRIBER_NAME);
    let outcome = if unsubscribed && !row.consent_marketing {
        SubscribeOutcome::Unsubscribed
    } else {
        let mut params = SubscribeParams::new(list.id, row.email.clone(), app_url);
        params.name = name.clone();
        params.ip = row.ip.clone();
        params.country = row.country.clone();
        // `subscribers.referrer` holds 500 characters, like a submission's
        // referrer.
        params.referrer = truncate(row.page_url.clone().or(row.referrer.clone()), MAX_REFERRER);
        params.gdpr = row.consent_processing;
        params.custom_fields = pairs.clone();
        params.source = Source::Form;
        let outcome = subs::subscribe(db, params).await?;
        if outcome == SubscribeOutcome::AlreadySubscribed {
            subs::update_from_form(db, list.id, &row.email, name, &pairs).await?;
        }
        outcome
    };
    let subscriber_id = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(&row.email))
        .filter(subscribers::Column::List.eq(list.id))
        .one(db)
        .await?
        .map(|s| s.id);
    let mut active: fs::ActiveModel = row.into();
    active.subscriber_id = Set(subscriber_id);
    active.outcome = Set(outcome_str(outcome));
    Ok((active.update(db).await?, Some(outcome)))
}

/// Move submission `id` from `pending` to `processing`. Atomic, so of any
/// number of concurrent callers exactly one gets `true` and runs the
/// subscribe step.
async fn claim(db: &DatabaseConnection, id: i32) -> AppResult<bool> {
    let res = fs::Entity::update_many()
        .col_expr(fs::Column::Outcome, Expr::value(PROCESSING))
        .filter(fs::Column::Id.eq(id))
        .filter(fs::Column::Outcome.eq(PENDING))
        .exec(db)
        .await?;
    Ok(res.rows_affected == 1)
}

/// Set submission `id`'s outcome to `to` if it is still `from`.
async fn move_outcome(
    db: &DatabaseConnection,
    id: i32,
    from: &str,
    to: Option<&str>,
) -> AppResult<()> {
    fs::Entity::update_many()
        .col_expr(fs::Column::Outcome, Expr::value(to.map(str::to_string)))
        .filter(fs::Column::Id.eq(id))
        .filter(fs::Column::Outcome.eq(from))
        .exec(db)
        .await?;
    Ok(())
}

/// The submission as stored now (`row` itself if it was deleted meanwhile)
/// and its outcome.
async fn reload(
    db: &DatabaseConnection,
    row: fs::Model,
) -> AppResult<(fs::Model, Option<SubscribeOutcome>)> {
    let row = fs::Entity::find_by_id(row.id).one(db).await?.unwrap_or(row);
    let outcome = outcome_of(&row);
    Ok((row, outcome))
}

/// Run the planned subscribe of the stored `row` once (see
/// [`run_claimed`]).
async fn subscribe_once(
    db: &DatabaseConnection,
    app_url: &str,
    row: fs::Model,
    plan: Plan,
) -> AppResult<(fs::Model, Option<SubscribeOutcome>)> {
    run_claimed(db, row, |row| finish_subscribe(db, app_url, row, plan)).await
}

/// Run the subscribe `step` on the stored `row` when this caller
/// [`claim`]s it. Any other caller (a concurrent request with the same
/// idempotency key, or a retry while the first attempt is still running)
/// gets the row as stored, without subscribing. When the subscribe step
/// fails the row goes back to `pending`, so a retry with the key can finish
/// it.
///
/// A process that dies between the claim and the end of the step leaves
/// the row in `processing` for good: it is never retried (that could
/// subscribe twice), and it reads as no outcome.
async fn run_claimed<F, Fut>(
    db: &DatabaseConnection,
    row: fs::Model,
    step: F,
) -> AppResult<(fs::Model, Option<SubscribeOutcome>)>
where
    F: FnOnce(fs::Model) -> Fut,
    Fut: std::future::Future<Output = AppResult<(fs::Model, Option<SubscribeOutcome>)>>,
{
    if !claim(db, row.id).await? {
        return reload(db, row).await;
    }
    let id = row.id;
    match step(row).await {
        Ok(done) => Ok(done),
        Err(e) => {
            if let Err(release) = move_outcome(db, id, PROCESSING, Some(PENDING)).await {
                tracing::warn!(error = %release, submission = id, "could not release a failed form subscribe");
            }
            Err(e)
        }
    }
}

/// An idempotent retry: the stored submission and its outcome. Only a row
/// still `pending` (an earlier attempt stored it but did not finish the
/// subscribe step) is subscribed now: to the list stored with it, from its
/// stored values, never from the form's current mode or list. When that
/// list no longer exists the row is left with no outcome.
async fn replay(
    db: &DatabaseConnection,
    app_url: &str,
    defs: &[FieldDef],
    existing: fs::Model,
) -> AppResult<(fs::Model, Option<SubscribeOutcome>)> {
    if existing.outcome.as_deref() != Some(PENDING) {
        let outcome = outcome_of(&existing);
        return Ok((existing, outcome));
    }
    let values = existing.fields.as_object().cloned().unwrap_or_default();
    let plan = match existing.subscribe_list_id {
        Some(list_id) => {
            plan_for_list(db, list_id, defs, &values, existing.locale.as_deref()).await?
        }
        None => None,
    };
    match plan {
        Some(plan) => subscribe_once(db, app_url, existing, plan).await,
        None => {
            move_outcome(db, existing.id, PENDING, None).await?;
            reload(db, existing).await
        }
    }
}

/// Store a submission and, when the form's mode says so, subscribe the
/// submitter to its list. Everything is validated before anything is
/// written. Only API keys may submit (server-to-server); any other caller
/// is FORBIDDEN.
/// Returns the submission and the subscribe outcome (`None` when
/// nobody was subscribed or the subscribe step is still running). A retry
/// with the same idempotency key returns the stored submission and its
/// outcome, first finishing the subscribe step if an earlier attempt stored
/// the row but failed before it; concurrent requests with one key subscribe
/// at most once. `form_submitted` rules fire once, for the newly stored row.
///
/// `forms:write` is enough to subscribe: binding the form to its list took
/// `subscribers:write` and `lists:read` (see [`validate`]), like a public
/// signup form.
///
/// The subscriber's `gdpr` flag is set from `consent.processing`, which is
/// required: on an ALWAYS form that consent covers the list's emails, and a
/// WITH_MARKETING_CONSENT form only subscribes with marketing consent.
/// Someone who unsubscribed from the list is never resubscribed without
/// marketing consent (outcome UNSUBSCRIBED).
pub async fn submit(
    db: &DatabaseConnection,
    actor: &Actor,
    app_url: &str,
    input: SubmitInput,
) -> AppResult<(fs::Model, Option<SubscribeOutcome>)> {
    actor.require(Scope::FormsWrite)?;
    // Submissions are posted server-to-server; nothing is exposed publicly.
    if actor.kind != ActorKind::ApiKey {
        return Err(AppError::Denied(
            "Form submissions are accepted from API keys only".into(),
        ));
    }
    let form = authz::form(db, actor, input.form_id).await?;

    let email = input.email.trim().to_lowercase();
    if !subs::is_valid_email(&email) {
        return Err(AppError::validation("email", "Enter a valid email address"));
    }
    let consent = input.consent;
    if !consent.processing {
        return Err(AppError::validation(
            "consent.processing",
            "Consent to processing is required",
        ));
    }
    let defs = fields_of(&form);
    let values = normalize_fields(&defs, input.fields.as_ref())?;
    let name = clean_text("name", input.name, MAX_NAME)?;
    let locale = clean_locale(input.locale)?;
    let message = clean_text("message", input.message, MAX_MESSAGE)?;
    let consent_text = clean_text("consent.text", consent.text, MAX_CONSENT_TEXT)?;
    let key = clean_text("idempotencyKey", input.idempotency_key, MAX_IDEMPOTENCY_KEY)?;
    let client_ip = clean_ip(input.client_ip)?;

    let plan = subscribe_plan(
        db,
        &form,
        &defs,
        &values,
        locale.as_deref(),
        consent.marketing,
    )
    .await?;

    if let Some(k) = key.as_deref()
        && let Some(existing) = find_by_key(db, form.id, k).await?
    {
        return replay(db, app_url, &defs, existing).await;
    }

    if plan.is_some() && email.chars().count() > MAX_SUBSCRIBER_EMAIL {
        return Err(AppError::validation(
            "email",
            "Email addresses longer than 100 characters can't join a list",
        ));
    }

    let country = client_ip
        .as_deref()
        .and_then(crate::services::geo::country_for_ip);
    let ip = crate::utils::client_ip::store_ip(client_ip.as_deref());
    let page_url = truncate(input.source.page_url.clone(), MAX_PAGE_URL);
    let referrer = truncate(input.source.referrer.clone(), MAX_REFERRER);
    let inserted = fs::ActiveModel {
        brand_id: Set(form.brand_id),
        form_id: Set(form.id),
        email: Set(email),
        name: Set(name),
        locale: Set(locale),
        fields: Set(Json::Object(values)),
        message: Set(message),
        consent_processing: Set(consent.processing),
        consent_marketing: Set(consent.marketing),
        consent_given_at: Set(consent.given_at),
        consent_text: Set(consent_text),
        page_url: Set(page_url),
        referrer: Set(referrer),
        utm: Set(utm_json(&input.source)),
        ip: Set(ip),
        country: Set(country),
        subscribe_list_id: Set(plan.as_ref().map(|(list, _)| list.id)),
        outcome: Set(plan.as_ref().map(|_| PENDING.to_string())),
        idempotency_key: Set(key.clone()),
        created_at: Set(chrono::Utc::now().timestamp()),
        ..Default::default()
    }
    .insert(db)
    .await;
    let row = match inserted {
        Ok(r) => r,
        Err(e) => {
            // A concurrent request with the same key won the insert.
            if let Some(k) = key.as_deref()
                && matches!(e.sql_err(), Some(SqlErr::UniqueConstraintViolation(_)))
                && let Some(existing) = find_by_key(db, form.id, k).await?
            {
                return replay(db, app_url, &defs, existing).await;
            }
            return Err(e.into());
        }
    };

    // Only a newly stored submission fires rules, never a replay. Spawned so
    // a slow webhook never holds up the caller.
    let (rules_db, rules_form, rules_row) = (db.clone(), form.clone(), row.clone());
    tokio::spawn(async move {
        if let Err(e) =
            crate::services::rules::dispatch_form_event(&rules_db, &rules_form, &rules_row).await
        {
            tracing::warn!(error = %e, form = rules_form.id, "form_submitted rules failed");
        }
    });

    match plan {
        Some(plan) => subscribe_once(db, app_url, row, plan).await,
        None => Ok((row, None)),
    }
}

/// Submissions of a form, newest first; `search` matches email or name.
pub async fn list_submissions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    form_id: i32,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<fs::Model>> {
    actor.require(Scope::FormsRead)?;
    authz::form(db, actor, form_id).await?;
    let mut select = fs::Entity::find()
        .filter(fs::Column::FormId.eq(form_id))
        .order_by_desc(fs::Column::CreatedAt)
        .order_by_desc(fs::Column::Id);
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        use sea_orm::sea_query::extension::postgres::PgExpr;
        let pat = like_contains(q);
        select = select.filter(
            Condition::any()
                .add(Expr::col((fs::Entity, fs::Column::Email)).ilike(&pat))
                .add(Expr::col((fs::Entity, fs::Column::Name)).ilike(&pat)),
        );
    }
    pagination::fetch(db, select, page).await
}

pub async fn count_submissions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    form_id: i32,
) -> AppResult<u64> {
    actor.require(Scope::FormsRead)?;
    authz::form(db, actor, form_id).await?;
    Ok(fs::Entity::find()
        .filter(fs::Column::FormId.eq(form_id))
        .count(db)
        .await?)
}

/// The submission's form, if visible to `actor` (needs `forms:read`).
pub async fn form_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    s: &fs::Model,
) -> AppResult<Option<forms::Model>> {
    match get(db, actor, s.form_id).await {
        Ok(f) => Ok(Some(f)),
        Err(AppError::NotFound(_) | AppError::Forbidden) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The subscriber the submission created or updated, if still there and
/// visible to `actor` (needs `subscribers:read`).
pub async fn subscriber_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    s: &fs::Model,
) -> AppResult<Option<subscribers::Model>> {
    let Some(id) = s.subscriber_id else {
        return Ok(None);
    };
    match subs::get(db, actor, id).await {
        Ok(row) => Ok(Some(row)),
        Err(AppError::NotFound(_) | AppError::Forbidden) => Ok(None),
        Err(e) => Err(e),
    }
}

// ── CSV export ──────────────────────────────────────────────────────────────

fn ts_cell(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

fn json_cell(v: Option<&Json>) -> String {
    v.map(|v| value_text(v, CSV_SEP)).unwrap_or_default()
}

/// CSV of `rows`, one column per defined field (in form order).
pub fn submissions_to_csv(defs: &[FieldDef], rows: &[fs::Model]) -> AppResult<Vec<u8>> {
    let mut w = crate::utils::csv::SafeWriter::new();
    let mut header: Vec<String> = ["created_at", "email", "name", "locale"]
        .into_iter()
        .map(String::from)
        .collect();
    header.extend(defs.iter().map(|d| d.name.clone()));
    header.extend(
        [
            "message",
            "consent_processing",
            "consent_marketing",
            "consent_given_at",
            "consent_text",
            "page_url",
            "referrer",
            "utm_source",
            "utm_medium",
            "utm_campaign",
            "utm_term",
            "utm_content",
            "country",
            "outcome",
        ]
        .into_iter()
        .map(String::from),
    );
    w.record(&header)?;
    for s in rows {
        let mut rec = vec![
            ts_cell(s.created_at),
            s.email.clone(),
            s.name.clone().unwrap_or_default(),
            s.locale.clone().unwrap_or_default(),
        ];
        rec.extend(defs.iter().map(|d| json_cell(s.fields.get(&d.name))));
        rec.extend([
            s.message.clone().unwrap_or_default(),
            s.consent_processing.to_string(),
            s.consent_marketing.to_string(),
            ts_cell(s.consent_given_at),
            s.consent_text.clone().unwrap_or_default(),
            s.page_url.clone().unwrap_or_default(),
            s.referrer.clone().unwrap_or_default(),
        ]);
        rec.extend(
            ["source", "medium", "campaign", "term", "content"]
                .iter()
                .map(|k| json_cell(s.utm.as_ref().and_then(|u| u.get(*k)))),
        );
        rec.push(s.country.clone().unwrap_or_default());
        rec.push(outcome_of(s).and_then(outcome_str).unwrap_or_default());
        w.record(&rec)?;
    }
    w.finish()
}

/// Every submission of a form as CSV, oldest first.
pub async fn export_csv<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    form_id: i32,
) -> AppResult<(forms::Model, Vec<u8>)> {
    actor.require(Scope::FormsRead)?;
    let form = authz::form(db, actor, form_id).await?;
    let rows = fs::Entity::find()
        .filter(fs::Column::FormId.eq(form_id))
        .order_by_asc(fs::Column::CreatedAt)
        .order_by_asc(fs::Column::Id)
        .all(db)
        .await?;
    let csv = submissions_to_csv(&fields_of(&form), &rows)?;
    Ok((form, csv))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::lists::parse_custom_fields;

    fn def(name: &str, kind: FieldKind, required: bool, sync: bool) -> FieldDef {
        FieldDef {
            name: name.into(),
            label: None,
            kind,
            required,
            hint: None,
            placeholder: None,
            options: Vec::new(),
            sync_to_list: sync,
        }
    }

    fn choice(name: &str, kind: FieldKind, values: &[&str]) -> FieldDef {
        FieldDef {
            options: values
                .iter()
                .map(|v| FieldOption {
                    value: v.to_string(),
                    label: None,
                })
                .collect(),
            ..def(name, kind, false, false)
        }
    }

    fn field_of(e: AppError) -> String {
        match e {
            AppError::Validation { field, .. } => field,
            other => panic!("expected VALIDATION, got {other:?}"),
        }
    }

    #[test]
    fn modes_and_outcomes_round_trip() {
        for m in [
            SubscribeMode::Always,
            SubscribeMode::WithMarketingConsent,
            SubscribeMode::Never,
        ] {
            assert_eq!(SubscribeMode::parse(m.as_str()), Some(m));
        }
        assert_eq!(SubscribeMode::parse("sometimes"), None);
        for o in [
            SubscribeOutcome::Subscribed,
            SubscribeOutcome::AlreadySubscribed,
            SubscribeOutcome::ConfirmationSent,
            SubscribeOutcome::Suppressed,
            SubscribeOutcome::Bounced,
            SubscribeOutcome::InvalidList,
            SubscribeOutcome::Unsubscribed,
        ] {
            let s = outcome_str(o).unwrap();
            let row = fs::Model {
                id: 1,
                brand_id: 1,
                form_id: 1,
                email: "a@example.com".into(),
                name: None,
                locale: None,
                fields: Json::Object(Map::new()),
                message: None,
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
                outcome: Some(s),
                idempotency_key: None,
                created_at: 0,
            };
            assert_eq!(outcome_of(&row), Some(o));
        }
        assert_eq!(
            outcome_str(SubscribeOutcome::AlreadySubscribed).as_deref(),
            Some("already_subscribed")
        );
    }

    #[test]
    fn field_definitions_are_validated() {
        let ok = validate_defs(vec![FieldDef {
            label: Some("  ".into()),
            hint: Some(" Where you live ".into()),
            ..def("  City ", FieldKind::Text, true, true)
        }])
        .unwrap();
        assert_eq!(ok[0].name, "City");
        assert_eq!(ok[0].label, None);
        assert_eq!(ok[0].hint.as_deref(), Some("Where you live"));
        let mut long_hint = def("Note", FieldKind::Text, false, false);
        long_hint.hint = Some("h".repeat(MAX_HINT + 1));
        assert_eq!(
            field_of(validate_defs(vec![long_hint]).unwrap_err()),
            "fields.0.hint"
        );

        for reserved in ["email", "Name", "LOCALE", "message"] {
            let e = validate_defs(vec![def(reserved, FieldKind::Text, false, false)]);
            assert_eq!(field_of(e.unwrap_err()), "fields.0.name", "{reserved}");
        }
        let dup = validate_defs(vec![
            def("City", FieldKind::Text, false, false),
            def("city", FieldKind::Text, false, false),
        ]);
        assert_eq!(field_of(dup.unwrap_err()), "fields.1.name");
        for bad in ["", "a:b", "x[1]", "a%s%b"] {
            let e = validate_defs(vec![def(bad, FieldKind::Text, false, false)]);
            assert_eq!(field_of(e.unwrap_err()), "fields.0.name", "{bad:?}");
        }
        let mut long_label = def("Note", FieldKind::Text, false, false);
        long_label.label = Some("x".repeat(MAX_LABEL + 1));
        assert_eq!(
            field_of(validate_defs(vec![long_label]).unwrap_err()),
            "fields.0.label"
        );
        let many = (0..=MAX_FIELDS)
            .map(|i| def(&format!("f{i}"), FieldKind::Text, false, false))
            .collect();
        assert_eq!(field_of(validate_defs(many).unwrap_err()), "fields");
    }

    #[test]
    fn options_are_validated() {
        let ok = validate_defs(vec![FieldDef {
            options: vec![
                FieldOption {
                    value: " a ".into(),
                    label: Some(" A ".into()),
                },
                FieldOption {
                    value: "b".into(),
                    label: Some("".into()),
                },
            ],
            ..def("Pick", FieldKind::Select, false, false)
        }])
        .unwrap();
        assert_eq!(
            ok[0].options,
            vec![
                FieldOption {
                    value: "a".into(),
                    label: Some("A".into())
                },
                FieldOption {
                    value: "b".into(),
                    label: None
                }
            ]
        );
        let err = |d: FieldDef| field_of(validate_defs(vec![d]).unwrap_err());
        for kind in [FieldKind::Select, FieldKind::Radio, FieldKind::MultiSelect] {
            assert_eq!(err(choice("Pick", kind, &[])), "fields.0.options");
        }
        assert_eq!(
            err(choice("Note", FieldKind::Text, &["a"])),
            "fields.0.options"
        );
        // Values are unique case-sensitively.
        assert!(validate_defs(vec![choice("Pick", FieldKind::Radio, &["a", "A"])]).is_ok());
        assert_eq!(
            err(choice("Pick", FieldKind::Radio, &["a", "b", "a"])),
            "fields.0.options.2.value"
        );
        let long = "v".repeat(MAX_OPTION_VALUE + 1);
        assert_eq!(
            err(choice("Pick", FieldKind::Radio, &[&long])),
            "fields.0.options.0.value"
        );
        let mut labelled = choice("Pick", FieldKind::Radio, &["a"]);
        labelled.options[0].label = Some("l".repeat(MAX_OPTION_LABEL + 1));
        assert_eq!(err(labelled), "fields.0.options.0.label");
        let mut placeholder = def("Note", FieldKind::Text, false, false);
        placeholder.placeholder = Some("p".repeat(MAX_PLACEHOLDER + 1));
        assert_eq!(err(placeholder), "fields.0.placeholder");
        assert_eq!(
            err(choice("Pick", FieldKind::Radio, &["a", " "])),
            "fields.0.options.1.value"
        );
        assert_eq!(
            err(choice("Pick", FieldKind::Radio, &["a%s%b"])),
            "fields.0.options.0.value"
        );
        let many: Vec<String> = (0..=MAX_OPTIONS).map(|i| i.to_string()).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert_eq!(
            err(choice("Pick", FieldKind::Select, &many)),
            "fields.0.options"
        );
        assert!(
            validate_defs(vec![choice(
                "Pick",
                FieldKind::Select,
                &many[..MAX_OPTIONS]
            )])
            .is_ok()
        );
    }

    #[test]
    fn each_kind_validates_its_values() {
        let ok = |d: &FieldDef, v: Json| field_value(d, &v).unwrap();
        let bad = |d: &FieldDef, v: Json| field_of(field_value(d, &v).unwrap_err());
        let email = def("Work", FieldKind::Email, false, false);
        assert_eq!(
            ok(&email, "  Jane@Example.COM ".into()),
            Some("jane@example.com".into())
        );
        assert_eq!(bad(&email, "jane".into()), "fields.Work");
        let phone = def("Phone", FieldKind::Phone, false, false);
        assert_eq!(
            ok(&phone, " +33 (0)1 23-45 67 89 ".into()),
            Some("+33 (0)1 23-45 67 89".into())
        );
        assert_eq!(ok(&phone, "12345".into()), Some("12345".into()));
        assert!(ok(&phone, "1".repeat(40).into()).is_some());
        let too_long = "1".repeat(41);
        for nope in [
            "call me",
            "1234",
            "+1.555.0100",
            "555/0100",
            "+1 555 0100 ext 9",
            "(+-) ",
            too_long.as_str(),
        ] {
            assert_eq!(bad(&phone, nope.into()), "fields.Phone", "{nope}");
        }
        assert_eq!(bad(&phone, serde_json::json!(5551234)), "fields.Phone");
        let num = def("Seats", FieldKind::Number, false, false);
        assert_eq!(ok(&num, serde_json::json!(3)), Some(serde_json::json!(3)));
        assert_eq!(ok(&num, " 2.5 ".into()), Some(serde_json::json!(2.5)));
        assert_eq!(ok(&num, "-7".into()), Some(serde_json::json!(-7)));
        assert_eq!(ok(&num, " ".into()), None);
        assert_eq!(bad(&num, "many".into()), "fields.Seats");
        assert_eq!(bad(&num, "NaN".into()), "fields.Seats");
        assert_eq!(bad(&num, serde_json::json!(true)), "fields.Seats");
        let url = def("Site", FieldKind::Url, false, false);
        assert_eq!(
            ok(&url, "https://example.com/a".into()),
            Some("https://example.com/a".into())
        );
        for nope in ["example.com", "ftp://example.com", "javascript:alert(1)"] {
            assert_eq!(bad(&url, nope.into()), "fields.Site", "{nope}");
        }
        let long = def("Story", FieldKind::LongText, false, false);
        assert!(ok(&long, "x".repeat(MAX_LONG_TEXT).into()).is_some());
        assert_eq!(
            bad(&long, "x".repeat(MAX_LONG_TEXT + 1).into()),
            "fields.Story"
        );
        let text = def("Note", FieldKind::Text, false, false);
        assert!(ok(&text, "x".repeat(MAX_VALUE).into()).is_some());
        assert_eq!(bad(&text, "x".repeat(MAX_VALUE + 1).into()), "fields.Note");
        assert_eq!(bad(&text, serde_json::json!(5)), "fields.Note");
        assert_eq!(
            bad(&email, serde_json::json!(["a@example.com"])),
            "fields.Work"
        );
        let check = def("Ok", FieldKind::Checkbox, false, false);
        assert_eq!(
            ok(&check, serde_json::json!(false)),
            Some(Json::Bool(false))
        );
        assert_eq!(ok(&check, serde_json::json!(true)), Some(Json::Bool(true)));
        for nope in [serde_json::json!(1), "true".into(), "".into()] {
            assert_eq!(bad(&check, nope), "fields.Ok");
        }
        let sel = choice("Size", FieldKind::Select, &["Small", "Large"]);
        assert_eq!(ok(&sel, " Large ".into()), Some("Large".into()));
        assert_eq!(ok(&sel, "".into()), None);
        assert_eq!(bad(&sel, "large".into()), "fields.Size");
        assert_eq!(bad(&sel, "Medium".into()), "fields.Size");
        assert_eq!(bad(&sel, serde_json::json!(["Small"])), "fields.Size");
        let radio = choice("Size", FieldKind::Radio, &["S", "L"]);
        assert_eq!(ok(&radio, "S".into()), Some("S".into()));
        assert_eq!(bad(&radio, "M".into()), "fields.Size");
        let multi = choice("Days", FieldKind::MultiSelect, &["Mon", "Tue", "Wed"]);
        assert_eq!(
            ok(&multi, serde_json::json!(["Tue", "Mon"])),
            Some(serde_json::json!(["Tue", "Mon"]))
        );
        assert_eq!(
            bad(&multi, serde_json::json!(["Tue", "Tue"])),
            "fields.Days"
        );
        assert_eq!(bad(&multi, serde_json::json!(["tue"])), "fields.Days");
        assert_eq!(ok(&multi, serde_json::json!([])), None);
        assert_eq!(bad(&multi, serde_json::json!(["Sun"])), "fields.Days");
        assert_eq!(bad(&multi, serde_json::json!("Mon")), "fields.Days");
        assert_eq!(bad(&multi, serde_json::json!([1])), "fields.Days");
        assert_eq!(
            value_text(&serde_json::json!(["Tue", "Mon"]), LIST_SEP),
            "Tue, Mon"
        );
        assert_eq!(
            value_text(&serde_json::json!(["Tue", "Mon"]), CSV_SEP),
            "Tue; Mon"
        );
    }

    #[test]
    fn empty_values_count_as_missing() {
        let defs = vec![
            def("Terms", FieldKind::Checkbox, true, false),
            FieldDef {
                required: true,
                ..choice("Days", FieldKind::MultiSelect, &["Mon", "Tue"])
            },
            def("Story", FieldKind::LongText, true, false),
        ];
        let full = serde_json::json!({"Terms": true, "Days": ["Mon"], "Story": "s"});
        let v = normalize_fields(&defs, Some(&full)).unwrap();
        assert_eq!(v["Terms"], true);
        let without = |key: &str, empty: Json| {
            let mut j = full.clone();
            j[key] = empty;
            field_of(normalize_fields(&defs, Some(&j)).unwrap_err())
        };
        assert_eq!(without("Terms", Json::Null), "fields.Terms");
        // A required checkbox must be ticked; an optional one may be false.
        assert_eq!(without("Terms", Json::Bool(false)), "fields.Terms");
        let optional = vec![def("News", FieldKind::Checkbox, false, false)];
        let v = normalize_fields(&optional, Some(&serde_json::json!({"News": false}))).unwrap();
        assert_eq!(v["News"], false);
        assert_eq!(without("Days", serde_json::json!([])), "fields.Days");
        assert_eq!(without("Story", "  ".into()), "fields.Story");
    }

    #[test]
    fn synced_fields_must_exist_on_the_list() {
        let list = parse_custom_fields("City:Text%s%Birthday:Date");
        let defs = vec![
            def("city", FieldKind::Text, false, true),
            def("Birthday", FieldKind::Date, false, true),
            def("Opted", FieldKind::Checkbox, false, false),
        ];
        assert!(check_sync(&defs, Some(&list)).is_ok());
        // Not synced fields need nothing on the list.
        assert!(check_sync(&defs[2..], None).is_ok());
        assert_eq!(
            field_of(check_sync(&defs, None).unwrap_err()),
            "fields.city"
        );
        // A DATE field cannot write to a Text field, nor TEXT to a Date one.
        let wrong = vec![def("City", FieldKind::Date, false, true)];
        assert_eq!(
            field_of(check_sync(&wrong, Some(&list)).unwrap_err()),
            "fields.City"
        );
        let wrong = vec![def("Birthday", FieldKind::Text, false, true)];
        assert!(check_sync(&wrong, Some(&list)).is_err());
        // Every kind but DATE writes to a Text field.
        let list = parse_custom_fields("Member:Text");
        for kind in [
            FieldKind::Checkbox,
            FieldKind::Number,
            FieldKind::Email,
            FieldKind::MultiSelect,
        ] {
            let b = vec![def("Member", kind, false, true)];
            assert!(check_sync(&b, Some(&list)).is_ok(), "{kind:?}");
        }
        let missing = vec![def("Phone", FieldKind::Text, false, true)];
        assert_eq!(
            field_of(check_sync(&missing, Some(&list)).unwrap_err()),
            "fields.Phone"
        );
    }

    fn defs() -> Vec<FieldDef> {
        vec![
            def("City", FieldKind::Text, true, true),
            def("Birthday", FieldKind::Date, false, true),
            def("Member", FieldKind::Checkbox, false, true),
            def("Note", FieldKind::Text, false, false),
        ]
    }

    #[test]
    fn submitted_fields_are_validated_and_normalised() {
        let v = normalize_fields(
            &defs(),
            Some(&serde_json::json!({
                "City": "  Lyon ",
                "Birthday": 946_771_200,
                "Member": true,
                "Note": "",
            })),
        )
        .unwrap();
        assert_eq!(
            Json::Object(v),
            serde_json::json!({"City": "Lyon", "Birthday": "2000-01-02", "Member": true})
        );
        let v = normalize_fields(
            &defs(),
            Some(&serde_json::json!({"City": "75001", "Birthday": "2000-01-02", "Member": false, "Note": null})),
        )
        .unwrap();
        assert_eq!(v["City"], "75001");
        assert_eq!(v["Member"], false);

        let err = |j: Json| field_of(normalize_fields(&defs(), Some(&j)).unwrap_err());
        assert_eq!(err(serde_json::json!(["City"])), "fields");
        assert_eq!(err(serde_json::json!("City")), "fields");
        assert_eq!(
            err(serde_json::json!({"City": "x", "Phone": "1"})),
            "fields.Phone"
        );
        // Names are matched exactly.
        assert_eq!(err(serde_json::json!({"city": "x"})), "fields.city");
        assert_eq!(err(serde_json::json!({})), "fields.City");
        assert_eq!(err(serde_json::json!({"City": "  "})), "fields.City");
        assert_eq!(
            err(serde_json::json!({"City": "x", "Birthday": "02/01/2000"})),
            "fields.Birthday"
        );
        assert_eq!(
            err(serde_json::json!({"City": "x", "Member": "yes"})),
            "fields.Member"
        );
        assert_eq!(
            err(serde_json::json!({"City": "x", "Member": 1})),
            "fields.Member"
        );
        assert_eq!(err(serde_json::json!({"City": true})), "fields.City");
        assert_eq!(err(serde_json::json!({"City": 75001})), "fields.City");
        assert_eq!(err(serde_json::json!({"City": {"a": 1}})), "fields.City");
        assert_eq!(
            err(serde_json::json!({"City": "x".repeat(MAX_VALUE + 1)})),
            "fields.City"
        );
        // Synced values can't hold the list's value separator; others can.
        assert_eq!(err(serde_json::json!({"City": "a%s%b"})), "fields.City");
        assert!(
            normalize_fields(
                &defs(),
                Some(&serde_json::json!({"City": "x", "Note": "a%s%b"}))
            )
            .is_ok()
        );
        // No fields at all is fine for a form without required ones.
        assert!(normalize_fields(&defs()[1..], None).unwrap().is_empty());
        assert!(
            normalize_fields(&defs()[1..], Some(&Json::Null))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn sync_pairs_follow_the_list() {
        let mut defs = defs();
        defs.push(FieldDef {
            sync_to_list: true,
            ..choice("Days", FieldKind::MultiSelect, &["Mon", "Tue"])
        });
        let values = normalize_fields(
            &defs,
            Some(
                &serde_json::json!({"City": "Lyon", "Birthday": "2000-01-02", "Member": true, "Note": "n", "Days": ["Tue", "Mon"]}),
            ),
        )
        .unwrap();
        let list = parse_custom_fields(
            "city:Text%s%Birthday:Date%s%Member:Text%s%Days:Text%s%Locale:Text",
        );
        let pairs = sync_pairs(&defs, &values, &list, Some("pt-BR"));
        let s = |a: &str, b: &str| (a.to_string(), Some(b.to_string()));
        assert_eq!(
            pairs,
            vec![
                s("city", "Lyon"),
                s("Birthday", "2000-01-02"),
                s("Member", "true"),
                s("Days", "Tue, Mon"),
                s("Locale", "pt-BR"),
            ]
        );
        assert!(merge_values(&list, None, &pairs).is_ok());
        // A list field removed after the form was saved is skipped, and the
        // locale is only written when the list has a Text field for it.
        let list = parse_custom_fields("Birthday:Date%s%locale:Date");
        assert_eq!(
            sync_pairs(&defs, &values, &list, Some("en")),
            vec![s("Birthday", "2000-01-02")]
        );
    }

    #[test]
    fn inputs_are_cleaned() {
        assert_eq!(
            clean_locale(Some(" pt-BR ".into())).unwrap().as_deref(),
            Some("pt-BR")
        );
        assert_eq!(clean_locale(Some("".into())).unwrap(), None);
        assert_eq!(
            field_of(clean_locale(Some("en us".into())).unwrap_err()),
            "locale"
        );
        assert_eq!(
            field_of(clean_locale(Some("e".repeat(36))).unwrap_err()),
            "locale"
        );
        assert_eq!(
            clean_ip(Some(" 203.0.113.9 ".into())).unwrap().as_deref(),
            Some("203.0.113.9")
        );
        assert_eq!(clean_ip(None).unwrap(), None);
        assert_eq!(
            field_of(clean_ip(Some("nope".into())).unwrap_err()),
            "clientIp"
        );
        assert_eq!(truncate(Some(" é".repeat(3)), 3).as_deref(), Some("é é"));
        assert_eq!(truncate(Some("  ".into()), 3), None);
        assert_eq!(
            field_of(clean_text("name", Some("n".repeat(151)), MAX_NAME).unwrap_err()),
            "name"
        );
        let utm = utm_json(&SubmitSource {
            utm_source: Some(" news ".into()),
            utm_term: Some("".into()),
            ..Default::default()
        });
        assert_eq!(utm, Some(serde_json::json!({"source": "news"})));
        assert_eq!(utm_json(&SubmitSource::default()), None);
    }

    #[test]
    fn csv_has_a_column_per_field_and_escapes_formulas() {
        let row = fs::Model {
            id: 1,
            brand_id: 1,
            form_id: 1,
            email: "jane@example.com".into(),
            name: Some("=cmd()".into()),
            locale: Some("en".into()),
            fields: serde_json::json!({"City": "Lyon", "Member": true, "Note": ["a", "b"]}),
            message: Some("Hi".into()),
            consent_processing: true,
            consent_marketing: false,
            consent_given_at: 946_771_200,
            consent_text: None,
            page_url: Some("https://example.com/join".into()),
            referrer: None,
            utm: Some(serde_json::json!({"campaign": "spring"})),
            ip: None,
            country: Some("FR".into()),
            subscribe_list_id: None,
            subscriber_id: None,
            outcome: Some("subscribed".into()),
            idempotency_key: None,
            created_at: 946_771_200,
        };
        let out = String::from_utf8(submissions_to_csv(&defs(), &[row]).unwrap()).unwrap();
        let mut lines = out.lines();
        assert_eq!(
            lines.next().unwrap(),
            "created_at,email,name,locale,City,Birthday,Member,Note,message,\
             consent_processing,consent_marketing,consent_given_at,consent_text,\
             page_url,referrer,utm_source,utm_medium,utm_campaign,utm_term,\
             utm_content,country,outcome"
        );
        assert_eq!(
            lines.next().unwrap(),
            "2000-01-02 00:00:00,jane@example.com,'=cmd(),en,Lyon,,true,a; b,Hi,true,false,\
             2000-01-02 00:00:00,,https://example.com/join,,,,spring,,,FR,subscribed"
        );
    }

    // ── Database tests (`MAILER_TEST_DATABASE_URL`; skipped otherwise) ──────

    use crate::auth::{ActorKind, BrandScope, ScopeSet};
    use crate::database::entities::{apps, login};

    struct Env {
        db: DatabaseConnection,
        owner: Actor,
        stranger: Actor,
        brand: apps::Model,
        list: lists::Model,
        /// Unique per test, for emails.
        tag: String,
    }

    fn actor_of(id: i32, scopes: ScopeSet) -> Actor {
        Actor {
            user_id: id,
            owner_id: id,
            kind: ActorKind::ApiKey,
            scope: BrandScope::Owned,
            scopes,
            account_owner: true,
        }
    }

    async fn env(list_fields: &str) -> Option<Env> {
        let db = crate::database::test_db().await?;
        let tag = format!(
            "{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        );
        let user = |n: &str| login::ActiveModel {
            name: Set(Some(n.into())),
            username: Set(Some(format!("{n}-{tag}@example.com"))),
            ..Default::default()
        };
        let owner = user("owner").insert(&db).await.unwrap();
        let stranger = user("stranger").insert(&db).await.unwrap();
        let brand = apps::ActiveModel {
            user_id: Set(Some(owner.id)),
            app_name: Set(Some("Example".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let list = lists::ActiveModel {
            app: Set(Some(brand.id)),
            user_id: Set(Some(owner.id)),
            name: Set(Some("Waitlist".into())),
            opt_in: Set(Some(0)),
            thankyou: Set(Some(0)),
            goodbye: Set(Some(0)),
            custom_fields: Set(Some(list_fields.into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        Some(Env {
            db,
            owner: actor_of(owner.id, ScopeSet::all()),
            stranger: actor_of(stranger.id, ScopeSet::all()),
            brand,
            list,
            tag,
        })
    }

    impl Env {
        fn email(&self, who: &str) -> String {
            format!("{who}-{}@example.com", self.tag)
        }

        async fn form(&self, mode: SubscribeMode, list: bool) -> forms::Model {
            create(
                &self.db,
                &self.owner,
                self.brand.id,
                FormInput {
                    name: "Waitlist".into(),
                    list_id: list.then_some(self.list.id),
                    subscribe_mode: mode,
                    fields: defs(),
                },
            )
            .await
            .unwrap()
        }

        async fn submissions(&self, form_id: i32) -> Vec<fs::Model> {
            fs::Entity::find()
                .filter(fs::Column::FormId.eq(form_id))
                .all(&self.db)
                .await
                .unwrap()
        }

        async fn subscriber(&self, email: &str) -> Option<subscribers::Model> {
            subscribers::Entity::find()
                .filter(subscribers::Column::Email.eq(email))
                .filter(subscribers::Column::List.eq(self.list.id))
                .one(&self.db)
                .await
                .unwrap()
        }

        /// The subscriber's custom fields as `name=value` (dates as ISO).
        async fn values(&self, email: &str) -> Vec<String> {
            let s = self.subscriber(email).await.unwrap();
            subs::custom_values(&s, &custom_fields_of(&self.list))
                .into_iter()
                .map(|(f, v)| format!("{}={}", f.name, v.unwrap_or_default()))
                .collect()
        }
    }

    const LIST_FIELDS: &str = "City:Text%s%Birthday:Date%s%Member:Text%s%Locale:Text";

    fn input(form_id: i32, email: &str, fields: Json) -> SubmitInput {
        SubmitInput {
            form_id,
            email: email.into(),
            fields: Some(fields),
            consent: Consent {
                processing: true,
                marketing: false,
                given_at: 1_700_000_000,
                text: Some("I agree".into()),
            },
            ..Default::default()
        }
    }

    const APP: &str = "https://mail.example.com";

    #[tokio::test]
    async fn db_choice_fields_sync_and_export() {
        let Some(e) = env("Size:Text%s%Days:Text%s%Agreed:Text").await else {
            return;
        };
        let synced = |d: FieldDef| FieldDef {
            sync_to_list: true,
            ..d
        };
        let f = create(
            &e.db,
            &e.owner,
            e.brand.id,
            FormInput {
                name: "Choices".into(),
                list_id: Some(e.list.id),
                subscribe_mode: SubscribeMode::Always,
                fields: vec![
                    synced(choice("Size", FieldKind::Select, &["S", "L"])),
                    synced(FieldDef {
                        required: true,
                        ..choice("Days", FieldKind::MultiSelect, &["Mon", "Tue", "Wed"])
                    }),
                    synced(def("Agreed", FieldKind::Checkbox, true, false)),
                    def("Phone", FieldKind::Phone, false, false),
                ],
            },
        )
        .await
        .unwrap();
        // The definition round-trips in the order given.
        let names: Vec<_> = fields_of(&f).into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["Size", "Days", "Agreed", "Phone"]);
        assert_eq!(fields_of(&f)[1].options.len(), 3);

        let a = e.email("choice");
        let fields = serde_json::json!({"Size": "L", "Days": ["Wed", "Mon"], "Agreed": true, "Phone": "+1 (555) 0100"});
        let (row, outcome) = submit(&e.db, &e.owner, APP, input(f.id, &a, fields))
            .await
            .unwrap();
        assert_eq!(outcome, Some(SubscribeOutcome::Subscribed));
        assert_eq!(row.fields["Days"], serde_json::json!(["Wed", "Mon"]));
        assert_eq!(
            e.values(&a).await,
            ["Size=L", "Days=Wed, Mon", "Agreed=true"]
        );

        // Invalid choices are rejected before anything is written.
        let b = e.email("bad");
        for (fields, at) in [
            (
                serde_json::json!({"Size": "M", "Days": ["Mon"], "Agreed": true}),
                "fields.Size",
            ),
            (
                serde_json::json!({"Days": ["Mon", "Mon"], "Agreed": true}),
                "fields.Days",
            ),
            (
                serde_json::json!({"Days": [], "Agreed": true}),
                "fields.Days",
            ),
            (
                serde_json::json!({"Days": ["Mon"], "Agreed": "yes"}),
                "fields.Agreed",
            ),
            (
                serde_json::json!({"Days": ["Mon"], "Agreed": false}),
                "fields.Agreed",
            ),
            (
                serde_json::json!({"Days": ["Mon"], "Agreed": true, "Phone": "12"}),
                "fields.Phone",
            ),
        ] {
            let err = submit(&e.db, &e.owner, APP, input(f.id, &b, fields))
                .await
                .unwrap_err();
            assert_eq!(field_of(err), at);
        }
        assert_eq!(e.submissions(f.id).await.len(), 1);
        assert!(e.subscriber(&b).await.is_none());

        let (_, csv) = export_csv(&e.db, &e.owner, f.id).await.unwrap();
        let csv = String::from_utf8(csv).unwrap();
        let mut lines = csv.lines();
        assert!(lines.next().unwrap().contains(",Size,Days,Agreed,Phone,"));
        // A leading `+` is escaped like any formula character.
        let row = lines.next().unwrap();
        assert!(row.contains(",L,Wed; Mon,true,'+1 (555) 0100,"), "{row}");
    }

    #[tokio::test]
    async fn db_crud_ownership_and_scopes() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        assert_eq!(mode_of(&f), SubscribeMode::Always);
        assert_eq!(fields_of(&f), defs());
        let page = list(&e.db, &e.owner, e.brand.id, PageRequest::all())
            .await
            .unwrap();
        assert_eq!(page.total, 1);

        let updated = update(
            &e.db,
            &e.owner,
            f.id,
            FormInput {
                name: " Enquiries ".into(),
                list_id: None,
                subscribe_mode: SubscribeMode::Never,
                fields: vec![def("Topic", FieldKind::Text, true, false)],
            },
        )
        .await
        .unwrap();
        assert_eq!(updated.name, "Enquiries");
        assert_eq!(updated.list_id, None);
        assert_eq!(fields_of(&updated).len(), 1);
        assert_eq!(get(&e.db, &e.owner, f.id).await.unwrap(), updated);

        // Another account's caller sees nothing.
        let nf = |r: AppResult<_>| matches!(r, Err(AppError::NotFound(_)));
        assert!(nf(get(&e.db, &e.stranger, f.id).await.map(|_| ())));
        assert!(nf(list(&e.db, &e.stranger, e.brand.id, PageRequest::all())
            .await
            .map(|_| ())));
        assert!(nf(create(
            &e.db,
            &e.stranger,
            e.brand.id,
            FormInput {
                name: "x".into(),
                list_id: None,
                subscribe_mode: SubscribeMode::Never,
                fields: vec![],
            },
        )
        .await
        .map(|_| ())));
        assert!(nf(delete(&e.db, &e.stranger, f.id).await));
        let mut i = input(f.id, &e.email("a"), serde_json::json!({"Topic": "x"}));
        assert!(nf(submit(&e.db, &e.stranger, APP, i.clone())
            .await
            .map(|_| ())));
        assert!(nf(list_submissions(
            &e.db,
            &e.stranger,
            f.id,
            None,
            PageRequest::all()
        )
        .await
        .map(|_| ())));
        assert!(nf(export_csv(&e.db, &e.stranger, f.id).await.map(|_| ())));

        // A key without forms:write may read but not write or submit.
        let read_only: ScopeSet = ScopeSet::all()
            .iter()
            .filter(|s| *s != Scope::FormsWrite)
            .collect();
        let ro = actor_of(e.owner.user_id, read_only);
        assert!(get(&e.db, &ro, f.id).await.is_ok());
        let forbidden =
            |r: AppResult<()>| matches!(r, Err(AppError::Forbidden | AppError::Denied(_)));
        assert!(forbidden(
            submit(&e.db, &ro, APP, i.clone()).await.map(|_| ())
        ));
        assert!(forbidden(delete(&e.db, &ro, f.id).await));
        assert!(forbidden(
            update(
                &e.db,
                &ro,
                f.id,
                FormInput {
                    name: "x".into(),
                    list_id: None,
                    subscribe_mode: SubscribeMode::Never,
                    fields: vec![],
                },
            )
            .await
            .map(|_| ())
        ));
        // Submissions come from API keys only: a browser session (or any
        // other caller) is refused with a reason, and nothing is stored.
        let before = count_submissions(&e.db, &e.owner, f.id).await.unwrap();
        for kind in [
            ActorKind::Session {
                session_id: "s".into(),
            },
            ActorKind::System,
        ] {
            let mut caller = e.owner.clone();
            caller.kind = kind;
            match submit(&e.db, &caller, APP, i.clone()).await {
                Err(err @ AppError::Denied(_)) => {
                    assert_eq!(err.code(), "FORBIDDEN");
                    assert_eq!(
                        err.public_message(),
                        "Form submissions are accepted from API keys only"
                    );
                }
                other => panic!("expected FORBIDDEN, got {other:?}"),
            }
        }
        assert_eq!(
            count_submissions(&e.db, &e.owner, f.id).await.unwrap(),
            before
        );
        // A session may still read forms and submissions.
        let mut session = e.owner.clone();
        session.kind = ActorKind::Session {
            session_id: "s".into(),
        };
        assert_eq!(get(&e.db, &session, f.id).await.unwrap().id, f.id);
        // And one without forms:read may submit but not read.
        let write_only = actor_of(e.owner.user_id, [Scope::FormsWrite].into_iter().collect());
        assert!(matches!(
            get(&e.db, &write_only, f.id).await,
            Err(AppError::Forbidden)
        ));
        i.email = e.email("w");
        let (s, outcome) = submit(&e.db, &write_only, APP, i).await.unwrap();
        assert_eq!(outcome, None);
        assert!(form_of(&e.db, &write_only, &s).await.unwrap().is_none());
        assert!(form_of(&e.db, &e.owner, &s).await.unwrap().is_some());

        // Deleting the form deletes its submissions.
        assert_eq!(count_submissions(&e.db, &e.owner, f.id).await.unwrap(), 1);
        delete(&e.db, &e.owner, f.id).await.unwrap();
        assert!(nf(get(&e.db, &e.owner, f.id).await.map(|_| ())));
        assert!(e.submissions(f.id).await.is_empty());
    }

    #[tokio::test]
    async fn db_save_time_validation() {
        let Some(e) = env("City:Text").await else {
            return;
        };
        let save = |mode, list_id: Option<i32>, fields| {
            create(
                &e.db,
                &e.owner,
                e.brand.id,
                FormInput {
                    name: "F".into(),
                    list_id,
                    subscribe_mode: mode,
                    fields,
                },
            )
        };
        // Birthday is synced but the list has no Date field of that name.
        let err = save(SubscribeMode::Always, Some(e.list.id), defs())
            .await
            .unwrap_err();
        assert_eq!(field_of(err), "fields.Birthday");
        // Subscribing needs a list.
        let err = save(SubscribeMode::WithMarketingConsent, None, vec![])
            .await
            .unwrap_err();
        assert_eq!(field_of(err), "listId");
        // Syncing needs a list too.
        let err = save(
            SubscribeMode::Never,
            None,
            vec![def("City", FieldKind::Text, false, true)],
        )
        .await
        .unwrap_err();
        assert_eq!(field_of(err), "fields.City");
        // A list of another brand is NOT_FOUND.
        let other = env("City:Text").await.unwrap();
        assert!(matches!(
            save(SubscribeMode::Always, Some(other.list.id), vec![]).await,
            Err(AppError::NotFound(_))
        ));
        let blank = create(
            &e.db,
            &e.owner,
            e.brand.id,
            FormInput {
                name: "  ".into(),
                list_id: None,
                subscribe_mode: SubscribeMode::Never,
                fields: vec![],
            },
        )
        .await
        .unwrap_err();
        assert_eq!(field_of(blank), "name");
        // A form that only stores submissions needs neither list nor fields.
        assert!(save(SubscribeMode::Never, None, vec![]).await.is_ok());
    }

    #[tokio::test]
    async fn db_submit_validation_writes_nothing() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let email = e.email("v");
        let fail = |fields: Json| {
            let i = input(f.id, &email, fields);
            async { field_of(submit(&e.db, &e.owner, APP, i).await.unwrap_err()) }
        };
        assert_eq!(
            fail(serde_json::json!({"City": "x", "Phone": "1"})).await,
            "fields.Phone"
        );
        assert_eq!(
            fail(serde_json::json!({"Member": true})).await,
            "fields.City"
        );
        assert_eq!(
            fail(serde_json::json!({"City": "x", "Birthday": "soon"})).await,
            "fields.Birthday"
        );
        let mut i = input(f.id, &email, serde_json::json!({"City": "x"}));
        i.consent.processing = false;
        assert_eq!(
            field_of(submit(&e.db, &e.owner, APP, i).await.unwrap_err()),
            "consent.processing"
        );
        let i = input(f.id, "not-an-email", serde_json::json!({"City": "x"}));
        assert_eq!(
            field_of(submit(&e.db, &e.owner, APP, i).await.unwrap_err()),
            "email"
        );
        assert!(e.submissions(f.id).await.is_empty());
        assert!(e.subscriber(&email).await.is_none());
    }

    #[tokio::test]
    async fn db_subscribe_modes() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let fields = serde_json::json!({"City": "Lyon", "Birthday": "2000-01-02", "Member": true, "Note": "hi"});

        // ALWAYS: a new subscriber with the synced fields and the locale.
        let always = e.form(SubscribeMode::Always, true).await;
        let a = e.email("always");
        let mut i = input(
            always.id,
            &format!("  {}  ", a.to_uppercase()),
            fields.clone(),
        );
        i.name = Some(" Jane ".into());
        i.locale = Some("fr".into());
        i.client_ip = Some("203.0.113.9".into());
        i.source = SubmitSource {
            page_url: Some(format!("https://example.com/join?{}", "q".repeat(3000))),
            referrer: Some("https://search.example.com/".into()),
            utm_campaign: Some("spring".into()),
            ..Default::default()
        };
        let (s, outcome) = submit(&e.db, &e.owner, APP, i).await.unwrap();
        assert_eq!(outcome, Some(SubscribeOutcome::Subscribed));
        assert_eq!(s.email, a);
        assert_eq!(s.name.as_deref(), Some("Jane"));
        assert_eq!(
            s.page_url.as_ref().map(|u| u.chars().count()),
            Some(MAX_PAGE_URL)
        );
        assert_eq!(
            e.subscriber(&a)
                .await
                .unwrap()
                .referrer
                .map(|r| r.chars().count()),
            Some(MAX_REFERRER)
        );
        assert_eq!(s.utm, Some(serde_json::json!({"campaign": "spring"})));
        assert_eq!(s.fields["Birthday"], "2000-01-02");
        assert_eq!(s.outcome.as_deref(), Some("subscribed"));
        let sub = e.subscriber(&a).await.unwrap();
        assert_eq!(s.subscriber_id, Some(sub.id));
        assert_eq!(sub.name.as_deref(), Some("Jane"));
        assert_eq!(sub.confirmed, Some(1));
        assert_eq!(sub.gdpr, Some(1));
        assert_eq!(subs::Source::from_db(sub.added_via), subs::Source::Form);
        assert_eq!(
            e.values(&a).await,
            [
                "City=Lyon",
                "Birthday=2000-01-02",
                "Member=true",
                "Locale=fr"
            ]
        );
        assert_eq!(
            subscriber_of(&e.db, &e.owner, &s)
                .await
                .unwrap()
                .unwrap()
                .id,
            sub.id
        );

        // WITH_MARKETING_CONSENT: stored either way, subscribed only with consent.
        let consent = e.form(SubscribeMode::WithMarketingConsent, true).await;
        let b = e.email("noconsent");
        let (s, outcome) = submit(&e.db, &e.owner, APP, input(consent.id, &b, fields.clone()))
            .await
            .unwrap();
        assert_eq!(outcome, None);
        assert_eq!(s.outcome, None);
        assert!(e.subscriber(&b).await.is_none());
        let c = e.email("consent");
        let mut i = input(consent.id, &c, fields.clone());
        i.consent.marketing = true;
        let (s, outcome) = submit(&e.db, &e.owner, APP, i).await.unwrap();
        assert_eq!(outcome, Some(SubscribeOutcome::Subscribed));
        assert!(s.consent_marketing);
        assert!(e.subscriber(&c).await.is_some());

        // NEVER: stored, nobody subscribed.
        let never = e.form(SubscribeMode::Never, true).await;
        let d = e.email("never");
        let mut i = input(never.id, &d, fields.clone());
        i.consent.marketing = true;
        let (s, outcome) = submit(&e.db, &e.owner, APP, i).await.unwrap();
        assert_eq!((outcome, s.subscriber_id), (None, None));
        assert!(e.subscriber(&d).await.is_none());
        assert_eq!(e.submissions(never.id).await.len(), 1);
    }

    #[tokio::test]
    async fn db_resubmission_updates_fields_and_name() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let a = e.email("again");
        let mut first = input(
            f.id,
            &a,
            serde_json::json!({"City": "Lyon", "Member": true}),
        );
        first.name = Some("Jane".into());
        submit(&e.db, &e.owner, APP, first).await.unwrap();
        let before = e.subscriber(&a).await.unwrap();

        let mut again = input(
            f.id,
            &a,
            serde_json::json!({"City": "Nantes", "Birthday": "1999-12-31"}),
        );
        again.name = Some("Jane Doe".into());
        let (s, outcome) = submit(&e.db, &e.owner, APP, again).await.unwrap();
        assert_eq!(outcome, Some(SubscribeOutcome::AlreadySubscribed));
        assert_eq!(s.subscriber_id, Some(before.id));
        let after = e.subscriber(&a).await.unwrap();
        assert_eq!(after.name.as_deref(), Some("Jane Doe"));
        // Given values replace, values not given are kept.
        assert_eq!(
            e.values(&a).await,
            [
                "City=Nantes",
                "Birthday=1999-12-31",
                "Member=true",
                "Locale="
            ]
        );
        assert_eq!(after.confirmed, before.confirmed);
        assert_eq!(after.join_date, before.join_date);
        assert_eq!(after.gdpr, before.gdpr);
        // Without a name the stored one stays.
        submit(
            &e.db,
            &e.owner,
            APP,
            input(f.id, &a, serde_json::json!({"City": "Brest"})),
        )
        .await
        .unwrap();
        let after = e.subscriber(&a).await.unwrap();
        assert_eq!(after.name.as_deref(), Some("Jane Doe"));
        assert_eq!(e.submissions(f.id).await.len(), 3);
    }

    #[tokio::test]
    async fn db_idempotent_retry() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let mut i = input(f.id, &e.email("retry"), serde_json::json!({"City": "Lyon"}));
        i.idempotency_key = Some(format!("key-{}", e.tag));
        let (first, o1) = submit(&e.db, &e.owner, APP, i.clone()).await.unwrap();
        let (second, o2) = submit(&e.db, &e.owner, APP, i.clone()).await.unwrap();
        assert_eq!(first.id, second.id);
        assert_eq!(o1, Some(SubscribeOutcome::Subscribed));
        assert_eq!(o2, o1);
        assert_eq!(e.submissions(f.id).await.len(), 1);
        // Two concurrent requests with one key store one submission.
        let mut race = input(f.id, &e.email("race"), serde_json::json!({"City": "Lyon"}));
        race.idempotency_key = Some(format!("race-{}", e.tag));
        let (x, y) = tokio::join!(
            submit(&e.db, &e.owner, APP, race.clone()),
            submit(&e.db, &e.owner, APP, race.clone())
        );
        assert_eq!(x.unwrap().0.id, y.unwrap().0.id);
        assert_eq!(e.submissions(f.id).await.len(), 2);
        // The key is per form: another form stores its own submission.
        let other = e.form(SubscribeMode::Always, true).await;
        i.form_id = other.id;
        let (third, o3) = submit(&e.db, &e.owner, APP, i).await.unwrap();
        assert_ne!(third.id, first.id);
        assert_eq!(o3, Some(SubscribeOutcome::AlreadySubscribed));
    }

    /// A row stored by an attempt whose subscribe step did not finish.
    /// `planned` is the list it was to join (outcome `pending`), or `None`
    /// when no subscribe was planned.
    async fn stranded(
        e: &Env,
        form: &forms::Model,
        email: &str,
        key: &str,
        marketing: bool,
        planned: Option<i32>,
    ) -> fs::Model {
        fs::ActiveModel {
            brand_id: Set(e.brand.id),
            form_id: Set(form.id),
            email: Set(email.into()),
            name: Set(Some("Ann Example".into())),
            locale: Set(Some("pt-BR".into())),
            fields: Set(serde_json::json!({"City": "Lyon"})),
            consent_processing: Set(true),
            consent_marketing: Set(marketing),
            consent_given_at: Set(1_700_000_000),
            subscribe_list_id: Set(planned),
            outcome: Set(planned.map(|_| PENDING.to_string())),
            idempotency_key: Set(Some(key.into())),
            created_at: Set(1_700_000_000),
            ..Default::default()
        }
        .insert(&e.db)
        .await
        .unwrap()
    }

    fn retry_of(form: &forms::Model, email: &str, key: &str) -> SubmitInput {
        let mut i = input(form.id, email, serde_json::json!({"City": "Paris"}));
        i.idempotency_key = Some(key.into());
        i
    }

    async fn stored(e: &Env, id: i32) -> fs::Model {
        fs::Entity::find_by_id(id)
            .one(&e.db)
            .await
            .unwrap()
            .unwrap()
    }

    async fn subscriber_count(e: &Env, email: &str) -> u64 {
        subscribers::Entity::find()
            .filter(subscribers::Column::Email.eq(email))
            .filter(subscribers::Column::List.eq(e.list.id))
            .count(&e.db)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn db_replay_finishes_a_failed_subscribe() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let (a, key) = (e.email("stranded"), format!("stranded-{}", e.tag));
        stranded(&e, &f, &a, &key, false, Some(e.list.id)).await;
        assert!(e.subscriber(&a).await.is_none());

        // The retry carries other values; the stored ones are what count.
        let retry = retry_of(&f, &a, &key);
        let (row, outcome) = submit(&e.db, &e.owner, APP, retry.clone()).await.unwrap();
        assert_eq!(outcome, Some(SubscribeOutcome::Subscribed));
        assert_eq!(outcome_of(&row), outcome);
        let sub = e.subscriber(&a).await.unwrap();
        assert_eq!(row.subscriber_id, Some(sub.id));
        assert_eq!(sub.name.as_deref(), Some("Ann Example"));
        assert_eq!(
            e.values(&a).await,
            ["City=Lyon", "Birthday=", "Member=", "Locale=pt-BR"]
        );
        let rows = e.submissions(f.id).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, row.id);
        assert_eq!(rows[0].outcome.as_deref(), Some("subscribed"));
        // Once the outcome is stored, a retry returns it without subscribing
        // again.
        let (again, o) = submit(&e.db, &e.owner, APP, retry).await.unwrap();
        assert_eq!((again.id, o), (row.id, outcome));

        // A row stored without a planned subscribe stays as it is: the
        // stored consent decides, not the retry's.
        let m = e.form(SubscribeMode::WithMarketingConsent, true).await;
        let (b, key) = (e.email("nomarketing"), format!("nomarketing-{}", e.tag));
        stranded(&e, &m, &b, &key, false, None).await;
        let mut retry = retry_of(&m, &b, &key);
        retry.consent.marketing = true;
        let (row, outcome) = submit(&e.db, &e.owner, APP, retry).await.unwrap();
        assert_eq!((outcome, row.outcome), (None, None));
        assert!(e.subscriber(&b).await.is_none());
    }

    #[tokio::test]
    async fn db_replay_follows_the_stored_plan_not_the_form() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let save = |id: i32, mode: SubscribeMode| {
            update(
                &e.db,
                &e.owner,
                id,
                FormInput {
                    name: "Waitlist".into(),
                    list_id: Some(e.list.id),
                    subscribe_mode: mode,
                    fields: defs(),
                },
            )
        };

        // NEVER → ALWAYS between the first attempt and the retry: nothing was
        // planned, so the retry subscribes nobody.
        let f = e.form(SubscribeMode::Never, true).await;
        let a = e.email("switched");
        let mut i = input(f.id, &a, serde_json::json!({"City": "Lyon"}));
        i.idempotency_key = Some(format!("switched-{}", e.tag));
        let (first, o) = submit(&e.db, &e.owner, APP, i.clone()).await.unwrap();
        assert_eq!(
            (o, first.outcome.clone(), first.subscribe_list_id),
            (None, None, None)
        );
        save(f.id, SubscribeMode::Always).await.unwrap();
        let (again, o) = submit(&e.db, &e.owner, APP, i).await.unwrap();
        assert_eq!((again.id, o, again.outcome), (first.id, None, None));
        assert!(e.subscriber(&a).await.is_none());

        // ALWAYS → NEVER with a subscribe still pending: the stored plan is
        // finished.
        let g = e.form(SubscribeMode::Always, true).await;
        let (b, key) = (e.email("planned"), format!("planned-{}", e.tag));
        stranded(&e, &g, &b, &key, false, Some(e.list.id)).await;
        save(g.id, SubscribeMode::Never).await.unwrap();
        let (_, o) = submit(&e.db, &e.owner, APP, retry_of(&g, &b, &key))
            .await
            .unwrap();
        assert_eq!(o, Some(SubscribeOutcome::Subscribed));
        assert!(e.subscriber(&b).await.is_some());

        // The planned list was deleted: the row is left with no outcome.
        let gone = lists::ActiveModel {
            app: Set(Some(e.brand.id)),
            user_id: Set(Some(e.owner.user_id)),
            name: Set(Some("Gone".into())),
            ..Default::default()
        }
        .insert(&e.db)
        .await
        .unwrap();
        let h = e.form(SubscribeMode::Always, true).await;
        let (c, key) = (e.email("gone"), format!("gone-{}", e.tag));
        let row = stranded(&e, &h, &c, &key, false, Some(gone.id)).await;
        crate::services::lists::delete(&e.db, &e.owner, gone.id)
            .await
            .unwrap();
        let (again, o) = submit(&e.db, &e.owner, APP, retry_of(&h, &c, &key))
            .await
            .unwrap();
        assert_eq!((again.id, o, again.outcome), (row.id, None, None));
        assert_eq!(stored(&e, row.id).await.outcome, None);
        assert!(e.subscriber(&c).await.is_none());
    }

    #[tokio::test]
    async fn db_subscribe_step_runs_once() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;

        // Of concurrent claims on one pending row exactly one wins.
        let row = stranded(
            &e,
            &f,
            &e.email("claim"),
            &format!("claim-{}", e.tag),
            false,
            Some(e.list.id),
        )
        .await;
        let (x, y) = tokio::join!(claim(&e.db, row.id), claim(&e.db, row.id));
        assert_eq!([x.unwrap(), y.unwrap()].iter().filter(|w| **w).count(), 1);

        // A row another attempt is still subscribing is returned as stored,
        // without a second subscribe, and its state never leaks.
        let (a, key) = (e.email("busy"), format!("busy-{}", e.tag));
        let row = stranded(&e, &f, &a, &key, false, Some(e.list.id)).await;
        move_outcome(&e.db, row.id, PENDING, Some(PROCESSING))
            .await
            .unwrap();
        let (again, o) = submit(&e.db, &e.owner, APP, retry_of(&f, &a, &key))
            .await
            .unwrap();
        assert_eq!((again.id, o), (row.id, None));
        assert_eq!(outcome_of(&again), None);
        assert_eq!(
            stored(&e, row.id).await.outcome.as_deref(),
            Some(PROCESSING)
        );
        assert!(e.subscriber(&a).await.is_none());
        let (_, csv) = export_csv(&e.db, &e.owner, f.id).await.unwrap();
        let csv = String::from_utf8(csv).unwrap();
        // The last column, the outcome, is empty for both rows.
        assert!(csv.lines().skip(1).all(|l| l.ends_with(',')), "{csv}");

        // Two concurrent first attempts with one key subscribe once.
        let b = e.email("race");
        let mut race = input(f.id, &b, serde_json::json!({"City": "Lyon"}));
        race.idempotency_key = Some(format!("race-{}", e.tag));
        let (x, y) = tokio::join!(
            submit(&e.db, &e.owner, APP, race.clone()),
            submit(&e.db, &e.owner, APP, race.clone())
        );
        let (x, y) = (x.unwrap(), y.unwrap());
        assert_eq!(x.0.id, y.0.id);
        assert!(
            x.1 == Some(SubscribeOutcome::Subscribed) || y.1 == Some(SubscribeOutcome::Subscribed)
        );
        assert_eq!(
            stored(&e, x.0.id).await.outcome.as_deref(),
            Some("subscribed")
        );
        assert_eq!(subscriber_count(&e, &b).await, 1);
    }

    #[tokio::test]
    async fn db_failed_subscribe_is_retried_once() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let (a, key) = (e.email("failed"), format!("failed-{}", e.tag));
        let row = stranded(&e, &f, &a, &key, false, Some(e.list.id)).await;
        // The claimed step fails (a lost connection, say): the error comes
        // back and the row returns to pending for the next retry.
        let failed = run_claimed(&e.db, row.clone(), |_| async {
            Err(AppError::Internal("connection lost".into()))
        })
        .await;
        assert!(matches!(failed, Err(AppError::Internal(_))));
        assert_eq!(stored(&e, row.id).await.outcome.as_deref(), Some(PENDING));
        assert!(e.subscriber(&a).await.is_none());

        // A retry finishes it, and later retries do not subscribe again.
        let retry = retry_of(&f, &a, &key);
        let (done, o) = submit(&e.db, &e.owner, APP, retry.clone()).await.unwrap();
        assert_eq!((done.id, o), (row.id, Some(SubscribeOutcome::Subscribed)));
        let (again, o) = submit(&e.db, &e.owner, APP, retry).await.unwrap();
        assert_eq!((again.id, o), (row.id, Some(SubscribeOutcome::Subscribed)));
        assert_eq!(subscriber_count(&e, &a).await, 1);
        assert_eq!(e.submissions(f.id).await.len(), 1);
    }

    #[tokio::test]
    async fn db_long_email_cannot_join_a_list() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        // `subscribers.email` holds 100 characters.
        let sized = |n: usize, who: &str| {
            let domain = format!("@{who}.example.com");
            format!("{}{domain}", "l".repeat(n - domain.len()))
        };
        let (fits, long) = (sized(100, "fits"), sized(101, "long"));
        let fields = serde_json::json!({"City": "Lyon"});
        let always = e.form(SubscribeMode::Always, true).await;
        let err = submit(
            &e.db,
            &e.owner,
            APP,
            input(always.id, &long, fields.clone()),
        )
        .await
        .unwrap_err();
        match err {
            AppError::Validation { field, message } => {
                assert_eq!(field, "email");
                assert_eq!(
                    message,
                    "Email addresses longer than 100 characters can't join a list"
                );
            }
            other => panic!("expected VALIDATION, got {other:?}"),
        }
        assert!(e.submissions(always.id).await.is_empty());
        let (_, o) = submit(
            &e.db,
            &e.owner,
            APP,
            input(always.id, &fits, fields.clone()),
        )
        .await
        .unwrap();
        assert_eq!(o, Some(SubscribeOutcome::Subscribed));
        assert!(e.subscriber(&fits).await.is_some());

        // Only a submission that subscribes is limited.
        let consent = e.form(SubscribeMode::WithMarketingConsent, true).await;
        let (_, o) = submit(
            &e.db,
            &e.owner,
            APP,
            input(consent.id, &long, fields.clone()),
        )
        .await
        .unwrap();
        assert_eq!(o, None);
        let mut marketing = input(consent.id, &long, fields.clone());
        marketing.consent.marketing = true;
        let err = submit(&e.db, &e.owner, APP, marketing).await.unwrap_err();
        assert_eq!(field_of(err), "email");
        let never = e.form(SubscribeMode::Never, true).await;
        let longest = sized(254, "never");
        let (row, _) = submit(&e.db, &e.owner, APP, input(never.id, &longest, fields))
            .await
            .unwrap();
        assert_eq!(row.email, longest);
        assert_eq!(e.submissions(consent.id).await.len(), 1);
    }

    #[tokio::test]
    async fn db_long_name_is_cut_for_the_subscriber() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let a = e.email("named");
        let named = |name: String| {
            let mut i = input(f.id, &a, serde_json::json!({"City": "Lyon"}));
            i.name = Some(name);
            i
        };
        let first = format!("A{}", "n".repeat(MAX_NAME - 1));
        let (row, o) = submit(&e.db, &e.owner, APP, named(first.clone()))
            .await
            .unwrap();
        assert_eq!(o, Some(SubscribeOutcome::Subscribed));
        assert_eq!(row.name.as_deref(), Some(first.as_str()));
        let sub = e.subscriber(&a).await.unwrap();
        let cut: String = first.chars().take(MAX_SUBSCRIBER_NAME).collect();
        assert_eq!(sub.name.as_deref(), Some(cut.as_str()));

        // A resubmission updates the name through `update_from_form`, also
        // cut.
        let second = format!("B{}", "m".repeat(MAX_NAME - 1));
        let (row, o) = submit(&e.db, &e.owner, APP, named(second.clone()))
            .await
            .unwrap();
        assert_eq!(o, Some(SubscribeOutcome::AlreadySubscribed));
        assert_eq!(row.name.as_deref(), Some(second.as_str()));
        let cut: String = second.chars().take(MAX_SUBSCRIBER_NAME).collect();
        assert_eq!(
            e.subscriber(&a).await.unwrap().name.as_deref(),
            Some(cut.as_str())
        );
    }

    #[tokio::test]
    async fn db_unsubscribed_person_needs_marketing_consent() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let a = e.email("left");
        let mut first = input(f.id, &a, serde_json::json!({"City": "Lyon"}));
        first.name = Some("Ann".into());
        submit(&e.db, &e.owner, APP, first).await.unwrap();
        let sub = e.subscriber(&a).await.unwrap();
        let mut left: subscribers::ActiveModel = sub.clone().into();
        left.unsubscribed = Set(Some(1));
        left.update(&e.db).await.unwrap();

        // Without marketing consent they stay unsubscribed and untouched.
        let mut again = input(f.id, &a, serde_json::json!({"City": "Paris"}));
        again.name = Some("Changed".into());
        let (row, o) = submit(&e.db, &e.owner, APP, again.clone()).await.unwrap();
        assert_eq!(o, Some(SubscribeOutcome::Unsubscribed));
        assert_eq!(row.outcome.as_deref(), Some("unsubscribed"));
        assert_eq!(outcome_of(&row), o);
        assert_eq!(row.subscriber_id, Some(sub.id));
        let after = e.subscriber(&a).await.unwrap();
        assert_eq!(after.unsubscribed, Some(1));
        assert_eq!(after.name.as_deref(), Some("Ann"));
        assert_eq!(e.values(&a).await[0], "City=Lyon");

        // With marketing consent the person opts back in.
        again.consent.marketing = true;
        let (_, o) = submit(&e.db, &e.owner, APP, again).await.unwrap();
        assert_eq!(o, Some(SubscribeOutcome::Subscribed));
        let after = e.subscriber(&a).await.unwrap();
        assert_eq!(after.unsubscribed, Some(0));
        assert_eq!(after.name.as_deref(), Some("Changed"));
        assert_eq!(e.values(&a).await[0], "City=Paris");
    }

    #[tokio::test]
    async fn db_binding_a_list_needs_subscriber_scopes() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let scoped = |extra: &[Scope]| {
            let scopes = [Scope::FormsRead, Scope::FormsWrite]
                .into_iter()
                .chain(extra.iter().copied())
                .collect();
            actor_of(e.owner.user_id, scopes)
        };
        let forms_only = scoped(&[]);
        let input_for = |list: Option<i32>, mode| FormInput {
            name: "Signup".into(),
            list_id: list,
            subscribe_mode: mode,
            fields: Vec::new(),
        };
        let forbidden = |r: AppResult<forms::Model>| matches!(r, Err(AppError::Forbidden));
        let list = Some(e.list.id);
        for mode in [SubscribeMode::Always, SubscribeMode::WithMarketingConsent] {
            assert!(forbidden(
                create(&e.db, &forms_only, e.brand.id, input_for(list, mode)).await
            ));
        }
        // Both scopes are needed.
        for extra in [Scope::SubscribersWrite, Scope::ListsRead] {
            let partial = scoped(&[extra]);
            let r = create(
                &e.db,
                &partial,
                e.brand.id,
                input_for(list, SubscribeMode::Always),
            )
            .await;
            assert!(forbidden(r), "{extra:?}");
        }
        let full = scoped(&[Scope::SubscribersWrite, Scope::ListsRead]);
        assert!(
            create(
                &e.db,
                &full,
                e.brand.id,
                input_for(list, SubscribeMode::Always)
            )
            .await
            .is_ok()
        );

        // A NEVER form, with or without a list, needs forms:write only.
        let never = create(
            &e.db,
            &forms_only,
            e.brand.id,
            input_for(list, SubscribeMode::Never),
        )
        .await
        .unwrap();
        create(
            &e.db,
            &forms_only,
            e.brand.id,
            input_for(None, SubscribeMode::Never),
        )
        .await
        .unwrap();
        // It cannot turn subscribing on, nor save a form an owner bound.
        assert!(forbidden(
            update(
                &e.db,
                &forms_only,
                never.id,
                input_for(list, SubscribeMode::Always)
            )
            .await
        ));
        let bound = e.form(SubscribeMode::Always, true).await;
        let rename = FormInput {
            name: "Renamed".into(),
            list_id: list,
            subscribe_mode: SubscribeMode::Always,
            fields: defs(),
        };
        assert!(forbidden(
            update(&e.db, &forms_only, bound.id, rename).await
        ));
        assert_eq!(
            get(&e.db, &e.owner, bound.id).await.unwrap().name,
            "Waitlist"
        );

        // It still submits to the bound form, which subscribes.
        let a = e.email("bound");
        let (_, o) = submit(
            &e.db,
            &forms_only,
            APP,
            input(bound.id, &a, serde_json::json!({"City": "Lyon"})),
        )
        .await
        .unwrap();
        assert_eq!(o, Some(SubscribeOutcome::Subscribed));
        assert!(e.subscriber(&a).await.is_some());
    }

    #[tokio::test]
    async fn db_listing_search_and_csv() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Never, true).await;
        for who in ["ann", "bob", "cat"] {
            let mut i = input(f.id, &e.email(who), serde_json::json!({"City": "Lyon"}));
            i.name = Some(format!("{who} Example"));
            submit(&e.db, &e.owner, APP, i).await.unwrap();
        }
        let all = list_submissions(&e.db, &e.owner, f.id, None, PageRequest::all())
            .await
            .unwrap();
        assert_eq!(all.total, 3);
        // Newest first.
        assert!(all.items[0].id > all.items[2].id);
        let hit = list_submissions(&e.db, &e.owner, f.id, Some("BOB"), PageRequest::all())
            .await
            .unwrap();
        assert_eq!(hit.total, 1);
        assert_eq!(hit.items[0].email, e.email("bob"));
        let (_, csv) = export_csv(&e.db, &e.owner, f.id).await.unwrap();
        let csv = String::from_utf8(csv).unwrap();
        assert_eq!(csv.lines().count(), 4);
        assert!(csv.lines().nth(1).unwrap().contains(&e.email("ann")));
    }

    #[tokio::test]
    async fn db_list_delete_detaches_forms() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        crate::services::lists::delete(&e.db, &e.owner, e.list.id)
            .await
            .unwrap();
        let f = get(&e.db, &e.owner, f.id).await.unwrap();
        assert_eq!(f.list_id, None);
        assert_eq!(mode_of(&f), SubscribeMode::Never);
        // It still collects submissions.
        let (_, outcome) = submit(
            &e.db,
            &e.owner,
            APP,
            input(f.id, &e.email("x"), serde_json::json!({"City": "Lyon"})),
        )
        .await
        .unwrap();
        assert_eq!(outcome, None);
        assert_eq!(e.submissions(f.id).await.len(), 1);
    }

    #[tokio::test]
    async fn db_data_deletion_removes_submissions() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        let (gone, keep) = (e.email("gone"), e.email("keep"));
        for who in [&gone, &gone, &keep] {
            submit(
                &e.db,
                &e.owner,
                APP,
                input(f.id, who, serde_json::json!({"City": "Lyon"})),
            )
            .await
            .unwrap();
        }
        let sub = e.subscriber(&gone).await.unwrap();
        let token = crate::services::public::deletion_token(
            e.list.id,
            sub.id,
            chrono::Utc::now().timestamp() + 600,
        );
        assert!(
            crate::services::public::confirm_data_deletion(&e.db, &token)
                .await
                .unwrap()
        );
        let left = e.submissions(f.id).await;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].email, keep);
        assert!(e.subscriber(&gone).await.is_none());
    }

    #[tokio::test]
    async fn db_brand_delete_removes_forms() {
        let Some(e) = env(LIST_FIELDS).await else {
            return;
        };
        let f = e.form(SubscribeMode::Always, true).await;
        submit(
            &e.db,
            &e.owner,
            APP,
            input(f.id, &e.email("b"), serde_json::json!({"City": "Lyon"})),
        )
        .await
        .unwrap();
        let rule = crate::services::rules::create(
            &e.db,
            &e.owner,
            e.brand.id,
            crate::services::rules::RuleInput {
                trigger: crate::services::rules::Trigger::FormSubmitted,
                action: crate::services::rules::Action::Notify,
                notification_email: Some("ops@example.com".into()),
                webhook_url: None,
                list_id: None,
                autoresponder_id: None,
                form_id: Some(f.id),
            },
        )
        .await
        .unwrap();
        let uploads = std::env::temp_dir().join(format!("mailer-forms-{}", e.tag));
        crate::services::brands::delete(&e.db, &e.owner, uploads.to_str().unwrap(), e.brand.id)
            .await
            .unwrap();
        assert!(
            forms::Entity::find_by_id(f.id)
                .one(&e.db)
                .await
                .unwrap()
                .is_none()
        );
        assert!(e.submissions(f.id).await.is_empty());
        assert!(
            crate::database::entities::rules::Entity::find_by_id(rule.id)
                .one(&e.db)
                .await
                .unwrap()
                .is_none()
        );
    }
}
