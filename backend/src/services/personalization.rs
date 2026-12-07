//! Personalization of outbound email: Liquid (`{{ subscriber.name }}`,
//! `{% if … %}`) plus the legacy bracket tags (`[Name]`,
//! `[Name, fallback=…]`, `[Field]`, `[unsubscribe]`, `<unsubscribe>…`,
//! `[webversion]`, `[preferences]`, date tags). Click-tracking link rewrite
//! and the open pixel live here too, as do the editor's tag presets and the
//! `resolvePreview` renderer.
//!
//! Render order per message: Liquid (parsed once per send loop, see
//! [`Prepared`]), then the legacy tag pass, then MJML compilation. Liquid
//! runs on the stored template rather than on legacy output so subscriber
//! data is never parsed as template code, and so one parse serves every
//! recipient. If Liquid can't be parsed or rendered, the email still goes
//! out: legacy tags are rendered and Liquid markup is stripped.

use std::collections::HashMap;
use std::sync::OnceLock;

use chrono::Datelike;
use regex::Regex;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder,
};
use serde_json::Value as Json;

use crate::auth::Actor;
use crate::database::entities::{
    links, lists as lists_entity, seg, subscribers as subscribers_entity,
};
use crate::services::authz;
use crate::services::liquid::{self as lq, Obj};
use crate::services::lists::{CustomField, CustomFieldType, parse_custom_fields};
use crate::utils::errors::{AppError, AppResult};
use crate::utils::opaque_id::{Campaign, Link, List, OpaqueId, Segment, Subscriber};

/// Per-recipient context used when rendering a body.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub subscriber_id: i32,
    pub list_id: i32,
    pub campaign_id: i32,
    /// Set when rendering an autoresponder email (`campaign_id` is then 0):
    /// its tracked links belong to the autoresponder email.
    pub ares_email_id: Option<i32>,
    pub email: String,
    pub name: String,
    /// Decoded custom-field values keyed by case-insensitive field name.
    pub custom_fields: HashMap<String, String>,
    /// Custom-field types for date formatting.
    pub custom_field_types: HashMap<String, CustomFieldType>,
    /// The list's custom fields in schema order, with this subscriber's raw
    /// value (Liquid `subscriber.<slug>`).
    pub fields: Vec<(CustomField, String)>,
    pub country: String,
    /// Join date (Unix seconds).
    pub joined_at: Option<i64>,
    /// Ids of the segments the subscriber is in (see [`SegmentCache`]).
    pub segments: Vec<i32>,
    pub brand_name: String,
    pub list_name: String,
    /// `(subject, title)` when rendering a campaign or autoresponder email.
    pub campaign: Option<(String, String)>,
    /// Double opt-in link (`links.confirm`), only in the confirmation email.
    pub confirm_url: Option<String>,
    /// Base URL (e.g. `https://mailer.example.com`) used to build tracking
    /// + unsubscribe links.
    pub app_url: String,
}

impl Context {
    /// Build a `Context` from raw model + list strings.
    pub fn build(
        subscriber: &subscribers_entity::Model,
        list_id: i32,
        campaign_id: i32,
        list_custom_fields: &str,
        app_url: impl Into<String>,
    ) -> Self {
        let names: Vec<_> = parse_custom_fields(list_custom_fields);
        let values: Vec<&str> = subscriber
            .custom_fields
            .as_deref()
            .unwrap_or("")
            .split("%s%")
            .collect();

        let mut custom_fields = HashMap::new();
        let mut custom_field_types = HashMap::new();
        let mut fields = Vec::with_capacity(names.len());
        for (idx, cf) in names.into_iter().enumerate() {
            let v = values.get(idx).copied().unwrap_or("").to_string();
            custom_fields.insert(cf.name.to_ascii_lowercase(), v.clone());
            custom_field_types.insert(cf.name.to_ascii_lowercase(), cf.kind);
            fields.push((cf, v));
        }

        Context {
            subscriber_id: subscriber.id,
            list_id,
            campaign_id,
            email: subscriber.email.clone().unwrap_or_default(),
            name: subscriber.name.clone().unwrap_or_default(),
            custom_fields,
            custom_field_types,
            fields,
            country: subscriber.country.clone().unwrap_or_default(),
            joined_at: subscriber.join_date.or(subscriber.timestamp),
            app_url: app_url.into(),
            ..Default::default()
        }
    }

    pub fn with_brand(mut self, name: impl Into<String>) -> Self {
        self.brand_name = name.into();
        self
    }

    pub fn with_list(mut self, name: impl Into<String>) -> Self {
        self.list_name = name.into();
        self
    }

    pub fn with_campaign(mut self, subject: impl Into<String>, title: impl Into<String>) -> Self {
        self.campaign = Some((subject.into(), title.into()));
        self
    }

    pub fn with_ares_email(mut self, id: i32) -> Self {
        self.ares_email_id = Some(id);
        self
    }

    pub fn with_confirm_url(mut self, url: impl Into<String>) -> Self {
        self.confirm_url = Some(url.into());
        self
    }

    pub fn with_segments(mut self, segments: Vec<i32>) -> Self {
        self.segments = segments;
        self
    }

    /// Render an `[unsubscribe]` URL pointing at our public endpoint.
    pub fn unsubscribe_url(&self) -> String {
        format!(
            "{}/unsubscribe/{}/{}",
            trim_slash(&self.app_url),
            OpaqueId::<List>::new(self.list_id),
            OpaqueId::<Subscriber>::new(self.subscriber_id),
        )
    }

    /// RFC 2369 / RFC 8058 headers for bulk mail (campaigns and
    /// autoresponders): `List-Unsubscribe` pointing at the one-click
    /// endpoint (`POST /unsubscribe/:list/:subscriber`) under `base_url`
    /// (the brand's custom domain when configured), and
    /// `List-Unsubscribe-Post: List-Unsubscribe=One-Click`.
    pub fn list_unsubscribe_headers(&self, base_url: &str) -> Vec<(String, String)> {
        let url = format!(
            "{}/unsubscribe/{}/{}",
            trim_slash(base_url),
            OpaqueId::<List>::new(self.list_id),
            OpaqueId::<Subscriber>::new(self.subscriber_id),
        );
        vec![
            ("List-Unsubscribe".into(), format!("<{url}>")),
            (
                "List-Unsubscribe-Post".into(),
                "List-Unsubscribe=One-Click".into(),
            ),
        ]
    }

    /// `[webversion]` URL: `/w/:campaign/:subscriber`, or
    /// `/w/ar/:ares_email/:subscriber` for an autoresponder email.
    pub fn webversion_url(&self) -> String {
        let subscriber = OpaqueId::<Subscriber>::new(self.subscriber_id);
        match self.ares_email_id {
            Some(id) => format!(
                "{}/w/ar/{}/{subscriber}",
                trim_slash(&self.app_url),
                OpaqueId::<crate::utils::opaque_id::AresEmail>::new(id),
            ),
            None => format!(
                "{}/w/{}/{subscriber}",
                trim_slash(&self.app_url),
                OpaqueId::<Campaign>::new(self.campaign_id),
            ),
        }
    }

