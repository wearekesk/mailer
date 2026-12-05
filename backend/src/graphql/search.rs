//! Global search for the command palette.

use async_graphql::{Context, Enum, Object, Result, SimpleObject};

use super::context::{actor, db};
use crate::services::search as svc;
use crate::utils::opaque_id::{
    Brand, Campaign, List, OpaqueId, OpaqueTag, Segment, Subscriber, Template,
};

#[derive(Enum, Copy, Clone, Debug, PartialEq, Eq)]
pub enum SearchHitKind {
    Brand,
    List,
    Campaign,
    Template,
    Segment,
    Subscriber,
}

#[derive(SimpleObject)]
pub struct SearchHit {
    pub kind: SearchHitKind,
    /// Opaque id of the hit (type depends on kind).
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub brand_id: OpaqueId<Brand>,
    /// For SUBSCRIBER hits: the list they belong to.
    pub list_id: Option<OpaqueId<List>>,
}

fn token<T: OpaqueTag>(id: i32) -> String {
    OpaqueId::<T>::new(id).to_string()
}

impl From<svc::Hit> for SearchHit {
    fn from(h: svc::Hit) -> Self {
        let (kind, id) = match h.kind {
            svc::HitKind::Brand => (SearchHitKind::Brand, token::<Brand>(h.id)),
            svc::HitKind::List => (SearchHitKind::List, token::<List>(h.id)),
            svc::HitKind::Campaign => (SearchHitKind::Campaign, token::<Campaign>(h.id)),
            svc::HitKind::Template => (SearchHitKind::Template, token::<Template>(h.id)),
            svc::HitKind::Segment => (SearchHitKind::Segment, token::<Segment>(h.id)),
            svc::HitKind::Subscriber => (SearchHitKind::Subscriber, token::<Subscriber>(h.id)),
        };
        Self {
            kind,
            id,
            title: h.title,
            subtitle: h.subtitle.filter(|s| !s.is_empty()),
            brand_id: OpaqueId::new(h.brand_id),
            list_id: h.list_id.map(OpaqueId::new),
        }
    }
}

#[derive(Default)]
pub struct SearchQuery;

#[Object]
impl SearchQuery {
    /// Global search for the command palette.
    async fn search(
        &self,
        ctx: &Context<'_>,
        query: String,
        #[graphql(default = 10)] first: Option<i32>,
    ) -> Result<Vec<SearchHit>> {
        let limit = u64::try_from(first.unwrap_or(10).max(1)).unwrap_or(1);
        let hits = svc::search(db(ctx), actor(ctx)?, &query, limit).await?;
        Ok(hits.into_iter().map(SearchHit::from).collect())
    }
}
