//! Offset pagination shared by every listing operation. GraphQL turns it
//! into Relay connections (`graphql::connection`); MCP uses it directly.

use sea_orm::{ConnectionTrait, EntityTrait, FromQueryResult, PaginatorTrait, QuerySelect, Select};

use crate::utils::errors::AppResult;

/// Hard upper bound on a single page.
pub const MAX_PAGE: u64 = 500;
pub const DEFAULT_PAGE: u64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub offset: u64,
    pub limit: u64,
}

impl Default for PageRequest {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: DEFAULT_PAGE,
        }
    }
}

impl PageRequest {
    pub fn new(offset: u64, limit: u64) -> Self {
        Self {
            offset,
            limit: limit.clamp(1, MAX_PAGE),
        }
    }

    /// Everything (bounded by `MAX_PAGE`), for small collections.
    pub fn all() -> Self {
        Self::new(0, MAX_PAGE)
    }
}

#[derive(Debug, Clone)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Total rows matching the query, ignoring pagination.
    pub total: u64,
    pub offset: u64,
}

impl<T> Page<T> {
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> Page<U> {
        Page {
            items: self.items.into_iter().map(f).collect(),
            total: self.total,
            offset: self.offset,
        }
    }

    pub fn has_next(&self) -> bool {
        self.offset + (self.items.len() as u64) < self.total
    }

    /// Page over an in-memory vector (for derived collections such as report
    /// sub-lists).
    pub fn from_vec(all: Vec<T>, req: PageRequest) -> Self {
        let total = all.len() as u64;
        let items = all
            .into_iter()
            .skip(req.offset as usize)
            .take(req.limit as usize)
            .collect();
        Page {
            items,
            total,
            offset: req.offset,
        }
    }
}

/// Run `select` with the page's offset/limit plus a COUNT for the total.
pub async fn fetch<E, M, C>(db: &C, select: Select<E>, req: PageRequest) -> AppResult<Page<M>>
where
    E: EntityTrait<Model = M>,
    M: FromQueryResult + Sized + Send + Sync,
    C: ConnectionTrait,
{
    let total = select.clone().count(db).await?;
    let items = select.offset(req.offset).limit(req.limit).all(db).await?;
    Ok(Page {
        items,
        total,
        offset: req.offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_limit() {
        assert_eq!(PageRequest::new(0, 0).limit, 1);
        assert_eq!(PageRequest::new(0, 10_000).limit, MAX_PAGE);
    }

    #[test]
    fn vec_paging() {
        let p = Page::from_vec((0..10).collect::<Vec<_>>(), PageRequest::new(8, 5));
        assert_eq!(p.items, vec![8, 9]);
        assert_eq!(p.total, 10);
        assert!(!p.has_next());
        let p = Page::from_vec((0..10).collect::<Vec<_>>(), PageRequest::new(0, 5));
        assert!(p.has_next());
    }
}
