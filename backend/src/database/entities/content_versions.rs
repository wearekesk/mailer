use sea_orm::entity::prelude::*;

/// A stored state of a campaign's, template's or autoresponder email's
/// content (see `services::content_versions`).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "content_versions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,
    /// `campaign` | `template` | `ares_email`.
    pub owner_kind: String,
    pub owner_id: i32,
    pub brand_id: i32,
    pub created_at: i64,
    pub created_by: Option<i32>,
    pub is_automatic: bool,
    pub label: Option<String>,
    pub template_json: Option<Json>,
    #[sea_orm(column_type = "Text", nullable)]
    pub html: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub plain_text: Option<String>,
    #[sea_orm(column_type = "Text", nullable)]
    pub subject: Option<String>,
    /// `None` for versions recorded before formats existed (= both).
    pub body_format: Option<super::email_format::EmailFormat>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