    /// Render a `[preferences]` URL — points at the brand-wide subscription
    /// preferences page so the subscriber can toggle which lists they're on.
    pub fn preferences_url(&self) -> String {
        format!(
            "{}/subscription/{}/{}",
            trim_slash(&self.app_url),
            OpaqueId::<List>::new(self.list_id),
            OpaqueId::<Subscriber>::new(self.subscriber_id),
        )
    }

    /// The Liquid globals for this recipient. See the module docs of
    /// [`crate::services::liquid`] for lenient lookups.
    pub fn globals(&self) -> Obj {
        let mut subscriber = Obj::new()
            .str("name", self.name.clone())
            .str("email", self.email.clone())
            .str("country", self.country.clone());
        let mut parts = self.name.split_whitespace();
        subscriber.set("first_name", lq_str(parts.next().unwrap_or("").to_string()));
        let last = parts.collect::<Vec<_>>().join(" ");
        if !last.is_empty() {
            subscriber.set("last_name", lq_str(last));
        }
        if let Some(ts) = self.joined_at.filter(|t| *t > 0) {
            subscriber.set("joined_at", lq::timestamp_value(ts));
        }
        let fields: Vec<CustomField> = self.fields.iter().map(|(f, _)| f.clone()).collect();
        for (key, (f, raw)) in lq::field_keys(&fields).into_iter().zip(&self.fields) {
            subscriber.set(key, lq::field_value(f.kind, raw));
        }
        subscriber.set(
            "segments",
            liquid::model::Value::Array(
                self.segments
                    .iter()
                    .map(|id| lq_str(OpaqueId::<Segment>::new(*id).to_string()))
                    .collect(),
            ),
        );

        let now = chrono::Local::now();
        let mut g = Obj::new()
            .with("subscriber", subscriber)
            .with(
                "list",
                Obj::new()
                    .str("name", self.list_name.clone())
                    .str("id", OpaqueId::<List>::new(self.list_id).to_string()),
            )
            .with("brand", Obj::new().str("name", self.brand_name.clone()))
            .with("links", {
                let links = Obj::new()
                    .str("unsubscribe", self.unsubscribe_url())
                    .str("webversion", self.webversion_url())
                    .str("preferences", self.preferences_url());
                match &self.confirm_url {
                    Some(u) => links.str("confirm", u.clone()),
                    None => links,
                }
            })
            .with("today", lq::timestamp_value(now.timestamp()))
            .with(
                "date",
                Obj::new()
                    .str("day", weekday_name(now.weekday()))
                    .str("day_number", format!("{:02}", now.day()))
                    .str("month", month_name(now.month()))
                    .str("month_number", format!("{:02}", now.month()))
                    .str("year", now.year().to_string()),
            );
        if let Some((subject, title)) = &self.campaign {
            g.set(
                "campaign",
                Obj::new()
                    .str("subject", subject.clone())
                    .str("title", title.clone()),
            );
        }
        g
    }
}

fn lq_str(s: String) -> liquid::model::Value {
    liquid::model::Value::scalar(s)
}

fn trim_slash(s: &str) -> &str {
    s.trim_end_matches('/')
}

// ── Rendering ───────────────────────────────────────────────────────────────

/// A body prepared for many recipients: the Liquid template is parsed once.
pub struct Prepared {
    source: String,
    /// `None` when the body has no Liquid markup; `Err` when it doesn't parse.
    liquid: Option<Result<lq::Template, String>>,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("len", &self.source.len())
            .field("liquid", &self.liquid.as_ref().map(|r| r.is_ok()))
            .finish()
    }
}

impl Prepared {
    pub fn new(source: &str) -> Self {
        let liquid = lq::has_liquid(source).then(|| {
            lq::parse(source).inspect_err(
                |e| tracing::warn!(error = %e, "Liquid parse failed; rendering legacy tags only"),
            )
        });
        Self {
            source: source.to_string(),
            liquid,
        }
    }

    /// Whether the body references `name` anywhere (cheap pre-check).
    pub fn mentions(&self, name: &str) -> bool {
        self.source.contains(name)
    }
}

/// Liquid, then legacy tags. `Err` carries the Liquid error.
fn try_render_text(p: &Prepared, ctx: &Context) -> Result<String, String> {
    match &p.liquid {
        None => Ok(render_legacy(&p.source, ctx)),
        Some(Err(e)) => Err(e.clone()),
        Some(Ok(t)) => lq::render(t, &ctx.globals()).map(|out| render_legacy(&out, ctx)),
    }
}

/// Liquid + legacy tags, without MJML compilation. Never fails: on a Liquid
/// error the legacy-rendered source is returned with Liquid markup removed.
pub fn render_text(p: &Prepared, ctx: &Context) -> String {
    try_render_text(p, ctx).unwrap_or_else(|e| {
        if matches!(p.liquid, Some(Ok(_))) {
            tracing::warn!(error = %e, subscriber = ctx.subscriber_id, "Liquid render failed; using legacy rendering");
        }
        render_legacy(&lq::strip(&p.source), ctx)
    })
}

/// Render a prepared body for one recipient (Liquid, legacy tags, MJML).
pub fn render_prepared(p: &Prepared, ctx: &Context) -> String {
    compile_mjml(render_text(p, ctx))
}

/// Render a body with all personalization substituted (parses on every
/// call: use [`Prepared`] in send loops).
pub fn render(body: &str, ctx: &Context) -> String {
    render_prepared(&Prepared::new(body), ctx)
}

/// If the body is written in MJML, compile it to responsive HTML.
fn compile_mjml(out: String) -> String {
    if (out.contains("<mjml") || out.contains("<mj-"))
        && let Ok(root) = mrml::parse(&out)
    {
        let opts = mrml::prelude::render::RenderOptions::default();
        if let Ok(html) = root.element.render(&opts) {
            return html;
        }
    }
    out
}

