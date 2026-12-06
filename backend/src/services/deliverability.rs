//! Deliverability: the per-brand suppression list (emails never sent to) and
//! blocked domains (signups from these domains are rejected).
//!
//! Every public operation takes the calling [`Actor`]; ownership is enforced
//! through [`authz`] and the sub-user area via `deliverability:*` scopes.
//! Emails and domains are normalized (trimmed, lower-cased) and validated
//! before they are stored; duplicates are skipped silently.

use std::collections::HashSet;

use sea_orm::{
    ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect,
};

use crate::auth::{Actor, Scope};
use crate::database::entities::{blocked_domains, suppression_list};
use crate::services::pagination::{self, Page, PageRequest};
use crate::services::search::contains_ci;
use crate::services::{authz, subscribers};
use crate::utils::errors::{AppError, AppResult};

/// Most entries accepted by one add call (imports are bounded by the 5 MB
/// upload limit instead).
pub const MAX_BULK_ADD: usize = 10_000;
/// Rows per INSERT / existence lookup.
const CHUNK: usize = 1_000;

// ── Normalization ────────────────────────────────────────────────────────────

/// Trimmed, lower-cased email, or `None` when it isn't a valid address.
pub fn normalize_email(raw: &str) -> Option<String> {
    let email = raw.trim().trim_matches(|c| c == '<' || c == '>').trim();
    if !subscribers::is_valid_email(email) {
        return None;
    }
    Some(email.to_lowercase())
}

/// Lower-cased domain without a leading `@` / `*.` or trailing dot, or
/// `None` unless it is a syntactically valid hostname with at least two
/// labels (`example.com`).
pub fn normalize_domain(raw: &str) -> Option<String> {
    let d = raw.trim().to_lowercase();
    let d = d.trim_start_matches('@');
    let d = d.strip_prefix("*.").unwrap_or(d);
    let d = d.trim_end_matches('.');
    if d.is_empty() || d.len() > 253 {
        return None;
    }
    let labels: Vec<&str> = d.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    let label_ok = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    if !labels.iter().all(label_ok) {
        return None;
    }
    // The TLD is never all-numeric (rejects bare IPv4 addresses).
    if labels.last()?.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(d.to_string())
}

/// Normalize every value with `norm`, failing on the first invalid one, and
/// de-duplicate while keeping order.
fn normalize_all(
    values: &[String],
    norm: fn(&str) -> Option<String>,
    field: &str,
    what: &str,
) -> AppResult<Vec<String>> {
    if values.len() > MAX_BULK_ADD {
        return Err(AppError::validation(
            field,
            format!("At most {MAX_BULK_ADD} entries per request"),
        ));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for v in values.iter().filter(|v| !v.trim().is_empty()) {
        let n = norm(v)
            .ok_or_else(|| AppError::validation(field, format!("Invalid {what}: {}", v.trim())))?;
        if seen.insert(n.clone()) {
            out.push(n);
        }
    }
    if out.is_empty() {
        return Err(AppError::validation(
            field,
            format!("At least one {what} is required"),
        ));
    }
    Ok(out)
}

/// Values from a CSV upload: the column named `header` (case-insensitive)
/// when the first row is a header containing it, otherwise the first
/// column. Rows whose value fails `norm` (including a header row) are
/// skipped. Returns the de-duplicated values and the number skipped.
pub fn parse_csv(
    bytes: &[u8],
    header: &str,
    norm: fn(&str) -> Option<String>,
) -> (Vec<String>, usize) {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(bytes);
    let mut col = 0usize;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut skipped = 0usize;
    for (i, record) in rdr.records().enumerate() {
        let Ok(record) = record else {
            skipped += 1;
            continue;
        };
        if i == 0
            && let Some(pos) = record.iter().position(|f| {
                f.trim_start_matches('\u{feff}')
                    .eq_ignore_ascii_case(header)
            })
        {
            col = pos;
            continue;
        }
        match record
            .get(col)
            .map(|v| v.trim_start_matches('\u{feff}'))
            .and_then(norm)
        {
            Some(v) if seen.insert(v.clone()) => out.push(v),
            Some(_) => {}
            None => skipped += 1,
        }
    }
    (out, skipped)
}

fn csv_bytes(header: [&str; 3], rows: impl Iterator<Item = [String; 3]>) -> AppResult<Vec<u8>> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(header)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    for r in rows {
        w.write_record(&r)
            .map_err(|e| AppError::Internal(e.to_string()))?;
    }
    w.into_inner()
        .map_err(|e| AppError::Internal(e.to_string()))
}

fn date(ts: Option<i64>) -> String {
    ts.and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

async fn require_brand<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    scope: Scope,
) -> AppResult<()> {
    actor.require(scope)?;
    authz::brand(db, actor, brand_id).await?;
    Ok(())
}

// ── Suppression list ─────────────────────────────────────────────────────────

