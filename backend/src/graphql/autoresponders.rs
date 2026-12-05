//! PLACEHOLDER (be-platform): minimal `Autoresponder` type so
//! `Rule.autoresponder` compiles. The sending domain owns this module; take
//! its version at merge.

use async_graphql::Object;

use crate::database::entities::ares;
use crate::utils::opaque_id::{Autoresponder as AutoresponderTag, OpaqueId};

pub struct Autoresponder(pub ares::Model);

#[Object]
impl Autoresponder {
    async fn id(&self) -> OpaqueId<AutoresponderTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        self.0.name.as_deref().unwrap_or_default()
    }
}
