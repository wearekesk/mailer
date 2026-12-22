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

use crate::auth::{Actor, Scope};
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
    actor.require(Scope::MediaRead)?;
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

pub async fn upload<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads_dir: &str,
    brand_id: i32,
    filename: &str,
    bytes: &[u8],
    alt: Option<String>,
) -> AppResult<media_assets::Model> {
    actor.require(Scope::MediaWrite)?;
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
    actor.require(Scope::MediaWrite)?;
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

// ── Inline images ────────────────────────────────────────────────────────────

/// At most this many images, and this many bytes in all, go inside one
/// email; the rest stay linked.
pub const MAX_EMBEDS: usize = 5;
pub const MAX_EMBED_BYTES: usize = 10 * 1024 * 1024;

fn img_tag_re() -> &'static regex::Regex {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(?is)<img\b[^>]*>").unwrap())
}

fn embed_attr_re() -> &'static regex::Regex {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(r#"(?i)\sdata-embed(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s/>]+))?(?:[\s/>]|$)"#)
            .unwrap()
    })
}

fn src_attr_re() -> &'static regex::Regex {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r#"(?i)(\ssrc\s*=\s*)("[^"]*"|'[^']*')"#).unwrap())
}

/// The media-library file a URL points at: the name after `/uploads/media/`,
/// as `store` names files (random hex plus an image extension).
fn media_name(src: &str) -> Option<&str> {
    let name = src.rsplit_once("/uploads/media/")?.1;
    let (stem, ext) = name.split_once('.')?;
    let ok = stem.len() == 32
        && stem.bytes().all(|b| b.is_ascii_hexdigit())
        && matches!(ext, "png" | "jpg" | "gif" | "webp");
    ok.then_some(name)
}

/// An `<img>` tag's `src` when the tag is marked `data-embed`.
fn embed_src(tag: &str) -> Option<String> {
    embed_attr_re().find(tag)?;
    let caps = src_attr_re().captures(tag)?;
    let quoted = caps.get(2)?.as_str();
    Some(quoted[1..quoted.len() - 1].to_string())
}

/// The media-library files that `<img data-embed>` tags in `html` show, in
/// order of first use.
pub fn embed_names(html: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for m in img_tag_re().find_iter(html) {
        if let Some(name) = embed_src(m.as_str()).as_deref().and_then(media_name)
            && !names.iter().any(|n| n == name)
        {
            names.push(name.to_string());
        }
    }
    names
}

/// Points each `<img data-embed>` whose file is in `cids` at `cid:<id>`, and
/// drops the `data-embed` marker from the marked tags. Other images stay
/// linked.
pub fn apply_embeds(html: &str, cids: &std::collections::HashMap<String, String>) -> String {
    img_tag_re()
        .replace_all(html, |c: &regex::Captures| {
            let tag = &c[0];
            let Some(src) = embed_src(tag) else {
                return tag.to_string();
            };
            // The match runs from the space before `data-embed` to the
            // character after it; keep a closing `/` or `>`.
            let unmarked =
                embed_attr_re().replace(tag, |m: &regex::Captures| match m[0].chars().last() {
                    Some(c @ ('/' | '>')) => c.to_string(),
                    _ => " ".to_string(),
                });
            match media_name(&src).and_then(|n| cids.get(n)) {
                Some(cid) => src_attr_re()
                    .replace(&unmarked, |m: &regex::Captures| {
                        format!("{}\"cid:{cid}\"", &m[1])
                    })
                    .into_owned(),
                None => unmarked.into_owned(),
            }
        })
        .into_owned()
}

