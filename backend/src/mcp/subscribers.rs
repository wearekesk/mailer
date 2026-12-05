//! Subscriber tools.

use std::collections::BTreeMap;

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
use crate::database::entities::subscribers;
use crate::services::lists::custom_fields_of;
use crate::services::pagination::PageRequest;
use crate::services::public::public_base;
use crate::services::subscribers::{
    self as svc, StatusFilter, SubscribeOutcome, SubscribeParams, SubscriptionStatus,
};
use crate::utils::opaque_id::{List, OpaqueId, Subscriber};

#[derive(Debug, Serialize, JsonSchema)]
pub struct SubscriberOut {
    pub id: OpaqueId<Subscriber>,
    pub list_id: Option<OpaqueId<List>>,
    pub email: String,
    pub name: Option<String>,
    pub status: SubscriptionStatus,
    pub country: Option<String>,
    pub notes: Option<String>,
    pub gdpr_consent: bool,
    /// RFC 3339.
    pub joined_at: Option<String>,
}

impl From<subscribers::Model> for SubscriberOut {
    fn from(s: subscribers::Model) -> Self {
        Self {
            id: OpaqueId::new(s.id),
            list_id: s.list.map(OpaqueId::new),
            status: svc::status_of(&s),
            joined_at: s
                .join_date
                .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
                .map(|d| d.to_rfc3339()),
            email: s.email.unwrap_or_default(),
            name: s.name,
            country: s.country,
            notes: s.notes,
            gdpr_consent: s.gdpr == Some(1),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SubscriberDetail {
    #[serde(flatten)]
    pub subscriber: SubscriberOut,
    /// Custom field values by name (dates as YYYY-MM-DD).
    pub custom_fields: BTreeMap<String, Option<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubscribeArgs {
    pub list_id: OpaqueId<List>,
    pub email: String,
    pub name: Option<String>,
    /// Custom field values by field name.
    pub custom_fields: Option<BTreeMap<String, String>>,
    pub gdpr_consent: Option<bool>,
    /// Skip double opt-in even if the list requires it.
    pub silent: Option<bool>,
    pub country: Option<String>,
    pub ip: Option<String>,
    pub referrer: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SubscribeOut {
    pub outcome: SubscribeOutcome,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListEmailArgs {
    pub list_id: OpaqueId<List>,
    pub email: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StatusOut {
    pub status: SubscriptionStatus,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListArg {
    pub list_id: OpaqueId<List>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CountOut {
    pub count: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct QueryArgs {
    pub list_id: OpaqueId<List>,
    /// all | active | unconfirmed | unsubscribed | bounced | complained (default all).
    pub status: Option<String>,
    /// Case-insensitive substring of email or name.
    pub search: Option<String>,
    pub offset: Option<u64>,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SubscriberPage {
    pub subscribers: Vec<SubscriberOut>,
    pub total: u64,
    pub offset: u64,
    pub has_more: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubscriberArg {
    pub subscriber_id: OpaqueId<Subscriber>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateArgs {
    pub subscriber_id: OpaqueId<Subscriber>,
    /// New email (required; pass the current one to keep it).
    pub email: String,
    pub name: Option<String>,
    pub notes: Option<String>,
    /// Custom field values to set, by name (others unchanged).
    pub custom_fields: Option<BTreeMap<String, String>>,
    /// true = unsubscribe, false = resubscribe; omit to leave as is.
    pub unsubscribed: Option<bool>,
}

fn pairs(m: Option<BTreeMap<String, String>>) -> Vec<(String, Option<String>)> {
    m.unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k, Some(v)))
        .collect()
}

#[tool_router(router = subscribers_router, vis = "pub(crate)")]
impl MailerMcpServer {
    async fn detail(
        &self,
        actor: &crate::auth::Actor,
        id: i32,
    ) -> Result<SubscriberDetail, ErrorData> {
        let (s, l) = svc::get_with_list(&self.state.db, actor, id)
            .await
            .map_err(err)?;
        let custom_fields = svc::custom_values(&s, &custom_fields_of(&l))
            .into_iter()
            .map(|(f, v)| (f.name, v))
            .collect();
        Ok(SubscriberDetail {
            subscriber: s.into(),
            custom_fields,
        })
    }

    #[tool(
        name = "subscribe",
        description = "Subscribe an email to a list (honours the list's double opt-in unless silent).",
        title = "Subscribe email to list",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn subscribe(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SubscribeArgs>,
    ) -> Result<Json<SubscribeOut>, ErrorData> {
        let actor = actor(&parts)?;
        let base = public_base(&self.state.config);
        let mut p = SubscribeParams::new(a.list_id.raw(), a.email, base.clone());
        p.name = a.name;
        p.custom_fields = pairs(a.custom_fields);
        p.gdpr = a.gdpr_consent.unwrap_or(false);
        p.silent = a.silent.unwrap_or(false);
        p.country = a.country;
        p.ip = a.ip;
        p.referrer = a.referrer;
        p.notes = a.notes;
        let outcome = svc::api_subscribe(&self.state.db, &actor, &base, p)
            .await
            .map_err(err)?;
        Ok(Json(SubscribeOut { outcome }))
    }

    #[tool(
        name = "get_subscriber_status",
        description = "Subscription status of an email on a list.",
        title = "Get subscriber status",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_subscriber_status(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListEmailArgs>,
    ) -> Result<Json<StatusOut>, ErrorData> {
        let actor = actor(&parts)?;
        let status = svc::status_by_email(&self.state.db, &actor, a.list_id.raw(), &a.email)
            .await
            .map_err(err)?;
        Ok(Json(StatusOut { status }))
    }

    #[tool(
        name = "get_subscriber_count",
        description = "Number of active subscribers on a list.",
        title = "Count active subscribers",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_subscriber_count(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListArg>,
    ) -> Result<Json<CountOut>, ErrorData> {
        let actor = actor(&parts)?;
        let count = svc::count_active(&self.state.db, &actor, a.list_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(CountOut { count }))
    }

    #[tool(
        name = "unsubscribe",
        description = "Unsubscribe an email from a list.",
        title = "Unsubscribe email from list",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn unsubscribe(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListEmailArgs>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::api_unsubscribe(&self.state.db, &actor, a.list_id.raw(), &a.email)
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "delete_subscriber",
        description = "Permanently delete an email from a list.",
        title = "Delete subscriber",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_subscriber(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListEmailArgs>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::api_delete_by_email(&self.state.db, &actor, a.list_id.raw(), &a.email)
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "query_subscribers",
        description = "Page through a list's subscribers with optional status filter and search.",
        title = "Search subscribers",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn query_subscribers(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<QueryArgs>,
    ) -> Result<Json<SubscriberPage>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list(
            &self.state.db,
            &actor,
            a.list_id.raw(),
            StatusFilter::parse(a.status.as_deref().unwrap_or("all")),
            a.search.as_deref(),
            PageRequest::new(a.offset.unwrap_or(0), a.limit.unwrap_or(50)),
        )
        .await
        .map_err(err)?;
        Ok(Json(SubscriberPage {
            has_more: page.has_next(),
            total: page.total,
            offset: page.offset,
            subscribers: page.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "get_subscriber",
        description = "Get one subscriber including custom field values.",
        title = "Get subscriber",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_subscriber(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SubscriberArg>,
    ) -> Result<Json<SubscriberDetail>, ErrorData> {
        let actor = actor(&parts)?;
        Ok(Json(self.detail(&actor, a.subscriber_id.raw()).await?))
    }

    #[tool(
        name = "update_subscriber",
        description = "Edit a subscriber's email, name, notes, custom fields or subscription state.",
        title = "Update subscriber",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_subscriber(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateArgs>,
    ) -> Result<Json<SubscriberDetail>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let id = a.subscriber_id.raw();
        svc::update(
            db,
            &actor,
            id,
            svc::UpdateSubscriber {
                email: a.email,
                name: a.name,
                custom_fields: a.custom_fields.map(|m| pairs(Some(m))),
                notes: a.notes,
            },
        )
        .await
        .map_err(err)?;
        if let Some(u) = a.unsubscribed {
            svc::set_unsubscribed(db, &actor, id, u)
                .await
                .map_err(err)?;
        }
        Ok(Json(self.detail(&actor, id).await?))
    }
}
