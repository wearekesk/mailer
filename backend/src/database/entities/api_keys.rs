use sea_orm::entity::prelude::*;

/// A named API key. Only the SHA-256 of the key is stored; it acts as the
/// user who created it, narrowed to `brand_ids` and `scopes`.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "api_keys")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,
    /// The account (main user) the key belongs to.
    pub owner_user_id: i32,
    /// The user the key acts as (`login.id`).
    pub created_by: i32,
    pub name: String,
    /// First 8 characters of the key, for display.
    pub key_prefix: String,
    /// Hex SHA-256 of the key.
    #[sea_orm(unique)]
    pub key_hash: String,
    /// JSON array of brand ids; NULL = every brand the creator can access.
    pub brand_ids: Option<Json>,
    /// JSON array of scope strings.
    pub scopes: Json,
    pub expires_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub created_at: i64,
    pub revoked_at: Option<i64>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
