//! Brand media library (images for the email editor) and shared image
//! upload handling (brand logos).
//!
//! Files are stored under `<UPLOADS_DIR>/media/` and `<UPLOADS_DIR>/logos/`
//! with random names and served from `/uploads/...`. The image type is
//! sniffed from the bytes (never trusted from the filename); SVG is refused
//! because it can carry script and is served from the app origin.

use std::path::{Path, PathBuf};

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder,
};

use crate::auth::{Actor, Area};
use crate::database::entities::media_assets;
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

/// Upload size limit (matches the GraphQL multipart limit).
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl ImageKind {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }
}

/// Detect the image type from magic bytes.
pub fn sniff(bytes: &[u8]) -> Option<ImageKind> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageKind::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageKind::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageKind::Gif)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageKind::Webp)
    } else {
        None
    }
}

/// Pixel dimensions for PNG, GIF and JPEG (best effort; `None` otherwise).
pub fn dimensions(kind: ImageKind, b: &[u8]) -> Option<(u32, u32)> {
    let be16 =
        |i: usize| -> Option<u32> { Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as u32) };
    match kind {
        ImageKind::Png => {
            let w = u32::from_be_bytes(b.get(16..20)?.try_into().ok()?);
            let h = u32::from_be_bytes(b.get(20..24)?.try_into().ok()?);
            Some((w, h))
        }
        ImageKind::Gif => {
            let w = u16::from_le_bytes([*b.get(6)?, *b.get(7)?]) as u32;
            let h = u16::from_le_bytes([*b.get(8)?, *b.get(9)?]) as u32;
            Some((w, h))
        }
        ImageKind::Jpeg => {
            let mut i = 2;
            while i + 9 < b.len() {
                if b[i] != 0xFF {
                    i += 1;
                    continue;
                }
                let marker = b[i + 1];
                // SOF0..SOF15 except DHT(C4), JPG(C8), DAC(CC).
                if (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker) {
                    let h = be16(i + 5)?;
                    let w = be16(i + 7)?;
                    return Some((w, h));
                }
                let len = be16(i + 2)? as usize;
                i += 2 + len;
            }
            None
        }
        ImageKind::Webp => None,
    }
}

/// Validate an uploaded image and return its kind.
pub fn validate_image(field: &str, bytes: &[u8]) -> AppResult<ImageKind> {
    if bytes.is_empty() {
        return Err(AppError::validation(field, "The file is empty"));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(AppError::validation(field, "Images may be at most 5 MB"));
    }
    sniff(bytes).ok_or_else(|| AppError::validation(field, "Upload a PNG, JPEG, GIF or WebP image"))
}

/// Write `bytes` as `<uploads_dir>/<sub>/<random>.<ext>`; returns the file name.
pub async fn store(
    uploads_dir: &str,
    sub: &str,
    kind: ImageKind,
    bytes: &[u8],
) -> AppResult<String> {
    let dir = Path::new(uploads_dir).join(sub);
    tokio::fs::create_dir_all(&dir).await?;
    let name = format!("{}.{}", crate::utils::crypto::random_hex(16), kind.ext());
    tokio::fs::write(dir.join(&name), bytes).await?;
    Ok(name)
}

/// Best-effort removal of a stored upload (only plain file names accepted).
pub async fn remove(uploads_dir: &str, sub: &str, name: &str) {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.starts_with('.') {
        return;
    }
    let path: PathBuf = Path::new(uploads_dir).join(sub).join(name);
    if let Err(e) = tokio::fs::remove_file(&path).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %e, path = %path.display(), "failed to remove upload");
    }
}

pub fn url_for(name: &str) -> String {
    format!("/uploads/media/{name}")
}

// ── Media library ────────────────────────────────────────────────────────────

pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<media_assets::Model>> {
    require_editor(actor)?;
    authz::brand(db, actor, brand_id).await?;
    let mut select = media_assets::Entity::find()
        .filter(media_assets::Column::App.eq(brand_id))
        .order_by_desc(media_assets::Column::Id);
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        use sea_orm::sea_query::{Expr, extension::postgres::PgExpr};
        select = select.filter(
            Expr::col((media_assets::Entity, media_assets::Column::Filename))
                .ilike(crate::services::lists::like_contains(q)),
        );
    }
    pagination::fetch(db, select, page).await
}

/// Anyone who edits email content (campaigns, templates, autoresponders).
fn require_editor(actor: &Actor) -> AppResult<()> {
    if actor.can(Area::Campaigns) || actor.can(Area::Templates) || actor.can(Area::Lists) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub async fn upload<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads_dir: &str,
    brand_id: i32,
    filename: &str,
    bytes: &[u8],
    alt: Option<String>,
) -> AppResult<media_assets::Model> {
    require_editor(actor)?;
    authz::brand(db, actor, brand_id).await?;
    let kind = validate_image("file", bytes)?;
    let dims = dimensions(kind, bytes);
    let stored = store(uploads_dir, "media", kind, bytes).await?;
    let display = crate::services::attachments::sanitize_filename(filename);
    let row = media_assets::ActiveModel {
        app: Set(brand_id),
        stored_name: Set(stored.clone()),
        filename: Set(display.chars().take(255).collect()),
        mime_type: Set(Some(kind.mime().to_string())),
        size: Set(Some(bytes.len() as i32)),
        width: Set(dims.map(|d| d.0 as i32)),
        height: Set(dims.map(|d| d.1 as i32)),
        alt: Set(alt
            .map(|a| a.trim().chars().take(500).collect::<String>())
            .filter(|a| !a.is_empty())),
        created_at: Set(chrono::Utc::now().timestamp()),
        ..Default::default()
    }
    .insert(db)
    .await;
    match row {
        Ok(r) => Ok(r),
        Err(e) => {
            remove(uploads_dir, "media", &stored).await;
            Err(e.into())
        }
    }
}

/// Delete assets by id; ids the caller can't access are ignored. Returns the
/// number deleted.
pub async fn delete_many<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads_dir: &str,
    ids: &[i32],
) -> AppResult<u64> {
    require_editor(actor)?;
    if ids.is_empty() {
        return Ok(0);
    }
    let rows = media_assets::Entity::find()
        .filter(media_assets::Column::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?;
    let mut n = 0;
    for row in rows {
        if authz::brand(db, actor, row.app).await.is_err() {
            continue;
        }
        media_assets::Entity::delete_by_id(row.id).exec(db).await?;
        remove(uploads_dir, "media", &row.stored_name).await;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn sniffs_and_measures_png() {
        let b = png(120, 40);
        assert_eq!(sniff(&b), Some(ImageKind::Png));
        assert_eq!(dimensions(ImageKind::Png, &b), Some((120, 40)));
    }

    #[test]
    fn measures_gif_and_jpeg() {
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&[10, 0, 20, 0]);
        assert_eq!(dimensions(ImageKind::Gif, &gif), Some((10, 20)));

        // SOI, APP0 (len 4), SOF0 with h=33 w=44.
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00,
            0x21, 0x00, 0x2C, 0x03,
        ];
        assert_eq!(sniff(&jpeg), Some(ImageKind::Jpeg));
        assert_eq!(dimensions(ImageKind::Jpeg, &jpeg), Some((44, 33)));
    }

    #[test]
    fn rejects_svg_and_empty() {
        assert!(validate_image("file", b"<svg xmlns='http://www.w3.org/2000/svg'/>").is_err());
        assert!(validate_image("file", b"").is_err());
    }
}
