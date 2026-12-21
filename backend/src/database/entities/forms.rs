use sea_orm::entity::prelude::*;

/// A brand's form (see `services::forms`).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "forms")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,
    pub brand_id: i32,
    pub name: String,
    pub list_id: Option<i32>,
    /// `always` | `with_marketing_consent` | `never`.
    pub subscribe_mode: String,
    /// JSON array of `services::forms::FieldDef`.
    #[sea_orm(column_type = "JsonBinary")]
    pub fields_def: Json,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
