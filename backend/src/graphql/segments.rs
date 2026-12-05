//! PLACEHOLDER (sending branch): the real `Segment` type is owned by the
//! audience domain and replaces this file at merge. Only the wrapper shape
//! `Segment(pub seg::Model)` is relied upon.

use async_graphql::Object;

use crate::database::entities::seg;
use crate::utils::opaque_id::{OpaqueId, Segment as SegmentTag};

pub struct Segment(pub seg::Model);

#[Object]
impl Segment {
    async fn id(&self) -> OpaqueId<SegmentTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        self.0.name.as_deref().unwrap_or_default()
    }
}
