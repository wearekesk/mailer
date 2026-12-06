//! Segment tools.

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
use super::subscribers::SubscriberOut;
use crate::database::entities::{seg, seg_cons};
use crate::services::pagination::PageRequest;
use crate::services::segments as svc;
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{Brand, List, OpaqueId, Segment, SegmentCondition};

#[derive(Debug, Serialize, JsonSchema)]
pub struct SegmentOut {
    pub id: OpaqueId<Segment>,
    pub name: String,
    pub list_id: Option<OpaqueId<List>>,
}

impl From<seg::Model> for SegmentOut {
    fn from(s: seg::Model) -> Self {
        Self {
            id: OpaqueId::new(s.id),
            name: s.name.unwrap_or_default(),
            list_id: s.list.map(OpaqueId::new),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ConditionOut {
    pub id: OpaqueId<SegmentCondition>,
    /// Conditions in the same group are AND-ed; groups are OR-ed.
    pub group: i32,
    pub field: String,
    pub comparison: String,
    pub value: Option<String>,
}

impl From<seg_cons::Model> for ConditionOut {
    fn from(c: seg_cons::Model) -> Self {
        Self {
            id: OpaqueId::new(c.id),
            group: c.group_id.unwrap_or(0),
            field: c.field.unwrap_or_default(),
            comparison: c.comparison.unwrap_or_default(),
            value: c.val.filter(|v| !v.is_empty()),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SegmentDetail {
    #[serde(flatten)]
    pub segment: SegmentOut,
    pub conditions: Vec<ConditionOut>,
    pub subscriber_count: i64,
    /// Field keys usable in conditions.
    pub available_fields: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SegmentList {
    pub segments: Vec<SegmentOut>,
    pub total: u64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListSegmentsArgs {
    /// Either a brand id (all its segments) …
    pub brand_id: Option<OpaqueId<Brand>>,
    /// … or a list id (that list's segments).
    pub list_id: Option<OpaqueId<List>>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateSegmentArgs {
    pub list_id: OpaqueId<List>,
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SegmentArg {
    pub segment_id: OpaqueId<Segment>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ConditionArgs {
    /// Group index; conditions sharing a group are AND-ed, groups are OR-ed.
    pub group: Option<i32>,
    /// Built-in key (email, name, country, ip, referrer, gdpr, timestamp,
    /// join_date, last_campaign, last_ares, added_via) or custom field name.
    pub field: String,
    /// is | is_not | contains | not_contains | starts_with | ends_with |
    /// is_empty | is_not_empty | greater_than | less_than
    pub comparison: String,
    /// Dates as YYYY-MM-DD.
    pub value: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddConditionArgs {
    pub segment_id: OpaqueId<Segment>,
    #[serde(flatten)]
    pub condition: ConditionArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ConditionArg {
    pub condition_id: OpaqueId<SegmentCondition>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateSegmentArgs {
    pub segment_id: OpaqueId<Segment>,
    pub name: String,
    /// Replaces all conditions.
    pub conditions: Vec<ConditionArgs>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MembersArgs {
    pub segment_id: OpaqueId<Segment>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MembersOut {
    pub subscribers: Vec<SubscriberOut>,
    pub total: u64,
    pub has_more: bool,
}

fn spec(c: ConditionArgs) -> Result<svc::ConditionSpec, ErrorData> {
    let comparison = svc::Comparison::from_db(&c.comparison).ok_or_else(|| {
        err(AppError::validation(
            "comparison",
            format!("Unknown comparison {}", c.comparison),
        ))
    })?;
    Ok(svc::ConditionSpec {
        group: c.group.unwrap_or(0),
        field: c.field,
        comparison,
        value: c.value,
    })
}

#[tool_router(router = segments_router, vis = "pub(crate)")]
impl MailerMcpServer {
    async fn segment_detail(
        &self,
        actor: &crate::auth::Actor,
        id: i32,
    ) -> Result<SegmentDetail, ErrorData> {
        let db = &self.state.db;
        let s = svc::get(db, actor, id).await.map_err(err)?;
        let conditions = svc::conditions(db, actor, id, PageRequest::all())
            .await
            .map_err(err)?
            .items;
        let count = svc::subscriber_count(db, actor, &s).await.map_err(err)?;
        let fields = svc::fields_for(db, actor, &s).await.map_err(err)?;
        Ok(SegmentDetail {
            segment: s.into(),
            conditions: conditions.into_iter().map(Into::into).collect(),
            subscriber_count: count,
            available_fields: fields.into_iter().map(|f| f.key).collect(),
        })
    }

    #[tool(
        name = "list_segments",
        description = "List segments of a brand (brand_id) or of one list (list_id).",
        title = "List segments",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_segments(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListSegmentsArgs>,
    ) -> Result<Json<SegmentList>, ErrorData> {
        let actor = actor(&parts)?;
        let page = PageRequest::new(a.offset.unwrap_or(0), a.limit.unwrap_or(50));
        let db = &self.state.db;
        let p = match (a.list_id, a.brand_id) {
            (Some(l), _) => svc::list_for_list(db, &actor, l.raw(), page).await,
            (None, Some(b)) => svc::list_for_brand(db, &actor, b.raw(), page).await,
            (None, None) => Err(AppError::validation("brandId", "Pass brand_id or list_id")),
        }
        .map_err(err)?;
        Ok(Json(SegmentList {
            total: p.total,
            segments: p.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "get_segment",
        description = "Get a segment with its conditions, live subscriber count and usable fields.",
        title = "Get segment",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_segment(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SegmentArg>,
    ) -> Result<Json<SegmentDetail>, ErrorData> {
        let actor = actor(&parts)?;
        Ok(Json(self.segment_detail(&actor, a.segment_id.raw()).await?))
    }

    #[tool(
        name = "create_segment",
        description = "Create an empty segment on a list; add conditions afterwards.",
        title = "Create segment",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_segment(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateSegmentArgs>,
    ) -> Result<Json<SegmentOut>, ErrorData> {
        let actor = actor(&parts)?;
        let s = svc::create(&self.state.db, &actor, a.list_id.raw(), &a.name)
            .await
            .map_err(err)?;
        Ok(Json(s.into()))
    }

    #[tool(
        name = "update_segment",
        description = "Rename a segment and replace all of its conditions atomically.",
        title = "Update segment",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_segment(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateSegmentArgs>,
    ) -> Result<Json<SegmentDetail>, ErrorData> {
        let actor = actor(&parts)?;
        let specs = a
            .conditions
            .into_iter()
            .map(spec)
            .collect::<Result<Vec<_>, _>>()?;
        svc::update(&self.state.db, &actor, a.segment_id.raw(), &a.name, specs)
            .await
            .map_err(err)?;
        Ok(Json(self.segment_detail(&actor, a.segment_id.raw()).await?))
    }

    #[tool(
        name = "delete_segment",
        description = "Delete a segment.",
        title = "Delete segment",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_segment(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SegmentArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(&self.state.db, &actor, a.segment_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "add_segment_condition",
        description = "Add one condition to a segment.",
        title = "Add segment condition",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn add_segment_condition(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AddConditionArgs>,
    ) -> Result<Json<ConditionOut>, ErrorData> {
        let actor = actor(&parts)?;
        let c = svc::add_condition(
            &self.state.db,
            &actor,
            a.segment_id.raw(),
            spec(a.condition)?,
        )
        .await
        .map_err(err)?;
        Ok(Json(c.into()))
    }

    #[tool(
        name = "delete_segment_condition",
        description = "Remove one condition from a segment.",
        title = "Delete segment condition",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_segment_condition(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ConditionArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete_condition(&self.state.db, &actor, a.condition_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "query_segment_members",
        description = "Page through the subscribers currently matching a segment.",
        title = "List segment members",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn query_segment_members(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<MembersArgs>,
    ) -> Result<Json<MembersOut>, ErrorData> {
        let actor = actor(&parts)?;
        let p = svc::members(
            &self.state.db,
            &actor,
            a.segment_id.raw(),
            PageRequest::new(a.offset.unwrap_or(0), a.limit.unwrap_or(50)),
        )
        .await
        .map_err(err)?;
        Ok(Json(MembersOut {
            has_more: p.has_next(),
            total: p.total,
            subscribers: p.items.into_iter().map(Into::into).collect(),
        }))
    }
}
