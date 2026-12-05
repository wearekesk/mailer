//! File attachments of campaigns and autoresponder emails.
//!
//! Files live on disk under `<UPLOADS_DIR>/campaign-attachments/<id>/` and
//! `<UPLOADS_DIR>/ares-attachments/<id>/`; the directory listing is the
//! source of truth. Authorization happens in the owning services
//! (`campaigns`, `autoresponders`); this module only does storage.

use std::path::{Path, PathBuf};

use tokio::fs;
use tokio::io::AsyncWriteExt;

use crate::services::mailer::EmailAttachment;

/// Maximum size of a single attachment, in bytes (5 MB, the upload cap).
pub const MAX_ATTACHMENT_BYTES: usize = 5 * 1024 * 1024;
/// Maximum number of attachments per email.
pub const MAX_ATTACHMENTS: usize = 10;

/// Whose attachments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Campaign(i32),
    AresEmail(i32),
}

impl Owner {
    fn dir(self, root: &Path) -> PathBuf {
        match self {
            Owner::Campaign(id) => root.join("campaign-attachments").join(id.to_string()),
            Owner::AresEmail(id) => root.join("ares-attachments").join(id.to_string()),
        }
    }
}

/// One stored attachment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAttachment {
    pub filename: String,
    pub size: u64,
}

/// Sanitize an upload filename: strip path separators, drop leading dots,
/// keep only `[A-Za-z0-9._-]`. Empty result → `attachment`.
pub fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut s: String = base
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '.' | '_' | '-' => c,
            _ => '_',
        })
        .collect();
    while s.starts_with('.') {
        s.remove(0);
    }
    s.truncate(150);
    if s.is_empty() {
        "attachment".to_string()
    } else {
        s
    }
}

/// Save bytes as an attachment. Returns the sanitized filename written.
pub async fn save(
    root: &Path,
    owner: Owner,
    filename: &str,
    bytes: &[u8],
) -> std::io::Result<String> {
    let dir = owner.dir(root);
    fs::create_dir_all(&dir).await?;
    let safe = sanitize_filename(filename);
    let path = dir.join(&safe);
    let mut f = fs::File::create(&path).await?;
    f.write_all(bytes).await?;
    f.sync_all().await?;
    Ok(safe)
}

/// Delete one attachment by name (missing files are fine).
pub async fn delete(root: &Path, owner: Owner, filename: &str) -> std::io::Result<()> {
    let path = owner.dir(root).join(sanitize_filename(filename));
    match fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Delete every attachment of `owner`.
pub async fn delete_all(root: &Path, owner: Owner) {
    let dir = owner.dir(root);
    if let Err(e) = fs::remove_dir_all(&dir).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(error = %e, ?dir, "failed to remove attachments");
    }
}

/// Copy every attachment of `from` to `to` (used by duplicate).
pub async fn copy_all(root: &Path, from: Owner, to: Owner) -> std::io::Result<()> {
    let items = list(root, from).await;
    if items.is_empty() {
        return Ok(());
    }
    let (src, dst) = (from.dir(root), to.dir(root));
    fs::create_dir_all(&dst).await?;
    for a in items {
        fs::copy(src.join(&a.filename), dst.join(&a.filename)).await?;
    }
    Ok(())
}

/// Attachments currently on disk, sorted by name.
pub async fn list(root: &Path, owner: Owner) -> Vec<StoredAttachment> {
    let dir = owner.dir(root);
    let mut out = Vec::new();
    let Ok(mut rd) = fs::read_dir(&dir).await else {
        return out;
    };
    while let Ok(Some(entry)) = rd.next_entry().await {
        let Ok(meta) = entry.metadata().await else {
            continue;
        };
        if meta.is_file()
            && let Some(name) = entry.file_name().to_str()
        {
            out.push(StoredAttachment {
                filename: name.to_string(),
                size: meta.len(),
            });
        }
    }
    out.sort_by(|a, b| a.filename.cmp(&b.filename));
    out
}

