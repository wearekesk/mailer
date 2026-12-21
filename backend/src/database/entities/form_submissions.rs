use sea_orm::entity::prelude::*;

/// One stored submission of a form (see `services::forms`).
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "form_submissions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,
    pub brand_id: i32,
    pub form_id: i32,
    pub email: String,
    pub name: Option<String>,
    pub locale: Option<String>,
    /// Field name → value.
    #[sea_orm(column_type = "JsonBinary")]
    pub fields: Json,
    #[sea_orm(column_type = "Text", nullable)]
    pub message: Option<String>,
    pub consent_processing: bool,
    pub consent_marketing: bool,
    pub consent_given_at: i64,
    #[sea_orm(column_type = "Text", nullable)]
    pub consent_text: Option<String>,
    pub page_url: Option<String>,
    pub referrer: Option<String>,
    /// `{source, medium, campaign, term, content}`, non-empty values only.
    #[sea_orm(column_type = "JsonBinary", nullable)]
    pub utm: Option<Json>,
    pub ip: Option<String>,
    pub country: Option<String>,
    /// The list the submission was planned to join when stored; null when
    /// no subscribe was planned.
    pub subscribe_list_id: Option<i32>,
    pub subscriber_id: Option<i32>,
    /// `SubscribeOutcome` in snake_case once the subscribe step finished;
    /// `pending` / `processing` while a planned one is unfinished (never
    /// exposed); null when none was planned.
    pub outcome: Option<String>,
    pub idempotency_key: Option<String>,
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