pub async fn list_suppressions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<suppression_list::Model>> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityRead).await?;
    let mut select = suppression_list::Entity::find()
        .filter(suppression_list::Column::App.eq(brand_id))
        .order_by_desc(suppression_list::Column::Id);
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        select = select.filter(contains_ci(
            (suppression_list::Entity, suppression_list::Column::Email),
            q,
        ));
    }
    pagination::fetch(db, select, page).await
}

async fn insert_suppressions<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    emails: Vec<String>,
) -> AppResult<u64> {
    let now = chrono::Utc::now().timestamp();
    let mut inserted = 0u64;
    for chunk in emails.chunks(CHUNK) {
        let existing: HashSet<String> = suppression_list::Entity::find()
            .select_only()
            .column(suppression_list::Column::Email)
            .filter(suppression_list::Column::App.eq(brand_id))
            .filter(suppression_list::Column::Email.is_in(chunk.iter().cloned()))
            .into_tuple::<Option<String>>()
            .all(db)
            .await?
            .into_iter()
            .flatten()
            .collect();
        let new: Vec<_> = chunk
            .iter()
            .filter(|e| !existing.contains(*e))
            .map(|e| suppression_list::ActiveModel {
                app: Set(Some(brand_id)),
                email: Set(Some(e.clone())),
                timestamp: Set(Some(now)),
                block_attempts: Set(Some(0)),
                ..Default::default()
            })
            .collect();
        if new.is_empty() {
            continue;
        }
        inserted += new.len() as u64;
        suppression_list::Entity::insert_many(new)
            .exec_without_returning(db)
            .await?;
    }
    Ok(inserted)
}

/// Add emails to the suppression list. Fails with `VALIDATION` (field
/// `emails`) on the first invalid address; existing entries are skipped.
/// Returns the number of new entries.
pub async fn add_suppressions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    emails: &[String],
) -> AppResult<u64> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityWrite).await?;
    let emails = normalize_all(emails, normalize_email, "emails", "email address")?;
    insert_suppressions(db, brand_id, emails).await
}

/// Import a CSV of emails (an `email` column, or the first column). Invalid
/// rows are skipped. Returns the number of new entries.
pub async fn import_suppressions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    csv: &[u8],
) -> AppResult<u64> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityWrite).await?;
    let (emails, skipped) = parse_csv(csv, "email", normalize_email);
    tracing::debug!(brand_id, skipped, "suppression import");
    insert_suppressions(db, brand_id, emails).await
}

pub async fn delete_suppression<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<()> {
    actor.require(Scope::DeliverabilityWrite)?;
    authz::suppression(db, actor, id).await?;
    suppression_list::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

/// Remove every suppression entry of the brand; returns the count removed.
pub async fn clear_suppressions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
) -> AppResult<u64> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityWrite).await?;
    Ok(suppression_list::Entity::delete_many()
        .filter(suppression_list::Column::App.eq(brand_id))
        .exec(db)
        .await?
        .rows_affected)
}

/// CSV export (`email,added,block_attempts`).
pub async fn export_suppressions_csv<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
) -> AppResult<Vec<u8>> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityRead).await?;
    let rows = suppression_list::Entity::find()
        .filter(suppression_list::Column::App.eq(brand_id))
        .order_by_asc(suppression_list::Column::Id)
        .all(db)
        .await?;
    csv_bytes(
        ["email", "added", "block_attempts"],
        rows.into_iter().map(|r| {
            [
                r.email.unwrap_or_default(),
                date(r.timestamp),
                r.block_attempts.unwrap_or(0).to_string(),
            ]
        }),
    )
}

// ── Blocked domains ──────────────────────────────────────────────────────────

pub async fn list_blocked_domains<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<blocked_domains::Model>> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityRead).await?;
    let mut select = blocked_domains::Entity::find()
        .filter(blocked_domains::Column::App.eq(brand_id))
        .order_by_desc(blocked_domains::Column::Id);
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        select = select.filter(contains_ci(
            (blocked_domains::Entity, blocked_domains::Column::Domain),
            q,
        ));
    }
    pagination::fetch(db, select, page).await
}

async fn insert_blocked_domains<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    domains: Vec<String>,
) -> AppResult<u64> {
    let now = chrono::Utc::now().timestamp();
    let mut inserted = 0u64;
    for chunk in domains.chunks(CHUNK) {
        let existing: HashSet<String> = blocked_domains::Entity::find()
            .select_only()
            .column(blocked_domains::Column::Domain)
            .filter(blocked_domains::Column::App.eq(brand_id))
            .filter(blocked_domains::Column::Domain.is_in(chunk.iter().cloned()))
            .into_tuple::<Option<String>>()
            .all(db)
            .await?
            .into_iter()
            .flatten()
            .collect();
        let new: Vec<_> = chunk
            .iter()
            .filter(|d| !existing.contains(*d))
            .map(|d| blocked_domains::ActiveModel {
                app: Set(Some(brand_id)),
                domain: Set(Some(d.clone())),
                timestamp: Set(Some(now)),
                block_attempts: Set(Some(0)),
                ..Default::default()
            })
            .collect();
        if new.is_empty() {
            continue;
        }
        inserted += new.len() as u64;
        blocked_domains::Entity::insert_many(new)
            .exec_without_returning(db)
            .await?;
    }
    Ok(inserted)
}

