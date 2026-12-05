//! Relay connections over [`Page`]s. Every collection field in the schema is
//! built with [`paginate`].

use std::future::Future;

use async_graphql::{
    OutputType, SimpleObject,
    connection::{Connection, Edge, OpaqueCursor, query},
};

use crate::services::pagination::{DEFAULT_PAGE, MAX_PAGE, Page, PageRequest};
use crate::utils::errors::AppResult;

/// Extra fields on every connection.
#[derive(SimpleObject)]
pub struct ConnectionMeta {
    /// Total number of items across all pages.
    pub total_count: i64,
}

pub type Cursor = OpaqueCursor<u64>;
pub type Conn<N> = Connection<Cursor, N, ConnectionMeta>;

/// Relay pagination arguments.
#[derive(Debug, Default, Clone)]
pub struct Args {
    pub after: Option<String>,
    pub before: Option<String>,
    pub first: Option<i32>,
    pub last: Option<i32>,
}

impl Args {
    pub fn new(
        after: Option<String>,
        before: Option<String>,
        first: Option<i32>,
        last: Option<i32>,
    ) -> Self {
        Self {
            after,
            before,
            first,
            last,
        }
    }
}

/// Resolve a connection. `fetch` is called with an offset window (and, for
/// `last` without `before`, once more beforehand to learn the total).
pub async fn paginate<N, F, Fut>(args: Args, fetch: F) -> async_graphql::Result<Conn<N>>
where
    N: OutputType,
    F: Fn(PageRequest) -> Fut,
    Fut: Future<Output = AppResult<Page<N>>>,
{
    query(
        args.after,
        args.before,
        args.first,
        args.last,
        |after: Option<Cursor>,
         before: Option<Cursor>,
         first: Option<usize>,
         last: Option<usize>| async move {
            let start = after.map(|c| c.0 + 1).unwrap_or(0);
            let (offset, limit) = match (first, last) {
                (Some(n), _) => {
                    let mut limit = (n as u64).min(MAX_PAGE);
                    if let Some(b) = &before {
                        limit = limit.min(b.0.saturating_sub(start));
                    }
                    (start, limit)
                }
                (None, Some(n)) => {
                    let end = match &before {
                        Some(b) => b.0,
                        None => fetch(PageRequest::new(0, 1)).await?.total,
                    };
                    let n = (n as u64).min(MAX_PAGE);
                    let offset = end.saturating_sub(n).max(start);
                    (offset, end.saturating_sub(offset))
                }
                (None, None) => {
                    let mut limit = DEFAULT_PAGE;
                    if let Some(b) = &before {
                        limit = limit.min(b.0.saturating_sub(start));
                    }
                    (start, limit)
                }
            };
            let page = if limit == 0 {
                let probe = fetch(PageRequest::new(0, 1)).await?;
                Page {
                    items: Vec::new(),
                    total: probe.total,
                    offset,
                }
            } else {
                fetch(PageRequest { offset, limit }).await?
            };
            let has_prev = offset > 0;
            let has_next = offset + (page.items.len() as u64) < page.total;
            let mut conn = Connection::with_additional_fields(
                has_prev,
                has_next,
                ConnectionMeta {
                    total_count: page.total as i64,
                },
            );
            conn.edges.extend(
                page.items
                    .into_iter()
                    .enumerate()
                    .map(|(i, n)| Edge::new(OpaqueCursor(offset + i as u64), n)),
            );
            Ok::<_, async_graphql::Error>(conn)
        },
    )
    .await
}
