//! Reading GraphQL multipart uploads.

use std::io::Read;

use async_graphql::{Context, Upload};

use crate::utils::errors::{AppError, AppResult};

/// Upload size limit (the multipart parser enforces the same bound).
pub const MAX_UPLOAD_BYTES: u64 = 5 * 1024 * 1024;

/// `(filename, bytes)` of an uploaded file.
pub fn read(ctx: &Context<'_>, file: &Upload, field: &str) -> AppResult<(String, Vec<u8>)> {
    let value = file
        .value(ctx)
        .map_err(|_| AppError::validation(field, "Upload is missing"))?;
    if value.size().unwrap_or(0) > MAX_UPLOAD_BYTES {
        return Err(AppError::validation(field, "Files may be at most 5 MB"));
    }
    let filename = value.filename.clone();
    let mut bytes = Vec::new();
    value
        .content
        .take(MAX_UPLOAD_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_UPLOAD_BYTES {
        return Err(AppError::validation(field, "Files may be at most 5 MB"));
    }
    Ok((filename, bytes))
}
