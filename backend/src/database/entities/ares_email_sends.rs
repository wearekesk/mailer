use sea_orm::entity::prelude::*;

/// One autoresponder email delivered to one subscriber.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "ares_email_sends")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub ares_email_id: i32,
    #[sea_orm(primary_key, auto_increment = false)]
    pub subscriber_id: i32,
    pub sent_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
