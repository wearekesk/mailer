//! PLACEHOLDER (sending branch): the real `List` type is owned by the
//! audience domain and replaces this file at merge. Only the wrapper shape
//! `List(pub lists::Model)` is relied upon.

use async_graphql::Object;

use crate::database::entities::lists;
use crate::utils::opaque_id::{List as ListTag, OpaqueId};

pub struct List(pub lists::Model);

#[Object]
impl List {
    async fn id(&self) -> OpaqueId<ListTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        self.0.name.as_deref().unwrap_or_default()
    }
}
