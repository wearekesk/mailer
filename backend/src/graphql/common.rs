//! Small types and helpers shared by several GraphQL domains.

use async_graphql::{Context, SimpleObject, Upload};

use crate::utils::errors::{AppError, AppResult};

/// Result of a bulk operation.
#[derive(SimpleObject, Debug, Clone, Copy)]
pub struct BulkResult {
    /// Number of rows added, changed or removed.
    pub affected: i32,
}

impl BulkResult {
    pub fn new(affected: u64) -> Self {
        Self {
            affected: i32::try_from(affected).unwrap_or(i32::MAX),
        }
    }
}

/// Upper bound for uploaded files (also enforced by the multipart parser).
pub const MAX_UPLOAD_BYTES: u64 = 5 * 1024 * 1024;

/// Read an uploaded file fully into memory (bounded by [`MAX_UPLOAD_BYTES`]).
pub async fn read_upload(ctx: &Context<'_>, file: &Upload) -> AppResult<Vec<u8>> {
    let value = file
        .value(ctx)
        .map_err(|e| AppError::validation("file", format!("Unreadable upload: {e}")))?;
    if value.size()? > MAX_UPLOAD_BYTES {
        return Err(AppError::validation("file", "File is larger than 5 MB"));
    }
    let mut content = value.content;
    tokio::task::spawn_blocking(move || {
        use std::io::{Read, Seek, SeekFrom};
        content.seek(SeekFrom::Start(0))?;
        let mut buf = Vec::new();
        content.take(MAX_UPLOAD_BYTES).read_to_end(&mut buf)?;
        Ok::<_, std::io::Error>(buf)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
    .map_err(AppError::from)
}
