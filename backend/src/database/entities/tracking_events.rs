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
    /// desktop | mobile | tablet | unknown
    pub device: Option<String>,
    /// Mail client or browser family (`Apple Mail`, `Gmail`, `Chrome`, …).
    pub client: Option<String>,
    /// Automated traffic: link scanners, prefetch, HEAD requests, events
    /// within seconds of the send.
    pub is_bot: bool,
    /// Apple Mail Privacy Protection proxy fetch.
    pub is_mpp: bool,
    /// ISO 3166-1 alpha-2 of the client IP (human events only).
    pub country: Option<String>,
    /// Subdivision (state / region) name.
    pub region: Option<String>,
    pub city: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