/// Carries the brand's own media-library images marked `<img data-embed>`
/// inside the email instead of linking them, so they show without the reader
/// loading remote images. Files of other brands, unknown names and anything
/// past the limits stay linked.
pub async fn embed_images<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    uploads_dir: &str,
    html: &str,
) -> (String, Vec<crate::services::mailer::InlineImage>) {
    let names = embed_names(html);
    let mut cids = std::collections::HashMap::new();
    let mut images = Vec::new();
    if !names.is_empty() {
        let owned = media_assets::Entity::find()
            .filter(media_assets::Column::App.eq(brand_id))
            .filter(media_assets::Column::StoredName.is_in(names.iter().cloned()))
            .all(db)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = ?e, brand = brand_id, "inline images: media lookup failed");
                Vec::new()
            });
        let mut total = 0;
        for name in names
            .iter()
            .filter(|n| owned.iter().any(|a| &a.stored_name == *n))
        {
            if images.len() == MAX_EMBEDS {
                break;
            }
            let bytes = match tokio::fs::read(Path::new(uploads_dir).join("media").join(name)).await
            {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!(error = ?e, file = %name, "inline images: file missing; left linked");
                    continue;
                }
            };
            let Some(kind) = sniff(&bytes) else { continue };
            if bytes.len() > MAX_IMAGE_BYTES || total + bytes.len() > MAX_EMBED_BYTES {
                continue;
            }
            total += bytes.len();
            let cid = format!("{}@mailer", crate::utils::crypto::random_hex(12));
            cids.insert(name.clone(), cid.clone());
            images.push(crate::services::mailer::InlineImage {
                content_id: cid,
                content_type: kind.mime().to_string(),
                bytes,
            });
        }
    }
    (apply_embeds(html, &cids), images)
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

    const A: &str = "0123456789abcdef0123456789abcdef.jpg";
    const B: &str = "fedcba9876543210fedcba9876543210.png";

    #[test]
    fn embed_names_only_take_marked_media_library_images() {
        let html = format!(
            r#"<img data-embed src="https://m.example/uploads/media/{A}" alt="a">
               <img src="https://m.example/uploads/media/{B}">
               <IMG SRC='/uploads/media/{B}' DATA-EMBED>
               <img data-embed src="https://elsewhere.example/banner.jpg">
               <img data-embed src="/uploads/media/../secret.jpg">
               <img data-embed-x src="/uploads/media/{A}">
               <img data-embed src="/uploads/media/{A}">"#
        );
        assert_eq!(embed_names(&html), vec![A.to_string(), B.to_string()]);
    }

    #[test]
    fn apply_embeds_rewrites_known_files_and_drops_the_marker() {
        let cids = std::collections::HashMap::from([(A.to_string(), "c1@mailer".to_string())]);
        let html = format!(
            r#"<img data-embed src="https://m.example/uploads/media/{A}" alt="a"><img src='/uploads/media/{B}' data-embed/><img src="x.png" data-embed>"#
        );
        assert_eq!(
            apply_embeds(&html, &cids),
            format!(
                r#"<img src="cid:c1@mailer" alt="a"><img src='/uploads/media/{B}'/><img src="x.png">"#
            )
        );
        // Unmarked images are left exactly as they were.
        let plain = format!(r#"<p>Hi</p><img src="/uploads/media/{A}" width="560">"#);
        assert_eq!(apply_embeds(&plain, &cids), plain);
    }

    /// Only the brand's own files are carried; the rest stay linked.
    #[tokio::test]
    async fn db_embed_images_carries_own_files_only() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let tag = crate::utils::crypto::random_hex(4);
        let brand = |n: &str| crate::database::entities::apps::ActiveModel {
            app_name: Set(Some(format!("{n}-{tag}"))),
            ..Default::default()
        };
        let ours = brand("ours").insert(&db).await.unwrap();
        let theirs = brand("theirs").insert(&db).await.unwrap();
        let dir = std::env::temp_dir().join(format!("mailer-embed-{tag}"));
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
        let mut names = Vec::new();
        for (app, kind) in [(ours.id, ImageKind::Jpeg), (theirs.id, ImageKind::Jpeg)] {
            let name = store(dir.to_str().unwrap(), "media", kind, &jpeg)
                .await
                .unwrap();
            media_assets::ActiveModel {
                app: Set(app),
                stored_name: Set(name.clone()),
                filename: Set("banner.jpg".into()),
                created_at: Set(0),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
            names.push(name);
        }
        let html = format!(
            r#"<img data-embed src="https://m.example/uploads/media/{}"><img data-embed src="https://m.example/uploads/media/{}">"#,
            names[0], names[1]
        );
        let (out, images) = embed_images(&db, ours.id, dir.to_str().unwrap(), &html).await;
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].content_type, "image/jpeg");
        assert_eq!(images[0].bytes, jpeg);
        assert!(out.contains(&format!(r#"src="cid:{}""#, images[0].content_id)));
        assert!(out.contains(&format!("/uploads/media/{}", names[1])));
        assert!(!out.contains("data-embed"));

        // A file listed in the library but missing on disk stays linked.
        tokio::fs::remove_file(dir.join("media").join(&names[0]))
            .await
            .unwrap();
        let (out, images) = embed_images(&db, ours.id, dir.to_str().unwrap(), &html).await;
        assert!(images.is_empty());
        assert!(out.contains(&format!("/uploads/media/{}", names[0])));

        let _ = tokio::fs::remove_dir_all(&dir).await;
        for id in [ours.id, theirs.id] {
            media_assets::Entity::delete_many()
                .filter(media_assets::Column::App.eq(id))
                .exec(&db)
                .await
                .unwrap();
            crate::database::entities::apps::Entity::delete_by_id(id)
                .exec(&db)
                .await
                .unwrap();
        }
    }
}
