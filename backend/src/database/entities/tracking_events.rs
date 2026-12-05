use sea_orm::entity::prelude::*;

/// Event kinds stored in `tracking_events.kind`.
pub const KIND_OPEN: i16 = 1;
pub const KIND_CLICK: i16 = 2;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "tracking_events")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i64,
    pub campaign_id: Option<i32>,
    pub ares_email_id: Option<i32>,
    pub subscriber_id: i32,
    pub link_id: Option<i32>,
    pub kind: i16,
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
