use sea_orm::entity::prelude::*;

/// One message handed to the sending provider (campaign or autoresponder
/// email × subscriber), with the latest provider event status.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "deliveries")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i64,
    pub campaign_id: Option<i32>,
    pub ares_email_id: Option<i32>,
    pub subscriber_id: i32,
    pub brand_id: i32,
    pub provider_message_id: Option<String>,
    /// sent | delivered | bounced | complained | rejected
    pub status: String,
    /// hard | soft (bounced rows only)
    pub bounce_type: Option<String>,
    pub detail: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
