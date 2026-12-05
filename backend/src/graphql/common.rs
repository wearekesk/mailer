//! Small types shared by several GraphQL domains.

use async_graphql::SimpleObject;

/// Result of a bulk operation.
#[derive(SimpleObject)]
pub struct BulkResult {
    pub affected: i32,
}