/// Block domains. Fails with `VALIDATION` (field `domains`) on the first
/// invalid domain; existing entries are skipped. Returns the count added.
pub async fn add_blocked_domains<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    domains: &[String],
) -> AppResult<u64> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityWrite).await?;
    let domains = normalize_all(domains, normalize_domain, "domains", "domain")?;
    insert_blocked_domains(db, brand_id, domains).await
}

/// Import a CSV of domains (a `domain` column, or the first column).
pub async fn import_blocked_domains<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    csv: &[u8],
) -> AppResult<u64> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityWrite).await?;
    let (domains, skipped) = parse_csv(csv, "domain", normalize_domain);
    tracing::debug!(brand_id, skipped, "blocked-domain import");
    insert_blocked_domains(db, brand_id, domains).await
}

pub async fn delete_blocked_domain<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<()> {
    actor.require(Scope::DeliverabilityWrite)?;
    authz::blocked_domain(db, actor, id).await?;
    blocked_domains::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

pub async fn clear_blocked_domains<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
) -> AppResult<u64> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityWrite).await?;
    Ok(blocked_domains::Entity::delete_many()
        .filter(blocked_domains::Column::App.eq(brand_id))
        .exec(db)
        .await?
        .rows_affected)
}

/// CSV export (`domain,added,block_attempts`).
pub async fn export_blocked_domains_csv<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
) -> AppResult<Vec<u8>> {
    require_brand(db, actor, brand_id, Scope::DeliverabilityRead).await?;
    let rows = blocked_domains::Entity::find()
        .filter(blocked_domains::Column::App.eq(brand_id))
        .order_by_asc(blocked_domains::Column::Id)
        .all(db)
        .await?;
    csv_bytes(
        ["domain", "added", "block_attempts"],
        rows.into_iter().map(|r| {
            [
                r.domain.unwrap_or_default(),
                date(r.timestamp),
                r.block_attempts.unwrap_or(0).to_string(),
            ]
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_normalization() {
        assert_eq!(
            normalize_email("  Foo.Bar@Example.COM ").as_deref(),
            Some("foo.bar@example.com")
        );
        assert_eq!(normalize_email("<a@b.co>").as_deref(), Some("a@b.co"));
        assert!(normalize_email("not-an-email").is_none());
        assert!(normalize_email("a@localhost").is_none());
        assert!(normalize_email("").is_none());
    }

    #[test]
    fn domain_normalization() {
        assert_eq!(
            normalize_domain(" @Spam.COM. ").as_deref(),
            Some("spam.com")
        );
        assert_eq!(normalize_domain("*.mail.ru").as_deref(), Some("mail.ru"));
        assert_eq!(
            normalize_domain("xn--bcher-kva.de").as_deref(),
            Some("xn--bcher-kva.de")
        );
        for bad in [
            "",
            "com",
            "exa mple.com",
            "-a.com",
            "a-.com",
            "a..com",
            "10.0.0.1",
            "a_b.com",
            "user@x.com",
        ] {
            assert!(normalize_domain(bad).is_none(), "{bad}");
        }
        assert!(normalize_domain(&format!("{}.com", "a".repeat(64))).is_none());
    }

    #[test]
    fn bulk_normalization_rejects_invalid_and_dedupes() {
        let ok = normalize_all(
            &[
                "A@x.com".into(),
                "a@x.com".into(),
                " ".into(),
                "b@x.com".into(),
            ],
            normalize_email,
            "emails",
            "email address",
        )
        .unwrap();
        assert_eq!(ok, vec!["a@x.com", "b@x.com"]);
        let err = normalize_all(&["nope".into()], normalize_email, "emails", "email address")
            .unwrap_err();
        assert!(matches!(err, AppError::Validation { ref field, .. } if field == "emails"));
        assert!(normalize_all(&[], normalize_email, "emails", "email address").is_err());
    }

    #[test]
    fn csv_with_header_column() {
        let csv =
            b"\xef\xbb\xbfname,Email\nAnn,ANN@x.com\nBob,bad\nCid,cid@x.com\nAnn2,ann@x.com\n";
        let (v, skipped) = parse_csv(csv, "email", normalize_email);
        assert_eq!(v, vec!["ann@x.com", "cid@x.com"]);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn csv_without_header_uses_first_column() {
        let csv = b"spam.com,2020\n@junk.org\nnot a domain\n";
        let (v, skipped) = parse_csv(csv, "domain", normalize_domain);
        assert_eq!(v, vec!["spam.com", "junk.org"]);
        assert_eq!(skipped, 1);
    }
}