/// Legacy bracket tags.
///
/// 1. `[Email]`, `[Name]` → subscriber values
/// 2. `[Field, fallback=value]` → custom field value or fallback
/// 3. `[Field]` (alone) → custom field value or empty string
/// 4. `[unsubscribe]` → URL
/// 5. `<unsubscribe>…</unsubscribe>` → `<a href="…">…</a>`
/// 6. `[webversion]`, `[preferences]` → URL
/// 7. `[currentday]`, `[currentmonth]`, `[currentyear]`,
///    `[currentdaynumber]`, `[currentmonthnumber]` → today's values
pub fn render_legacy(body: &str, ctx: &Context) -> String {
    if !body.contains('[') && !body.contains("<unsubscribe") {
        return body.to_string();
    }
    let mut out = body.to_string();

    // Date tags first (cheap, no regex).
    let now = chrono::Local::now();
    out = out
        .replace("[currentdaynumber]", &format!("{:02}", now.day()))
        .replace("[currentday]", weekday_name(now.weekday()))
        .replace("[currentmonthnumber]", &format!("{:02}", now.month()))
        .replace("[currentmonth]", month_name(now.month()))
        .replace("[currentyear]", &now.year().to_string());

    // [Tag, fallback=...] — must come before the bare-tag pass.
    out = fallback_re()
        .replace_all(&out, |caps: &regex::Captures| {
            let field = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            let fallback = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            substitute_field(field, ctx).unwrap_or_else(|| fallback.to_string())
        })
        .into_owned();

    // <unsubscribe>label</unsubscribe> → <a href="…">label</a>
    out = unsub_html_re()
        .replace_all(&out, |caps: &regex::Captures| {
            let inner = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            format!(r#"<a href="{}">{inner}</a>"#, ctx.unsubscribe_url())
        })
        .into_owned();

    // Bare [Tag] — Email/Name first, then custom fields, then known special tags.
    bare_re()
        .replace_all(&out, |caps: &regex::Captures| {
            let raw = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            substitute_field(raw, ctx).unwrap_or_else(|| caps[0].to_string())
        })
        .into_owned()
}

fn substitute_field(field: &str, ctx: &Context) -> Option<String> {
    match field.to_ascii_lowercase().as_str() {
        "email" => Some(ctx.email.clone()),
        "name" => Some(ctx.name.clone()),
        "unsubscribe" => Some(ctx.unsubscribe_url()),
        "webversion" => Some(ctx.webversion_url()),
        "preferences" => Some(ctx.preferences_url()),
        other => ctx
            .custom_fields
            .get(other)
            .map(|v| format_custom_field(other, v, ctx)),
    }
}

fn format_custom_field(key: &str, raw: &str, ctx: &Context) -> String {
    if raw.is_empty() {
        return String::new();
    }
    match ctx.custom_field_types.get(key) {
        Some(CustomFieldType::Date) => {
            // Date custom fields are stored as Unix epochs.
            if let Ok(ts) = raw.parse::<i64>()
                && let Some(dt) = chrono::DateTime::<chrono::Utc>::from_timestamp(ts, 0)
            {
                return dt.format("%b %d, %Y").to_string();
            }
            raw.to_string()
        }
        _ => raw.to_string(),
    }
}

// ── Validation ──────────────────────────────────────────────────────────────

/// Check that `src` parses as Liquid; the error names `field` (`content`,
/// `plainText`, `subject`) and carries the parser message.
pub fn validate(field: &str, src: &str) -> AppResult<()> {
    if !lq::has_liquid(src) {
        return Ok(());
    }
    lq::parse(src)
        .map(|_| ())
        .map_err(|e| AppError::validation(field, format!("Liquid syntax error: {e}")))
}

/// Validate the parts of an email body that are present.
pub fn validate_email(
    html: Option<&str>,
    plain: Option<&str>,
    subject: Option<&str>,
) -> AppResult<()> {
    if let Some(s) = subject {
        validate("subject", s)?;
    }
    if let Some(h) = html {
        validate("content", h)?;
    }
    if let Some(p) = plain {
        validate("plainText", p)?;
    }
    Ok(())
}

// ── Segment memberships ─────────────────────────────────────────────────────

/// Segment memberships for one send loop, computed once per list (with
/// [`crate::services::segments::get_matching_subscriber_ids`]) and only when
/// the content mentions `segments`.
#[derive(Debug, Default)]
pub struct SegmentCache {
    enabled: bool,
    /// list id → subscriber id → segment ids.
    by_list: HashMap<i32, HashMap<i32, Vec<i32>>>,
}

impl SegmentCache {
    /// Enabled when any of `bodies` references `segments`.
    pub fn for_bodies(bodies: &[&Prepared]) -> Self {
        Self {
            enabled: bodies.iter().any(|b| b.mentions("segments")),
            by_list: HashMap::new(),
        }
    }

    /// Always compute memberships (previews).
    pub fn enabled() -> Self {
        Self {
            enabled: true,
            by_list: HashMap::new(),
        }
    }

    /// Segment ids of a subscriber. A lookup failure is logged and treated
    /// as "in no segment" so a send never stops over it.
    pub async fn segments_of(
        &mut self,
        db: &DatabaseConnection,
        list_id: i32,
        subscriber_id: i32,
    ) -> Vec<i32> {
        if !self.enabled || list_id <= 0 {
            return Vec::new();
        }
        if let std::collections::hash_map::Entry::Vacant(slot) = self.by_list.entry(list_id) {
            let members = list_memberships(db, list_id).await.unwrap_or_else(|e| {
                tracing::warn!(list = list_id, error = ?e, "segment memberships unavailable");
                HashMap::new()
            });
            slot.insert(members);
        }
        self.by_list
            .get(&list_id)
            .and_then(|m| m.get(&subscriber_id))
            .cloned()
            .unwrap_or_default()
    }
}

/// subscriber id → ids of the list's segments they match.
async fn list_memberships(
    db: &DatabaseConnection,
    list_id: i32,
) -> AppResult<HashMap<i32, Vec<i32>>> {
    let mut members: HashMap<i32, Vec<i32>> = HashMap::new();
    let segs = seg::Entity::find()
        .filter(seg::Column::List.eq(list_id))
        .order_by_asc(seg::Column::Id)
        .all(db)
        .await?;
    for s in segs {
        for sub in crate::services::segments::get_matching_subscriber_ids(db, s.id, list_id).await?
        {
            members.entry(sub).or_default().push(s.id);
        }
    }
    Ok(members)
}

// ── Editor presets ──────────────────────────────────────────────────────────

/// A value tag (Templatical `MergeTag`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct MergeTagDef {
    pub label: String,
    pub value: String,
    pub group: Option<String>,
    pub sample: Option<String>,
    pub description: Option<String>,
}

/// A logic tag pair (Templatical `LogicPair`); an empty `close` marks a
/// standalone tag such as `{% else %}` (Templatical `LogicTag`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct LogicTagDef {
    pub label: String,
    pub open: String,
    pub close: String,
    pub group: Option<String>,
    pub description: Option<String>,
}

/// A display condition (Templatical `DisplayCondition`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct DisplayConditionDef {
    pub label: String,
    pub before: String,
    pub after: String,
    pub group: Option<String>,
    pub description: Option<String>,
}

/// Everything the editor needs for the `liquid` syntax preset.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct PersonalizationTags {
    /// Always `liquid`.
    pub syntax: String,
    pub merge_tags: Vec<MergeTagDef>,
    pub logic_tags: Vec<LogicTagDef>,
    pub display_conditions: Vec<DisplayConditionDef>,
}

const DATE_FMT: &str = "%B %-d, %Y";

fn mt(label: &str, value: String, group: &str, sample: &str, desc: &str) -> MergeTagDef {
    MergeTagDef {
        label: label.into(),
        value,
        group: Some(group.into()),
        sample: (!sample.is_empty()).then(|| sample.to_string()),
        description: Some(desc.into()),
    }
}

fn pair(label: String, open: String, close: &str, group: &str, desc: String) -> LogicTagDef {
    LogicTagDef {
        label,
        open,
        close: close.into(),
        group: Some(group.into()),
        description: Some(desc),
    }
}

fn cond(
    label: String,
    before: String,
    after: &str,
    group: &str,
    desc: String,
) -> DisplayConditionDef {
    DisplayConditionDef {
        label,
        before,
        after: after.into(),
        group: Some(group.into()),
        description: Some(desc),
    }
}

