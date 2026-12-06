//! Personalization: Liquid tag presets for the Templatical editor
//! (`Brand.personalization`, `List.personalization`) and `renderPreview`
//! for its `resolvePreview` hook.

use async_graphql::{Context, InputObject, Json, Object, Result, SimpleObject};

use super::context::{actor, db, state};
use crate::services::personalization as svc;
use crate::utils::opaque_id::{Brand as BrandTag, List as ListTag, OpaqueId, Subscriber};

/// A value tag (Templatical `MergeTag`).
#[derive(SimpleObject)]
pub struct MergeTagDef {
    pub label: String,
    /// Token with delimiters, e.g. `{{ subscriber.first_name | default: "there" }}`.
    pub value: String,
    pub group: Option<String>,
    /// Example value for previews.
    pub sample: Option<String>,
    pub description: Option<String>,
}

/// A logic pair (Templatical `LogicPair`: `before` = `open`, `after` =
/// `close`). An empty `close` is a standalone tag such as `{% else %}`
/// (Templatical `LogicTag` with `value` = `open`).
#[derive(SimpleObject)]
pub struct LogicTagDef {
    pub label: String,
    pub open: String,
    pub close: String,
    pub group: Option<String>,
    pub description: Option<String>,
}

/// A display condition (Templatical `DisplayCondition`).
#[derive(SimpleObject)]
pub struct DisplayConditionDef {
    pub label: String,
    pub before: String,
    pub after: String,
    pub group: Option<String>,
    pub description: Option<String>,
}

/// Editor configuration for the `liquid` syntax preset.
#[derive(SimpleObject)]
pub struct Personalization {
    /// Always `liquid`.
    pub syntax: String,
    pub merge_tags: Vec<MergeTagDef>,
    pub logic_tags: Vec<LogicTagDef>,
    pub display_conditions: Vec<DisplayConditionDef>,
}

impl From<svc::PersonalizationTags> for Personalization {
    fn from(t: svc::PersonalizationTags) -> Self {
        Self {
            syntax: t.syntax,
            merge_tags: t
                .merge_tags
                .into_iter()
                .map(|m| MergeTagDef {
                    label: m.label,
                    value: m.value,
                    group: m.group,
                    sample: m.sample,
                    description: m.description,
                })
                .collect(),
            logic_tags: t
                .logic_tags
                .into_iter()
                .map(|l| LogicTagDef {
                    label: l.label,
                    open: l.open,
                    close: l.close,
                    group: l.group,
                    description: l.description,
                })
                .collect(),
            display_conditions: t
                .display_conditions
                .into_iter()
                .map(|d| DisplayConditionDef {
                    label: d.label,
                    before: d.before,
                    after: d.after,
                    group: d.group,
                    description: d.description,
                })
                .collect(),
        }
    }
}

/// Built-in tags of a brand (resolver for `Brand.personalization`).
pub async fn for_brand(ctx: &Context<'_>, brand_id: i32) -> Result<Personalization> {
    Ok(svc::brand_tags(db(ctx), actor(ctx)?, brand_id)
        .await?
        .into())
}

/// Built-ins plus the list's custom fields and segments (resolver for
/// `List.personalization`).
pub async fn for_list(ctx: &Context<'_>, list_id: i32) -> Result<Personalization> {
    Ok(svc::list_tags(db(ctx), actor(ctx)?, list_id).await?.into())
}

#[derive(InputObject)]
pub struct RenderPreviewInput {
    pub brand_id: OpaqueId<BrandTag>,
    /// The list whose fields and segments apply (and where
    /// `recipientEmail` is looked up; otherwise every list of the brand).
    pub list_id: Option<OpaqueId<ListTag>>,
    /// Preview as this subscriber.
    pub subscriber_id: Option<OpaqueId<Subscriber>>,
    /// Preview as the subscriber with this address (the test-email
    /// dialog's recipient). Ignored when `subscriberId` is set.
    pub recipient_email: Option<String>,
    /// Templatical `TemplateContent`.
    pub content: Json<serde_json::Value>,
    pub subject: Option<String>,
}

#[derive(SimpleObject)]
pub struct RenderedPreview {
    /// The `TemplateContent` with every string rendered and blocks whose
    /// display condition is false removed.
    pub content: Json<serde_json::Value>,
    pub subject: Option<String>,
    /// `false` when no subscriber matched and sample data was used.
    pub subscriber_found: bool,
}

#[derive(Default)]
pub struct PersonalizationQuery;

#[Object]
impl PersonalizationQuery {
    /// Render editor content for a recipient (Templatical `resolvePreview`).
    async fn render_preview(
        &self,
        ctx: &Context<'_>,
        input: RenderPreviewInput,
    ) -> Result<RenderedPreview> {
        let out = svc::render_preview(
            db(ctx),
            actor(ctx)?,
            &state(ctx).config.app_url,
            svc::PreviewInput {
                brand_id: input.brand_id.raw(),
                list_id: input.list_id.map(|l| l.raw()),
                subscriber_id: input.subscriber_id.map(|s| s.raw()),
                recipient_email: input.recipient_email,
                content: input.content.0,
                subject: input.subject,
            },
        )
        .await?;
        Ok(RenderedPreview {
            content: Json(out.content),
            subject: out.subject,
            subscriber_found: out.subscriber_found,
        })
    }
}
