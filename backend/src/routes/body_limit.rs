//! Request body size limits.
//!
//! - `/graphql`: [`GRAPHQL_LIMIT`] (multipart uploads: up to 10 files of
//!   5 MB each, plus the operations JSON).
//! - `/v1/mcp`: [`MCP_LIMIT`] (tool calls may carry whole email HTML).
//! - Everything else (webhooks, public forms, one-click unsubscribe,
//!   tracking, files): [`DEFAULT_LIMIT`].
//!
//! A declared `Content-Length` over the limit is refused up front; bodies
//! without one (chunked) are read up to the limit. Either way the response
//! is `413 Payload Too Large`.

use poem::{
    Body, Endpoint, IntoResponse, Middleware, Request, Response, Result,
    error::ReadBodyError,
    http::{Method, StatusCode, header},
};

pub const DEFAULT_LIMIT: usize = 1024 * 1024;
pub const MCP_LIMIT: usize = 10 * 1024 * 1024;
pub const GRAPHQL_LIMIT: usize = 55 * 1024 * 1024;

/// Limit for a request path.
pub fn limit_for(path: &str) -> usize {
    let under = |prefix: &str| {
        path == prefix
            || path
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('/'))
    };
    if under("/graphql") {
        GRAPHQL_LIMIT
    } else if under("/v1/mcp") {
        MCP_LIMIT
    } else {
        DEFAULT_LIMIT
    }
}

pub struct BodyLimit;

impl<E: Endpoint> Middleware<E> for BodyLimit {
    type Output = BodyLimitEndpoint<E>;

    fn transform(&self, ep: E) -> Self::Output {
        BodyLimitEndpoint { inner: ep }
    }
}

pub struct BodyLimitEndpoint<E> {
    inner: E,
}

fn too_large() -> Response {
    StatusCode::PAYLOAD_TOO_LARGE.into_response()
}

impl<E: Endpoint> Endpoint for BodyLimitEndpoint<E> {
    type Output = Response;

    async fn call(&self, mut req: Request) -> Result<Self::Output> {
        if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
            return self.inner.call(req).await.map(IntoResponse::into_response);
        }
        let limit = limit_for(req.uri().path());
        let declared = req
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok());
        match declared {
            Some(n) if n > limit as u64 => return Ok(too_large()),
            // The server enforces the declared length.
            Some(_) => {}
            None => match req.take_body().into_bytes_limit(limit).await {
                Ok(bytes) => req.set_body(Body::from_bytes(bytes)),
                Err(ReadBodyError::PayloadTooLarge) => return Ok(too_large()),
                Err(e) => return Err(e.into()),
            },
        }
        self.inner.call(req).await.map(IntoResponse::into_response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use poem::{EndpointExt, handler};

    #[handler]
    async fn echo(body: Vec<u8>) -> String {
        body.len().to_string()
    }

    #[test]
    fn limits_by_path() {
        assert_eq!(limit_for("/graphql"), GRAPHQL_LIMIT);
        assert_eq!(limit_for("/graphql/ws"), GRAPHQL_LIMIT);
        assert_eq!(limit_for("/graphqlx"), DEFAULT_LIMIT);
        assert_eq!(limit_for("/v1/mcp"), MCP_LIMIT);
        assert_eq!(limit_for("/webhooks/sns/events"), DEFAULT_LIMIT);
        assert_eq!(limit_for("/forms/subscribe/x"), DEFAULT_LIMIT);
    }

    async fn post(path: &str, body: Body, length: Option<usize>) -> Response {
        let mut b = Request::builder()
            .method(Method::POST)
            .uri(path.parse().unwrap());
        if let Some(n) = length {
            b = b.header(header::CONTENT_LENGTH, n.to_string());
        }
        echo.with(BodyLimit).get_response(b.body(body)).await
    }

    #[tokio::test]
    async fn oversized_bodies_get_413() {
        use tokio::io::AsyncReadExt;
        let small = vec![b'a'; 1000];
        let resp = post("/webhooks/x", small.clone().into(), Some(1000)).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.into_body().into_string().await.unwrap(), "1000");

        // Declared length over the limit.
        let resp = post("/forms/subscribe/x", small.into(), Some(DEFAULT_LIMIT + 1)).await;
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
        // No Content-Length (chunked): read up to the limit.
        let chunked = |n: usize| Body::from_async_read(tokio::io::repeat(b'a').take(n as u64));
        let resp = post("/webhooks/x", chunked(DEFAULT_LIMIT + 10), None).await;
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let resp = post("/webhooks/x", chunked(DEFAULT_LIMIT), None).await;
        assert_eq!(resp.status(), StatusCode::OK);
        // GraphQL takes larger bodies.
        let resp = post("/graphql", chunked(DEFAULT_LIMIT + 10), None).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let resp = post("/graphql", Body::empty(), Some(GRAPHQL_LIMIT + 1)).await;
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }
}
