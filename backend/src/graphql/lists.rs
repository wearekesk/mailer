//! PLACEHOLDER (be-platform): minimal `List` type so `Rule.list` compiles.
//! The audience domain owns this module; take its version at merge.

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
