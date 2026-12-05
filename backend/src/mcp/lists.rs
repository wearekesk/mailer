//! Mailing-list tools.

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
use crate::database::entities::lists;
use crate::services::lists as svc;
use crate::services::pagination::PageRequest;
use crate::utils::opaque_id::{Brand, List, OpaqueId};

#[derive(Debug, Serialize, JsonSchema)]
pub struct CustomFieldOut {
    pub name: String,
    /// "Text" or "Date".
    pub kind: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOut {
    pub id: OpaqueId<List>,
    pub brand_id: Option<OpaqueId<Brand>>,
    pub name: String,
    pub double_opt_in: bool,
    pub hidden: bool,
    pub custom_fields: Vec<CustomFieldOut>,
}

impl From<lists::Model> for ListOut {
    fn from(l: lists::Model) -> Self {
        Self {
            id: OpaqueId::new(l.id),
            brand_id: l.app.map(OpaqueId::new),
            custom_fields: svc::custom_fields_of(&l)
                .into_iter()
                .map(|f| CustomFieldOut {
                    name: f.name,
                    kind: f.kind.as_str().into(),
                })
                .collect(),
            name: l.name.unwrap_or_default(),
            double_opt_in: l.opt_in.unwrap_or(0) == 1,
            hidden: l.hide.unwrap_or(0) == 1,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListWithCounts {
    #[serde(flatten)]
    pub list: ListOut,
    pub active: i64,
    pub unconfirmed: i64,
    pub unsubscribed: i64,
    pub bounced: i64,
    pub complained: i64,
    pub total: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListPage {
    pub lists: Vec<ListOut>,
    pub total: u64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListListsArgs {
    pub brand_id: OpaqueId<Brand>,
    /// Include hidden lists (default true).
    pub include_hidden: Option<bool>,
    pub search: Option<String>,
    pub offset: Option<u64>,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListArg {
    /// Opaque list id.
    pub list_id: OpaqueId<List>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateListArgs {
    pub brand_id: OpaqueId<Brand>,
    pub name: String,
    /// Defaults to the brand's setting.
    pub double_opt_in: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateListArgs {
    pub list_id: OpaqueId<List>,
    pub name: String,
    /// Omit to keep the current setting.
    pub double_opt_in: Option<bool>,
    /// Omit to keep visibility.
    pub hidden: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddFieldArgs {
    pub list_id: OpaqueId<List>,
    pub name: String,
    /// "Text" (default) or "Date".
    pub kind: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteFieldArgs {
    pub list_id: OpaqueId<List>,
    pub name: String,
}

#[tool_router(router = lists_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_lists_for_brand",
        description = "List the mailing lists of a brand (paginated).",
        title = "List lists in a brand",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_lists_for_brand(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListListsArgs>,
    ) -> Result<Json<ListPage>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list_for_brand(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            a.include_hidden.unwrap_or(true),
            a.search.as_deref(),
            PageRequest::new(a.offset.unwrap_or(0), a.limit.unwrap_or(50)),
        )
        .await
        .map_err(err)?;
        Ok(Json(ListPage {
            total: page.total,
            lists: page.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "get_list",
        description = "Get a mailing list with its custom fields and subscriber counts.",
        title = "Get list",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_list(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListArg>,
    ) -> Result<Json<ListWithCounts>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let l = svc::get(db, &actor, a.list_id.raw()).await.map_err(err)?;
        let c = svc::counts(db, &actor, &l).await.map_err(err)?;
        Ok(Json(ListWithCounts {
            list: l.into(),
            active: c.active,
            unconfirmed: c.unconfirmed,
            unsubscribed: c.unsubscribed,
            bounced: c.bounced,
            complained: c.complained,
            total: c.total,
        }))
    }

    #[tool(
        name = "create_list",
        description = "Create a mailing list in a brand.",
        title = "Create list",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_list(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateListArgs>,
    ) -> Result<Json<ListOut>, ErrorData> {
        let actor = actor(&parts)?;
        let l = svc::create(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            &a.name,
            a.double_opt_in,
        )
        .await
        .map_err(err)?;
        Ok(Json(l.into()))
    }

    #[tool(
        name = "update_list",
        description = "Rename a list and optionally change double opt-in or visibility.",
        title = "Update list",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_list(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateListArgs>,
    ) -> Result<Json<ListOut>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let mut l = svc::rename(db, &actor, a.list_id.raw(), &a.name, a.double_opt_in)
            .await
            .map_err(err)?;
        if let Some(h) = a.hidden {
            l = svc::set_hidden(db, &actor, l.id, h).await.map_err(err)?;
        }
        Ok(Json(l.into()))
    }

    #[tool(
        name = "delete_list",
        description = "Permanently delete a list with its subscribers, segments and autoresponders.",
        title = "Delete list",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_list(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(&self.state.db, &actor, a.list_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "add_custom_field",
        description = "Add a custom field (Text or Date) to a list.",
        title = "Add custom field",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn add_custom_field(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AddFieldArgs>,
    ) -> Result<Json<ListOut>, ErrorData> {
        let actor = actor(&parts)?;
        let kind = svc::CustomFieldType::parse(a.kind.as_deref().unwrap_or("Text"));
        let l = svc::add_custom_field(&self.state.db, &actor, a.list_id.raw(), &a.name, kind)
            .await
            .map_err(err)?;
        Ok(Json(l.into()))
    }

    #[tool(
        name = "delete_custom_field",
        description = "Remove a custom field from a list (and its values from every subscriber).",
        title = "Delete custom field",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_custom_field(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<DeleteFieldArgs>,
    ) -> Result<Json<ListOut>, ErrorData> {
        let actor = actor(&parts)?;
        let l = svc::delete_custom_field(&self.state.db, &actor, a.list_id.raw(), &a.name)
            .await
            .map_err(err)?;
        Ok(Json(l.into()))
    }
}