/// Read one attachment: `(bytes, content type)`.
pub async fn read(root: &Path, owner: Owner, filename: &str) -> Option<(Vec<u8>, String)> {
    let safe = sanitize_filename(filename);
    if safe != filename {
        return None;
    }
    let path = owner.dir(root).join(&safe);
    let bytes = fs::read(&path).await.ok()?;
    Some((bytes, guess_content_type(&path)))
}

/// Load every attachment into memory, ready to send.
pub async fn load(root: &Path, owner: Owner) -> Vec<EmailAttachment> {
    let dir = owner.dir(root);
    let mut out = Vec::new();
    for a in list(root, owner).await {
        let path = dir.join(&a.filename);
        match fs::read(&path).await {
            Ok(bytes) => out.push(EmailAttachment {
                content_type: guess_content_type(&path),
                filename: a.filename,
                bytes,
            }),
            Err(e) => tracing::warn!(error = ?e, ?path, "skip attachment: read failed"),
        }
    }
    out
}

pub fn guess_content_type(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "csv" => "text/csv",
        "txt" => "text/plain",
        "html" | "htm" => "text/html",
        "ics" => "text/calendar",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
    .to_string()
}

/// True if a file extension is in the brand's `allowed_attachments` list
/// (comma-separated bare extensions, case-insensitive). Empty = anything.
pub fn extension_allowed(allowed: Option<&str>, filename: &str) -> bool {
    let raw = match allowed {
        Some(s) if !s.trim().is_empty() => s,
        _ => return true,
    };
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    raw.split(',')
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .any(|allowed_ext| allowed_ext == ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_strips_path_components() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("C:\\x\\name.pdf"), "name.pdf");
        assert_eq!(sanitize_filename("name.pdf"), "name.pdf");
        assert_eq!(
            sanitize_filename("file with spaces.pdf"),
            "file_with_spaces.pdf"
        );
        assert_eq!(sanitize_filename(""), "attachment");
        assert_eq!(sanitize_filename(".hidden"), "hidden");
        assert_eq!(sanitize_filename(".."), "attachment");
    }

    #[test]
    fn extension_allowed_when_allowlist_empty() {
        assert!(extension_allowed(None, "file.exe"));
        assert!(extension_allowed(Some(""), "file.exe"));
        assert!(extension_allowed(Some("   "), "file.exe"));
    }

    #[test]
    fn extension_allowed_filters_correctly() {
        let allow = Some("pdf, .doc,docx,jpg");
        assert!(extension_allowed(allow, "report.pdf"));
        assert!(extension_allowed(allow, "report.PDF"));
        assert!(extension_allowed(allow, "a.doc"));
        assert!(extension_allowed(allow, "photo.jpg"));
        assert!(!extension_allowed(allow, "danger.exe"));
        assert!(!extension_allowed(allow, "noext"));
    }

    #[tokio::test]
    async fn save_list_read_delete_roundtrip() {
        let root = std::env::temp_dir().join(format!("mailer-att-{}", std::process::id()));
        let owner = Owner::Campaign(42);
        let name = save(&root, owner, "../hello world.txt", b"hi")
            .await
            .unwrap();
        assert_eq!(name, "hello_world.txt");
        let items = list(&root, owner).await;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].size, 2);
        assert!(read(&root, owner, "../hello_world.txt").await.is_none());
        let (bytes, ct) = read(&root, owner, "hello_world.txt").await.unwrap();
        assert_eq!(bytes, b"hi");
        assert_eq!(ct, "text/plain");
        copy_all(&root, owner, Owner::AresEmail(1)).await.unwrap();
        assert_eq!(list(&root, Owner::AresEmail(1)).await.len(), 1);
        delete(&root, owner, "hello_world.txt").await.unwrap();
        assert!(list(&root, owner).await.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
