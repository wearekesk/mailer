//! Segments and their conditions.

use async_graphql::{Context, Enum, InputObject, Object, Result, SimpleObject};

use super::brands::clamp;
use super::connection::{Args, Conn, paginate};
use super::context::{actor, db};
use super::lists::List;
use crate::database::entities::{seg, seg_cons};
use crate::services::{lists as lists_svc, segments as svc};
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{
    List as ListTag, OpaqueId, Segment as SegmentTag, SegmentCondition as ConditionTag,
};

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ConditionComparison {
    Is,
    IsNot,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    IsEmpty,
    IsNotEmpty,
    GreaterThan,
    LessThan,
}

impl From<svc::Comparison> for ConditionComparison {
    fn from(c: svc::Comparison) -> Self {
        use svc::Comparison as C;
        match c {
            C::Is => Self::Is,
            C::IsNot => Self::IsNot,
            C::Contains => Self::Contains,
            C::NotContains => Self::NotContains,
            C::StartsWith => Self::StartsWith,
            C::EndsWith => Self::EndsWith,
            C::IsEmpty => Self::IsEmpty,
            C::IsNotEmpty => Self::IsNotEmpty,
            C::GreaterThan => Self::GreaterThan,
            C::LessThan => Self::LessThan,
        }
    }
}

impl From<ConditionComparison> for svc::Comparison {
    fn from(c: ConditionComparison) -> Self {
        use ConditionComparison as C;
        match c {
            C::Is => Self::Is,
            C::IsNot => Self::IsNot,
            C::Contains => Self::Contains,
            C::NotContains => Self::NotContains,
            C::StartsWith => Self::StartsWith,
            C::EndsWith => Self::EndsWith,
            C::IsEmpty => Self::IsEmpty,
            C::IsNotEmpty => Self::IsNotEmpty,
            C::GreaterThan => Self::GreaterThan,
            C::LessThan => Self::LessThan,
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SegmentFieldKind {
    Text,
    Number,
    Date,
}

#[derive(SimpleObject)]
pub struct SegmentField {
    /// Built-in column key (email, name, country, ip, referrer, gdpr, timestamp, join_date, last_campaign, last_ares, added_via) or a custom field name.
    pub key: String,
    pub label: String,
    pub kind: SegmentFieldKind,
    pub custom: bool,
}

pub struct SegmentCondition(pub seg_cons::Model);

#[Object]
impl SegmentCondition {
    async fn id(&self) -> OpaqueId<ConditionTag> {
        OpaqueId::new(self.0.id)
    }

    /// Conditions inside a group are AND-ed; groups are OR-ed.
    async fn group_index(&self) -> i32 {
        self.0.group_id.unwrap_or(0)
    }

    async fn field(&self) -> &str {
        self.0.field.as_deref().unwrap_or_default()
    }

    async fn comparison(&self) -> ConditionComparison {
        svc::Comparison::from_db(self.0.comparison.as_deref().unwrap_or(""))
            .unwrap_or(svc::Comparison::Is)
            .into()
    }

    async fn value(&self) -> Option<&str> {
        self.0.val.as_deref().filter(|v| !v.is_empty())
    }
}

pub struct Segment(pub seg::Model);

#[Object]
impl Segment {
    async fn id(&self) -> OpaqueId<SegmentTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        self.0.name.as_deref().unwrap_or_default()
    }

    async fn list(&self, ctx: &Context<'_>) -> Result<List> {
        Ok(List(
            lists_svc::get(db(ctx), actor(ctx)?, self.0.list.unwrap_or_default()).await?,
        ))
    }

    async fn conditions(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<SegmentCondition>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(svc::conditions(db, actor, id, page)
                .await?
                .map(SegmentCondition))
        })
        .await
    }

    /// Live count of matching subscribers.
    async fn subscriber_count(&self, ctx: &Context<'_>) -> Result<i32> {
        Ok(clamp(
            svc::subscriber_count(db(ctx), actor(ctx)?, &self.0).await?,
        ))
    }

    async fn updated_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.0
            .last_updated
            .as_deref()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
    }

    async fn available_fields(&self, ctx: &Context<'_>) -> Result<Vec<SegmentField>> {
        Ok(svc::fields_for(db(ctx), actor(ctx)?, &self.0)
            .await?
            .into_iter()
            .map(|f| SegmentField {
                key: f.key,
                label: f.label,
                kind: match f.kind {
                    svc::FieldKind::Text => SegmentFieldKind::Text,
                    svc::FieldKind::Number => SegmentFieldKind::Number,
                    svc::FieldKind::Date => SegmentFieldKind::Date,
                },
                custom: f.custom,
            })
            .collect())
    }
}

#[derive(InputObject)]
pub struct CreateSegmentInput {
    pub list_id: OpaqueId<ListTag>,
    pub name: String,
}

#[derive(InputObject)]
pub struct SegmentConditionInput {
    pub field: String,
    pub comparison: ConditionComparison,
    pub value: Option<String>,
}

#[derive(InputObject)]
pub struct SegmentGroupInput {
    pub conditions: Vec<SegmentConditionInput>,
}

#[derive(InputObject)]
pub struct UpdateSegmentInput {
    pub name: String,
    /// Replaces all conditions atomically. Groups are OR-ed; conditions in a group AND-ed.
    pub groups: Vec<SegmentGroupInput>,
}

#[derive(Default)]
pub struct SegmentsQuery;

#[Object]
impl SegmentsQuery {
    async fn segment(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SegmentTag>,
    ) -> Result<Option<Segment>> {
        match svc::get(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(s) => Ok(Some(Segment(s))),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[derive(Default)]
pub struct SegmentsMutation;

#[Object]
impl SegmentsMutation {
    async fn create_segment(
        &self,
        ctx: &Context<'_>,
        input: CreateSegmentInput,
    ) -> Result<Segment> {
        Ok(Segment(
            svc::create(db(ctx), actor(ctx)?, input.list_id.raw(), &input.name).await?,
        ))
    }

    async fn update_segment(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SegmentTag>,
        input: UpdateSegmentInput,
    ) -> Result<Segment> {
        let specs = input
            .groups
            .into_iter()
            .enumerate()
            .flat_map(|(g, group)| {
                group
                    .conditions
                    .into_iter()
                    .map(move |c| svc::ConditionSpec {
                        group: g as i32,
                        field: c.field,
                        comparison: c.comparison.into(),
                        value: c.value,
                    })
            })
            .collect();
        Ok(Segment(
            svc::update(db(ctx), actor(ctx)?, id.raw(), &input.name, specs).await?,
        ))
    }

    async fn delete_segment(&self, ctx: &Context<'_>, id: OpaqueId<SegmentTag>) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }
}