/// Tag presets for a brand (`fields`/`segments` empty) or a list.
/// `segments` are `(id, name)`.
pub fn presets(
    brand_name: &str,
    list_name: Option<&str>,
    fields: &[CustomField],
    segments: &[(i32, String)],
) -> PersonalizationTags {
    let today = chrono::Local::now();
    let today_s = today.format(DATE_FMT).to_string();
    let mut merge = vec![
        mt(
            "First name",
            r#"{{ subscriber.first_name | default: "there" }}"#.into(),
            "Subscriber",
            "Jane",
            "First word of the name, or “there” when empty",
        ),
        mt(
            "Name",
            r#"{{ subscriber.name | default: "there" }}"#.into(),
            "Subscriber",
            "Jane Doe",
            "Full name, or “there” when empty",
        ),
        mt(
            "Last name",
            "{{ subscriber.last_name }}".into(),
            "Subscriber",
            "Doe",
            "Everything after the first word of the name",
        ),
        mt(
            "Email",
            "{{ subscriber.email }}".into(),
            "Subscriber",
            "jane@example.com",
            "Email address",
        ),
        mt(
            "Country",
            "{{ subscriber.country }}".into(),
            "Subscriber",
            "US",
            "Country code from sign-up",
        ),
        mt(
            "Joined",
            format!(r#"{{{{ subscriber.joined_at | date: "{DATE_FMT}" }}}}"#),
            "Subscriber",
            &today_s,
            "Date the subscriber joined the list",
        ),
    ];
    for (key, f) in lq::field_keys(fields).into_iter().zip(fields) {
        let (value, sample) = match f.kind {
            CustomFieldType::Date => (
                format!(r#"{{{{ subscriber.{key} | date: "{DATE_FMT}" }}}}"#),
                today_s.clone(),
            ),
            CustomFieldType::Text => (format!("{{{{ subscriber.{key} }}}}"), f.name.clone()),
        };
        merge.push(mt(
            &f.name,
            value,
            "Custom fields",
            &sample,
            &format!("Custom field ({})", f.kind.as_str()),
        ));
    }
    merge.extend([
        mt(
            "List name",
            "{{ list.name }}".into(),
            "Context",
            list_name.unwrap_or("Newsletter"),
            "Name of the subscriber's list",
        ),
        mt(
            "Brand name",
            "{{ brand.name }}".into(),
            "Context",
            brand_name,
            "Name of the brand",
        ),
        mt(
            "Campaign subject",
            "{{ campaign.subject }}".into(),
            "Context",
            "Our latest news",
            "Subject line of this email",
        ),
        mt(
            "Campaign title",
            "{{ campaign.title }}".into(),
            "Context",
            "December newsletter",
            "Internal title of the campaign (autoresponder name for autoresponders)",
        ),
        mt(
            "Unsubscribe link",
            "{{ links.unsubscribe }}".into(),
            "Links",
            "",
            "URL of the unsubscribe page",
        ),
        mt(
            "Web version link",
            "{{ links.webversion }}".into(),
            "Links",
            "",
            "URL of the web version of this email",
        ),
        mt(
            "Preferences link",
            "{{ links.preferences }}".into(),
            "Links",
            "",
            "URL of the subscription preferences page",
        ),
    ]);
    if list_name.is_some() {
        merge.push(mt(
            "Confirmation link",
            "{{ links.confirm }}".into(),
            "Links",
            "",
            "Double opt-in confirmation URL; only available in this list's confirmation email",
        ));
    }
    merge.extend([
        mt(
            "Today",
            format!(r#"{{{{ today | date: "{DATE_FMT}" }}}}"#),
            "Date",
            &today_s,
            "Today's date (any strftime format works)",
        ),
        mt(
            "Day name",
            "{{ date.day }}".into(),
            "Date",
            weekday_name(today.weekday()),
            "e.g. Monday",
        ),
        mt(
            "Day number",
            "{{ date.day_number }}".into(),
            "Date",
            &format!("{:02}", today.day()),
            "01–31",
        ),
        mt(
            "Month name",
            "{{ date.month }}".into(),
            "Date",
            month_name(today.month()),
            "e.g. January",
        ),
        mt(
            "Month number",
            "{{ date.month_number }}".into(),
            "Date",
            &format!("{:02}", today.month()),
            "01–12",
        ),
        mt(
            "Year",
            "{{ date.year }}".into(),
            "Date",
            &today.year().to_string(),
            "e.g. 2026",
        ),
    ]);

    let mut logic = vec![
        pair(
            "If name is set".into(),
            "{% if subscriber.name != blank %}".into(),
            "{% endif %}",
            "Conditions",
            "Show the wrapped content only when the subscriber has a name".into(),
        ),
        pair(
            "Otherwise".into(),
            "{% else %}".into(),
            "",
            "Conditions",
            "Content after this shows when the condition above is false".into(),
        ),
    ];
    let mut conditions = vec![
        cond(
            "Name is set".into(),
            "{% if subscriber.name != blank %}".into(),
            "{% endif %}",
            "Subscriber",
            "Only subscribers with a name".into(),
        ),
        cond(
            "Name is empty".into(),
            "{% if subscriber.name == blank %}".into(),
            "{% endif %}",
            "Subscriber",
            "Only subscribers without a name".into(),
        ),
    ];
    for (key, f) in lq::field_keys(fields).into_iter().zip(fields) {
        logic.push(pair(
            format!("If {} is set", f.name),
            format!("{{% if subscriber.{key} != blank %}}"),
            "{% endif %}",
            "Custom fields",
            format!("Show the wrapped content only when {} has a value", f.name),
        ));
        conditions.push(cond(
            format!("{} is set", f.name),
            format!("{{% if subscriber.{key} != blank %}}"),
            "{% endif %}",
            "Custom fields",
            format!("Only subscribers with a value for {}", f.name),
        ));
        conditions.push(cond(
            format!("{} is empty", f.name),
            format!("{{% if subscriber.{key} == blank %}}"),
            "{% endif %}",
            "Custom fields",
            format!("Only subscribers without a value for {}", f.name),
        ));
    }
    for (id, name) in segments {
        let token = OpaqueId::<Segment>::new(*id).to_string();
        let test = format!(r#"subscriber.segments contains "{token}""#);
        logic.push(pair(
            format!("If in segment {name}"),
            format!("{{% if {test} %}}"),
            "{% endif %}",
            "Segments",
            format!("Show the wrapped content only to members of “{name}”"),
        ));
        logic.push(pair(
            format!("If not in segment {name}"),
            format!("{{% unless {test} %}}"),
            "{% endunless %}",
            "Segments",
            format!("Hide the wrapped content from members of “{name}”"),
        ));
        conditions.push(cond(
            format!("In segment: {name}"),
            format!("{{% if {test} %}}"),
            "{% endif %}",
            "Segments",
            format!("Only members of “{name}”"),
        ));
        conditions.push(cond(
            format!("Not in segment: {name}"),
            format!("{{% unless {test} %}}"),
            "{% endunless %}",
            "Segments",
            format!("Everyone except members of “{name}”"),
        ));
    }
    PersonalizationTags {
        syntax: "liquid".into(),
        merge_tags: merge,
        logic_tags: logic,
        display_conditions: conditions,
    }
}

/// Built-in tags for a brand.
pub async fn brand_tags(
    db: &DatabaseConnection,
    actor: &Actor,
    brand_id: i32,
) -> AppResult<PersonalizationTags> {
    let brand = authz::brand(db, actor, brand_id).await?;
    Ok(presets(
        brand.app_name.as_deref().unwrap_or(""),
        None,
        &[],
        &[],
    ))
}

/// Built-ins plus a list's custom fields and segments.
pub async fn list_tags(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
) -> AppResult<PersonalizationTags> {
    let list = authz::list(db, actor, list_id).await?;
    let brand = authz::brand(db, actor, list.app.unwrap_or_default()).await?;
    let segments = list_segments(db, list.id).await?;
    Ok(presets(
        brand.app_name.as_deref().unwrap_or(""),
        Some(list.name.as_deref().unwrap_or("")),
        &crate::services::lists::custom_fields_of(&list),
        &segments,
    ))
}

/// Tags for a brand, or for one of its lists when `list_id` is given.
pub async fn tags_for(
    db: &DatabaseConnection,
    actor: &Actor,
    brand_id: i32,
    list_id: Option<i32>,
) -> AppResult<PersonalizationTags> {
    match list_id {
        None => brand_tags(db, actor, brand_id).await,
        Some(lid) => {
            let list = authz::list(db, actor, lid).await?;
            if list.app != Some(brand_id) {
                return Err(AppError::not_found("list"));
            }
            list_tags(db, actor, lid).await
        }
    }
}

async fn list_segments(db: &DatabaseConnection, list_id: i32) -> AppResult<Vec<(i32, String)>> {
    Ok(seg::Entity::find()
        .filter(seg::Column::List.eq(list_id))
        .order_by_asc(seg::Column::Id)
        .all(db)
        .await?
        .into_iter()
        .map(|s| (s.id, s.name.unwrap_or_default()))
        .collect())
}

// ── Preview (`resolvePreview`) ──────────────────────────────────────────────

/// What to preview, and as whom.
#[derive(Debug, Clone, Default)]
pub struct PreviewInput {
    pub brand_id: i32,
    pub list_id: Option<i32>,
    pub subscriber_id: Option<i32>,
    pub recipient_email: Option<String>,
    /// Templatical `TemplateContent`.
    pub content: Json,
    pub subject: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PreviewOutput {
    pub content: Json,
    pub subject: Option<String>,
    /// `false` when sample data was used.
    pub subscriber_found: bool,
}

/// Render a Templatical `TemplateContent` for a recipient: the subscriber
/// by id, else by `recipient_email` (in the list, or in any list of the
/// brand), else sample data. Every string is rendered; a block whose
/// `displayCondition` is false is dropped, a true one loses the condition.
pub async fn render_preview(
    db: &DatabaseConnection,
    actor: &Actor,
    app_url: &str,
    input: PreviewInput,
) -> AppResult<PreviewOutput> {
    use sea_orm::QuerySelect;
    use sea_orm::sea_query::{Expr, ExprTrait, Query};

    let brand = authz::brand(db, actor, input.brand_id).await?;
    if serde_json::to_vec(&input.content).map_or(0, |v| v.len())
        > crate::services::remote_fetch::MAX_BODY_BYTES
    {
        return Err(AppError::validation("content", "Content is too large"));
    }
    let mut list = match input.list_id {
        Some(lid) => {
            let l = authz::list(db, actor, lid).await?;
            if l.app != Some(brand.id) {
                return Err(AppError::not_found("list"));
            }
            Some(l)
        }
        None => None,
    };

    // Real subscriber data needs `subscribers:read`; otherwise sample data.
    let may_read = actor.can(crate::auth::Scope::SubscribersRead);
    let mut found: Option<subscribers_entity::Model> = None;
    if let Some(sid) = input.subscriber_id {
        actor.require(crate::auth::Scope::SubscribersRead)?;
        let (s, l) = authz::subscriber(db, actor, sid).await?;
        if l.app != Some(brand.id) || list.as_ref().is_some_and(|x| x.id != l.id) {
            return Err(AppError::not_found("subscriber"));
        }
        list = Some(l);
        found = Some(s);
    } else if let Some(email) = input
        .recipient_email
        .as_deref()
        .map(str::trim)
        .filter(|e| may_read && crate::services::campaigns::is_valid_email(e))
    {
        let mut q = subscribers_entity::Entity::find()
            .filter(subscribers_entity::Column::Email.eq(email))
            .order_by_asc(subscribers_entity::Column::Id);
        q = match &list {
            Some(l) => q.filter(subscribers_entity::Column::List.eq(l.id)),
            None => q.filter(
                subscribers_entity::Column::List.in_subquery(
                    Query::select()
                        .column(lists_entity::Column::Id)
                        .from(lists_entity::Entity)
                        .and_where(Expr::col(lists_entity::Column::App).eq(brand.id))
                        .to_owned(),
                ),
            ),
        };
        if let Some(s) = q.limit(1).one(db).await? {
            if list.is_none() {
                list = lists_entity::Entity::find_by_id(s.list.unwrap_or_default())
                    .one(db)
                    .await?;
            }
            found = Some(s);
        }
    }

    let list_fields = list
        .as_ref()
        .and_then(|l| l.custom_fields.clone())
        .unwrap_or_default();
    let list_id = list.as_ref().map_or(0, |l| l.id);
    let subscriber_found = found.is_some();
    let (sub, segments) = match found {
        Some(s) => {
            let segs = SegmentCache::enabled().segments_of(db, list_id, s.id).await;
            (s, segs)
        }
        None => (
            sample_subscriber(input.recipient_email.as_deref(), &list_fields),
            Vec::new(),
        ),
    };
    let ctx = Context::build(&sub, list_id, 0, &list_fields, app_url)
        .with_brand(brand.app_name.clone().unwrap_or_default())
        .with_list(
            list.as_ref()
                .and_then(|l| l.name.clone())
                .unwrap_or_default(),
        )
        .with_campaign(input.subject.clone().unwrap_or_default(), "")
        .with_segments(segments);

    let content = resolve_json(input.content, &ctx).unwrap_or(Json::Null);
    let subject = input.subject.map(|s| preview_text(&s, &ctx));
    Ok(PreviewOutput {
        content,
        subject,
        subscriber_found,
    })
}

/// Sample recipient for previews with no real subscriber.
pub(crate) fn sample_subscriber(
    email: Option<&str>,
    list_fields: &str,
) -> subscribers_entity::Model {
    let email = email
        .map(str::trim)
        .filter(|e| crate::services::campaigns::is_valid_email(e))
        .unwrap_or("jane@example.com");
    let mut s = crate::services::preview::dummy_subscriber(email, "Jane Doe");
    s.country = Some("US".into());
    let now = chrono::Utc::now().timestamp();
    s.custom_fields = Some(
        parse_custom_fields(list_fields)
            .iter()
            .map(|f| match f.kind {
                CustomFieldType::Date => now.to_string(),
                CustomFieldType::Text => f.name.clone(),
            })
            .collect::<Vec<_>>()
            .join("%s%"),
    );
    s
}

/// Keys never rendered (structure, not content).
const STRUCTURAL_KEYS: &[&str] = &["id", "type", "customType"];

/// Render a string for a preview: on a Liquid error the string is returned
/// unchanged so the editor keeps showing the tokens.
fn preview_text(src: &str, ctx: &Context) -> String {
    if !lq::has_liquid(src) && !src.contains('[') && !src.contains("<unsubscribe") {
        return src.to_string();
    }
    try_render_text(&Prepared::new(src), ctx).unwrap_or_else(|_| src.to_string())
}

/// Whether a block's display condition holds: `before + "1" + after`
/// renders to something containing `1`. A condition that doesn't render
/// keeps the block, matching a send (whose broken markup is stripped).
fn condition_holds(dc: &Json, ctx: &Context) -> bool {
    let (Some(before), Some(after)) = (
        dc.get("before").and_then(Json::as_str),
        dc.get("after").and_then(Json::as_str),
    ) else {
        return true;
    };
    try_render_text(&Prepared::new(&format!("{before}1{after}")), ctx)
        .map(|out| out.contains('1'))
        .unwrap_or(true)
}

/// Render every string; `None` when the value is a block whose display
/// condition is false.
fn resolve_json(v: Json, ctx: &Context) -> Option<Json> {
    match v {
        Json::String(s) => Some(Json::String(preview_text(&s, ctx))),
        Json::Array(items) => Some(Json::Array(
            items
                .into_iter()
                .filter_map(|i| resolve_json(i, ctx))
                .collect(),
        )),
        Json::Object(mut map) => {
            if let Some(dc) = map.remove("displayCondition")
                && !condition_holds(&dc, ctx)
            {
                return None;
            }
            let out = map
                .into_iter()
                .map(|(k, v)| {
                    let v = if STRUCTURAL_KEYS.contains(&k.as_str()) {
                        v
                    } else {
                        resolve_json(v, ctx).unwrap_or(Json::Null)
                    };
                    (k, v)
                })
                .collect();
            Some(Json::Object(out))
        }
        other => Some(other),
    }
}

// ── Click-tracking link rewrite ─────────────────────────────────────────────

/// Link-row ids by target URL for one send (campaign or autoresponder
/// email). Shared by the HTML and text parts, so the same URL in either part
/// is one link in reports; also saves a lookup per URL per recipient.
#[derive(Debug, Default)]
pub struct LinkCache(HashMap<String, i32>);

impl LinkCache {
    /// The `links` row for `target` (found or created) of `ctx`'s owner.
    async fn id(&mut self, db: &DatabaseConnection, ctx: &Context, target: &str) -> AppResult<i32> {
        if let Some(&id) = self.0.get(target) {
            return Ok(id);
        }
        let owner = match ctx.ares_email_id {
            Some(id) => links::Column::AresEmailsId.eq(id),
            None => links::Column::CampaignId.eq(ctx.campaign_id),
        };
        let existing = links::Entity::find()
            .filter(owner)
            .filter(links::Column::Link.eq(target))
            .one(db)
            .await?;
        let id = match existing {
            Some(l) => l.id,
            None => {
                let active = links::ActiveModel {
                    campaign_id: Set(ctx.ares_email_id.is_none().then_some(ctx.campaign_id)),
                    ares_emails_id: Set(ctx.ares_email_id),
                    link: Set(Some(target.to_string())),
                    ..Default::default()
                };
                active.insert(db).await?.id
            }
        };
        self.0.insert(target.to_string(), id);
        Ok(id)
    }
}

/// Per-recipient links of our own (never tracked).
fn own_urls(ctx: &Context) -> [String; 3] {
    [
        ctx.unsubscribe_url(),
        ctx.webversion_url(),
        ctx.preferences_url(),
    ]
}

/// `/t/:link/:subscriber/:campaign` tracker URL for a link row.
fn tracked_url(ctx: &Context, link_id: i32) -> String {
    format!(
        "{}/t/{}/{}/{}",
        trim_slash(&ctx.app_url),
        OpaqueId::<Link>::new(link_id),
        OpaqueId::<Subscriber>::new(ctx.subscriber_id),
        OpaqueId::<Campaign>::new(ctx.campaign_id),
    )
}

/// Walk every `<a href="…">` URL in `html`, find or create a `links` row
/// for each unique URL (so the campaign can later count clicks), then
/// rewrite the href to point at our `/t/:link/:subscriber/:campaign`
/// tracker which redirects to the original URL.
///
/// Called once per (campaign × subscriber) pair by the scheduler.
/// Per-recipient links of our own (unsubscribe, web version, preferences)
/// are left alone.
pub async fn rewrite_links_for_send(
    db: &DatabaseConnection,
    html: &str,
    ctx: &Context,
    cache: &mut LinkCache,
) -> AppResult<String> {
    let urls = extract_hrefs(html);
    let own = own_urls(ctx);

    // Map raw attribute text -> link id.
    let mut url_to_link: HashMap<String, i32> = HashMap::new();
    for url in &urls {
        // `url` is the raw attribute text; store and compare the real URL
        // (`&amp;` → `&`), or the redirect would carry the entities.
        let target = html_escape::decode_html_entities(url).into_owned();
        if !is_trackable(&target) || own.contains(&target) {
            continue;
        }
        url_to_link.insert(url.clone(), cache.id(db, ctx, &target).await?);
    }

    // Replace each href with a tracked URL. We rewrite a fresh copy rather
    // than streaming so that multiple identical hrefs share the same tracker.
    let rewritten = href_re().replace_all(html, |caps: &regex::Captures| {
        let original = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let Some(&link_id) = url_to_link.get(original) else {
            return caps[0].to_string();
        };
        format!(r#"href="{}""#, tracked_url(ctx, link_id))
    });

    Ok(rewritten.into_owned())
}

/// The trackable URLs written literally in an unrendered text body (once
/// per send). URLs that only appear after rendering (subscriber data, our
/// own per-recipient links) are never tracked.
pub fn text_link_targets(source: &str) -> std::collections::HashSet<String> {
    crate::services::plain_text::find_urls(source)
        .into_iter()
        .map(|r| source[r].to_string())
        .filter(|u| is_trackable(u))
        .collect()
}

/// Replace URLs of `text` found in `ids` with their tracked URL.
fn rewrite_text_with(text: &str, ids: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for r in crate::services::plain_text::find_urls(text) {
        if let Some(tracked) = ids.get(&text[r.clone()]) {
            out.push_str(&text[last..r.start]);
            out.push_str(tracked);
            last = r.end;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// Click tracking for a rendered text body: URLs in `targets` (see
/// [`text_link_targets`]) point at the tracker, sharing link rows with the
/// HTML part through `cache`.
pub async fn rewrite_text_links(
    db: &DatabaseConnection,
    text: &str,
    ctx: &Context,
    targets: &std::collections::HashSet<String>,
    cache: &mut LinkCache,
) -> AppResult<String> {
    if targets.is_empty() {
        return Ok(text.to_string());
    }
    let own = own_urls(ctx);
    let mut ids: HashMap<&str, String> = HashMap::new();
    for r in crate::services::plain_text::find_urls(text) {
        let url = &text[r];
        if ids.contains_key(url) || !targets.contains(url) || own.iter().any(|o| o == url) {
            continue;
        }
        let id = cache.id(db, ctx, url).await?;
        ids.insert(url, tracked_url(ctx, id));
    }
    Ok(rewrite_text_with(text, &ids))
}

fn extract_hrefs(html: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for caps in href_re().captures_iter(html) {
        let url = caps
            .get(1)
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        if !url.is_empty() && seen.insert(url.clone()) {
            out.push(url);
        }
    }
    out
}

fn is_trackable(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    !lower.starts_with('#')
        && !lower.starts_with("mailto:")
        && !lower.starts_with("tel:")
        && !lower.starts_with("sms:")
        && !lower.starts_with("ftp:")
        && !lower.contains("[unsubscribe]")
        && !lower.contains("[webversion]")
        && !lower.contains("[reconsent]")
}

/// Insert a 1×1 open-tracking pixel just before `</body>` (or at the end if
/// there is no body close tag).
pub fn insert_open_pixel(html: &str, ctx: &Context) -> String {
    let subscriber = OpaqueId::<Subscriber>::new(ctx.subscriber_id);
    let pixel_url = match ctx.ares_email_id {
        // Autoresponder emails: `/o/ar/:ares_email/:subscriber`.
        Some(id) => format!(
            "{}/o/ar/{}/{subscriber}",
            trim_slash(&ctx.app_url),
            OpaqueId::<crate::utils::opaque_id::AresEmail>::new(id),
        ),
        None => format!(
            "{}/o/{}/{subscriber}",
            trim_slash(&ctx.app_url),
            OpaqueId::<Campaign>::new(ctx.campaign_id),
        ),
    };
    let img =
        format!(r#"<img src="{pixel_url}" alt="" width="1" height="1" style="display:none;" />"#);
    if let Some(idx) = html.to_ascii_lowercase().rfind("</body>") {
        let mut out = html.to_string();
        out.insert_str(idx, &img);
        out
    } else {
        format!("{html}{img}")
    }
}

// ── Pre-compiled regexes ────────────────────────────────────────────────────

fn fallback_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\[([^\]\[,]+),\s*fallback=([^\]]*)\]").unwrap())
}

fn bare_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Tags are letters/digits/underscore/space, no commas/brackets.
    R.get_or_init(|| Regex::new(r"\[([A-Za-z][A-Za-z0-9_ ]*)\]").unwrap())
}

fn unsub_html_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"<unsubscribe[^>]*>(.*?)</unsubscribe>").unwrap())
}

fn href_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"href=["']([^"']+)["']"#).unwrap())
}

fn weekday_name(d: chrono::Weekday) -> &'static str {
    match d {
        chrono::Weekday::Mon => "Monday",
        chrono::Weekday::Tue => "Tuesday",
        chrono::Weekday::Wed => "Wednesday",
        chrono::Weekday::Thu => "Thursday",
        chrono::Weekday::Fri => "Friday",
        chrono::Weekday::Sat => "Saturday",
        chrono::Weekday::Sun => "Sunday",
    }
}

fn month_name(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_link_targets_are_literal_trackable_urls() {
        let src = "Read https://a.test/post. Mail mailto:x@y.test\n\
                   [1]: https://b.test/x\nhttps://c.test/?id=[ID] [unsubscribe] {{ links.webversion }}";
        let mut t: Vec<_> = text_link_targets(src).into_iter().collect();
        t.sort();
        assert_eq!(t, ["https://a.test/post", "https://b.test/x"]);
    }

    #[test]
    fn text_rewrite_replaces_only_known_urls() {
        let mut ids = HashMap::new();
        ids.insert("https://a.test/post", "https://m.test/t/L/S/C".to_string());
        let out = rewrite_text_with(
            "See https://a.test/post. And https://a.test/post, not https://x.test/",
            &ids,
        );
        assert_eq!(
            out,
            "See https://m.test/t/L/S/C. And https://m.test/t/L/S/C, not https://x.test/"
        );
    }

    fn ctx() -> Context {
        crate::utils::crypto::init_secret("test");
        let mut sub = crate::services::preview::dummy_subscriber("a@b.com", "Alice Smith");
        sub.id = 1;
        sub.country = Some("NL".into());
        sub.join_date = Some(641_520_000); // 1990-05-01
        sub.custom_fields = Some("US%s%641520000%s%42%s%".into());
        Context::build(
            &sub,
            1,
            1,
            "country:Text%s%Birthday:Date%s%Orders:Text%s%Tier:Text",
            "http://app.test",
        )
        .with_brand("Acme")
        .with_list("News")
        .with_campaign("Hello", "Dec")
        .with_segments(vec![7])
    }

    #[test]
    fn substitutes_name_and_email() {
        let out = render("Hi [Name] at [Email]", &ctx());
        assert_eq!(out, "Hi Alice Smith at a@b.com");
    }

    #[test]
    fn fallback_used_when_field_missing() {
        let out = render("Country: [country, fallback=Earth]", &ctx());
        assert_eq!(out, "Country: US");
        let out = render("Tier: [tier2, fallback=basic]", &ctx());
        assert_eq!(out, "Tier: basic");
    }

    #[test]
    fn unsubscribe_html_rewritten() {
        let out = render("<unsubscribe>opt out</unsubscribe>", &ctx());
        assert!(out.contains("<a href=\"http://app.test/unsubscribe/"));
        assert!(out.contains(">opt out</a>"));
    }

    #[test]
    fn liquid_tags_render() {
        let c = ctx();
        assert_eq!(
            render(
                "{{ subscriber.first_name }} {{ subscriber.last_name }} <{{ subscriber.email }}> {{ subscriber.country }}",
                &c
            ),
            "Alice Smith <a@b.com> NL"
        );
        // Built-in `country` wins; the custom field becomes `cf_country`.
        assert_eq!(render("{{ subscriber.cf_country }}", &c), "US");
        assert_eq!(
            render(r#"{{ subscriber.birthday | date: "%B %-d, %Y" }}"#, &c),
            "May 1, 1990"
        );
        assert_eq!(
            render(r#"{{ subscriber.joined_at | date: "%Y" }}"#, &c),
            "1990"
        );
        assert_eq!(
            render("{% if subscriber.orders > 40 %}vip{% endif %}", &c),
            "vip"
        );
        assert_eq!(
            render(
                "{% if subscriber.tier != blank %}t{% else %}none{% endif %}",
                &c
            ),
            "none"
        );
        assert_eq!(
            render(
                "{{ list.name }}/{{ brand.name }}/{{ campaign.subject }}/{{ campaign.title }}",
                &c
            ),
            "News/Acme/Hello/Dec"
        );
        assert_eq!(render("{{ links.unsubscribe }}", &c), c.unsubscribe_url());
        assert_eq!(render("{{ links.webversion }}", &c), c.webversion_url());
        assert_eq!(render("{{ links.preferences }}", &c), c.preferences_url());
        assert_eq!(
            render(r#"{{ today | date: "%Y" }}={{ date.year }}"#, &c),
            format!("{0}={0}", chrono::Local::now().year())
        );
        // Mixed with legacy tags.
        assert_eq!(
            render("{{ subscriber.first_name }} / [Name]", &c),
            "Alice / Alice Smith"
        );
    }

    #[test]
    fn segments_contains() {
        let c = ctx();
        let seven = OpaqueId::<Segment>::new(7).to_string();
        let eight = OpaqueId::<Segment>::new(8).to_string();
        let tpl = |id: &str| {
            format!(
                r#"{{% if subscriber.segments contains "{id}" %}}in{{% else %}}out{{% endif %}}"#
            )
        };
        assert_eq!(render(&tpl(&seven), &c), "in");
        assert_eq!(render(&tpl(&eight), &c), "out");
    }

    #[test]
    fn subscriber_data_is_not_template_code() {
        let mut c = ctx();
        c.name = "{{ links.unsubscribe }}".into();
        assert_eq!(
            render("Hi {{ subscriber.name }}", &c),
            "Hi {{ links.unsubscribe }}"
        );
    }

    #[test]
    fn broken_liquid_falls_back_to_legacy() {
        let c = ctx();
        let out = render("Hi [Name] {% if subscriber.name %}x", &c);
        assert_eq!(out, "Hi Alice Smith x");
        let out = render("{{ subscriber.name | nosuchfilter }} [Email]", &c);
        assert_eq!(out, " a@b.com");
        assert!(!out.contains("{{"));
    }

    #[test]
    fn liquid_runs_before_mjml() {
        let c = ctx();
        let out = render(
            "<mjml><mj-body><mj-section><mj-column><mj-text>Hi {{ subscriber.first_name }}</mj-text></mj-column></mj-section></mj-body></mjml>",
            &c,
        );
        assert!(out.contains("Hi Alice"), "{out}");
        assert!(out.contains("<html"));
    }

    #[test]
    fn validation_errors() {
        assert!(validate("content", "<p>{{ subscriber.name }}</p>").is_ok());
        assert!(validate("content", "[Name] only").is_ok());
        match validate("subject", "Hi {% if x %}") {
            Err(AppError::Validation { field, message }) => {
                assert_eq!(field, "subject");
                assert!(message.starts_with("Liquid syntax error"), "{message}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            validate_email(Some("ok"), Some("{{ x | nope }}"), None),
            Err(AppError::Validation { ref field, .. }) if field == "plainText"
        ));
        assert!(validate("content", "{% include 'secrets' %}").is_err());
    }

    #[test]
    fn preview_display_conditions() {
        let c = ctx();
        let seven = OpaqueId::<Segment>::new(7).to_string();
        let block = |id: &str, before: String, after: &str| {
            serde_json::json!({
                "id": id, "type": "paragraph",
                "content": "<p>Hi <span data-merge-tag=\"{{ subscriber.name | default: &quot;there&quot; }}\">Name</span></p>",
                "displayCondition": {"label": "x", "before": before, "after": after}
            })
        };
        let content = serde_json::json!({
            "blocks": [
                block("a", format!(r#"{{% if subscriber.segments contains "{seven}" %}}"#), "{% endif %}"),
                block("b", format!(r#"{{% unless subscriber.segments contains "{seven}" %}}"#), "{% endunless %}"),
                {"id": "s", "type": "section", "children": [[
                    block("c", "{% if subscriber.tier != blank %}".into(), "{% endif %}"),
                    {"id": "d", "type": "title", "content": "{{ brand.name }}"}
                ]]}
            ],
            "settings": {"preheaderText": "For [Name]"}
        });
        let out = resolve_json(content, &c).unwrap();
        let blocks = out["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0]["id"], "a");
        assert!(blocks[0].get("displayCondition").is_none());
        assert_eq!(blocks[0]["content"], "<p>Hi Alice Smith</p>");
        let kids = blocks[1]["children"][0].as_array().unwrap();
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0]["content"], "Acme");
        assert_eq!(out["settings"]["preheaderText"], "For Alice Smith");
    }

    #[test]
    fn presets_cover_fields_and_segments() {
        crate::utils::crypto::init_secret("test");
        let fields = parse_custom_fields("Birthday:Date%s%Plan:Text");
        let p = presets("Acme", Some("News"), &fields, &[(7, "VIP".into())]);
        assert_eq!(p.syntax, "liquid");
        assert!(
            p.merge_tags
                .iter()
                .any(|t| t.value == r#"{{ subscriber.birthday | date: "%B %-d, %Y" }}"#)
        );
        assert!(
            p.merge_tags
                .iter()
                .any(|t| t.value == "{{ subscriber.plan }}")
        );
        assert!(
            p.logic_tags
                .iter()
                .any(|t| t.open == "{% else %}" && t.close.is_empty())
        );
        assert!(
            p.logic_tags
                .iter()
                .any(|t| t.open == "{% if subscriber.plan != blank %}")
        );
        let seven = OpaqueId::<Segment>::new(7).to_string();
        assert!(p.display_conditions.iter().any(|d| d.before
            == format!(r#"{{% unless subscriber.segments contains "{seven}" %}}"#)
            && d.after == "{% endunless %}"));
        // Every preset parses.
        for t in &p.merge_tags {
            validate("content", &t.value).unwrap();
        }
        for t in &p.logic_tags {
            if !t.close.is_empty() {
                validate("content", &format!("{}x{}", t.open, t.close)).unwrap();
            }
        }
        for d in &p.display_conditions {
            validate("content", &format!("{}x{}", d.before, d.after)).unwrap();
        }
        let brand_only = presets("Acme", None, &[], &[]);
        assert!(
            brand_only
                .display_conditions
                .iter()
                .all(|d| d.group.as_deref() == Some("Subscriber"))
        );
    }
}

#[cfg(test)]
mod pixel_tests {
    use super::*;

    #[test]
    fn autoresponder_pixels_carry_the_email() {
        crate::utils::crypto::init_secret("test-secret-key-for-unit-tests-32b");
        let ctx = Context {
            subscriber_id: 9,
            campaign_id: 0,
            app_url: "https://m.example.com/".into(),
            ..Default::default()
        };
        let sub = OpaqueId::<Subscriber>::new(9);
        let campaign = insert_open_pixel("<body></body>", &ctx);
        assert!(campaign.contains(&format!(
            "https://m.example.com/o/{}/{sub}\"",
            OpaqueId::<Campaign>::new(0)
        )));
        let ares = insert_open_pixel("<body></body>", &ctx.clone().with_ares_email(4));
        let web = ctx.clone().with_ares_email(4).webversion_url();
        assert_eq!(
            web,
            format!(
                "https://m.example.com/w/ar/{}/{sub}",
                OpaqueId::<crate::utils::opaque_id::AresEmail>::new(4)
            )
        );
        assert_eq!(render("[webversion]", &ctx.clone().with_ares_email(4)), web);
        assert_eq!(
            render("{{ links.webversion }}", &ctx.clone().with_ares_email(4)),
            web
        );
        assert!(
            ares.contains(&format!(
                "https://m.example.com/o/ar/{}/{sub}\"",
                OpaqueId::<crate::utils::opaque_id::AresEmail>::new(4)
            )),
            "{ares}"
        );
    }
}
