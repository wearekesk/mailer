//! Version history of email content, backing the editor's `versionHistory`
//! provider (list / get / create / restore; the contract has no delete).
//!
//! Recording rules (the editor never records a version itself):
//! - every content save of a campaign, template or autoresponder email
//!   calls [`record`] with [`VersionMode::Auto`] in the save's transaction:
//!   unchanged content records nothing; within [`AUTO_WINDOW_SECS`] of the
//!   latest *automatic* version that version is updated in place; otherwise
//!   a new automatic version is added;
//! - an explicit checkpoint ([`create`]) and a [`restore`] always add one;
//! - at most [`MAX_VERSIONS`] are kept per owner, oldest pruned first.
//!
//! Access goes through the owner: `campaigns:*` scopes / `templates:*` scopes
//! / `lists:*` scopes plus `services::authz`; anything else is NOT_FOUND.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait,
};
use serde_json::Value as Json;

use crate::auth::{Actor, Scope};
use crate::database::entities::email_format::EmailFormat;
use crate::database::entities::{content_versions as cv, login};
use crate::services::pagination::{self, Page, PageRequest};
use crate::services::{authz, autoresponders, campaigns, templates};
use crate::utils::errors::{AppError, AppResult};

/// Versions kept per owner.
pub const MAX_VERSIONS: usize = 50;
/// Automatic versions closer together than this are merged.
pub const AUTO_WINDOW_SECS: i64 = 300;
const MAX_LABEL: usize = 200;

/// What a version belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerKind {
    Campaign,
    Template,
    AresEmail,
}

impl OwnerKind {
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Campaign => "campaign",
            Self::Template => "template",
            Self::AresEmail => "ares_email",
        }
    }

    pub fn from_db(v: &str) -> Option<Self> {
        match v {
            "campaign" => Some(Self::Campaign),
            "template" => Some(Self::Template),
            "ares_email" => Some(Self::AresEmail),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    pub kind: OwnerKind,
    pub id: i32,
}

impl Owner {
    pub fn campaign(id: i32) -> Self {
        Self {
            kind: OwnerKind::Campaign,
            id,
        }
    }
    pub fn template(id: i32) -> Self {
        Self {
            kind: OwnerKind::Template,
            id,
        }
    }
    pub fn ares_email(id: i32) -> Self {
        Self {
            kind: OwnerKind::AresEmail,
            id,
        }
    }
}

/// The stored content of an owner at one point in time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub template_json: Option<Json>,
    pub html: Option<String>,
    pub plain_text: Option<String>,
    /// Campaign subject / autoresponder email subject; informational (a
    /// restore writes back the body only).
    pub subject: Option<String>,
    pub format: EmailFormat,
}

impl Snapshot {
    fn same_content(&self, v: &cv::Model) -> bool {
        self.template_json == v.template_json
            && self.html == v.html
            && self.plain_text == v.plain_text
            && self.subject == v.subject
            && self.format == v.body_format.unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionMode {
    /// Recorded by a content save (throttled, deduplicated).
    Auto,
    /// Asked for (checkpoint or restore): always a new version.
    Explicit { label: Option<String> },
}

/// What [`record`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// Content unchanged since the latest version.
    Skip,
    /// Overwrite this automatic version (same throttle window).
    Update(i32),
    Insert,
}

/// Decide how to record `snap` given the owner's latest version.
pub fn plan(latest: Option<&cv::Model>, snap: &Snapshot, now: i64, mode: &VersionMode) -> Plan {
    match (mode, latest) {
        (VersionMode::Explicit { .. }, _) | (VersionMode::Auto, None) => Plan::Insert,
        (VersionMode::Auto, Some(v)) if snap.same_content(v) => Plan::Skip,
        (VersionMode::Auto, Some(v)) if v.is_automatic && now - v.created_at < AUTO_WINDOW_SECS => {
            Plan::Update(v.id)
        }
        (VersionMode::Auto, Some(_)) => Plan::Insert,
    }
}

/// Ids to delete from `newest_first` so that [`MAX_VERSIONS`] remain.
pub fn prune_ids(newest_first: &[i32]) -> &[i32] {
    newest_first.get(MAX_VERSIONS..).unwrap_or(&[])
}

/// Record `snap` for `owner` (call inside the content save's transaction).
/// Returns the version now holding the content.
pub(crate) async fn record<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    owner: Owner,
    brand_id: i32,
    snap: Snapshot,
    mode: VersionMode,
) -> AppResult<cv::Model> {
    let now = chrono::Utc::now().timestamp();
    let latest = owner_query(owner)
        .order_by_desc(cv::Column::CreatedAt)
        .order_by_desc(cv::Column::Id)
        .one(db)
        .await?;
    let created_by = (actor.user_id > 0).then_some(actor.user_id);
    let row = match plan(latest.as_ref(), &snap, now, &mode) {
        Plan::Skip => return Ok(latest.expect("skip implies a latest version")),
        Plan::Update(_) => {
            let mut a: cv::ActiveModel = latest.expect("update implies a latest version").into();
            a.template_json = Set(snap.template_json);
            a.html = Set(snap.html);
            a.plain_text = Set(snap.plain_text);
            a.subject = Set(snap.subject);
            a.body_format = Set(Some(snap.format));
            a.created_by = Set(created_by);
            a.update(db).await?
        }
        Plan::Insert => {
            let (automatic, label) = match mode {
                VersionMode::Auto => (true, None),
                VersionMode::Explicit { label } => (false, label),
            };
            cv::ActiveModel {
                owner_kind: Set(owner.kind.as_db().into()),
                owner_id: Set(owner.id),
                brand_id: Set(brand_id),
                created_at: Set(now),
                created_by: Set(created_by),
                is_automatic: Set(automatic),
                label: Set(label),
                template_json: Set(snap.template_json),
                html: Set(snap.html),
                plain_text: Set(snap.plain_text),
                subject: Set(snap.subject),
                body_format: Set(Some(snap.format)),
                ..Default::default()
            }
            .insert(db)
            .await?
        }
    };
    prune(db, owner).await?;
    Ok(row)
}

async fn prune<C: ConnectionTrait>(db: &C, owner: Owner) -> AppResult<()> {
    let ids: Vec<i32> = owner_query(owner)
        .select_only()
        .column(cv::Column::Id)
        .order_by_desc(cv::Column::CreatedAt)
        .order_by_desc(cv::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    let old = prune_ids(&ids);
    if !old.is_empty() {
        cv::Entity::delete_many()
            .filter(cv::Column::Id.is_in(old.iter().copied()))
            .exec(db)
            .await?;
    }
    Ok(())
}

fn owner_query(owner: Owner) -> sea_orm::Select<cv::Entity> {
    cv::Entity::find()
        .filter(cv::Column::OwnerKind.eq(owner.kind.as_db()))
        .filter(cv::Column::OwnerId.eq(owner.id))
}

/// Delete every version of `owner` (when the owner itself is deleted).
pub(crate) async fn delete_for<C: ConnectionTrait>(db: &C, owner: Owner) -> AppResult<()> {
    cv::Entity::delete_many()
        .filter(cv::Column::OwnerKind.eq(owner.kind.as_db()))
        .filter(cv::Column::OwnerId.eq(owner.id))
        .exec(db)
        .await?;
    Ok(())
}

// ── Authorized operations ───────────────────────────────────────────────────

/// A version with its author's display name.
#[derive(Debug, Clone)]
pub struct VersionView {
    pub version: cv::Model,
    pub author_name: Option<String>,
}

impl VersionView {
    pub fn owner_kind(&self) -> OwnerKind {
        OwnerKind::from_db(&self.version.owner_kind).unwrap_or(OwnerKind::Template)
    }
}

/// Authorize `owner` for `actor` and load its current content and brand.
async fn current<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    owner: Owner,
    write: bool,
) -> AppResult<(i32, Snapshot)> {
    let pick = |r: Scope, w: Scope| if write { w } else { r };
    match owner.kind {
        OwnerKind::Campaign => {
            actor.require(pick(Scope::CampaignsRead, Scope::CampaignsWrite))?;
            let c = authz::campaign(db, actor, owner.id).await?;
            Ok((
                c.app.unwrap_or_default(),
                Snapshot {
                    template_json: c.template_json,
                    html: c.html_text,
                    plain_text: c.plain_text,
                    subject: c.subject,
                    format: c.body_format,
                },
            ))
        }
        OwnerKind::Template => {
            actor.require(pick(Scope::TemplatesRead, Scope::TemplatesWrite))?;
            let t = authz::template(db, actor, owner.id).await?;
            Ok((
                t.app.unwrap_or_default(),
                Snapshot {
                    template_json: t.template_json,
                    html: t.html_text,
                    plain_text: t.plain_text,
                    subject: None,
                    format: t.body_format,
                },
            ))
        }
        OwnerKind::AresEmail => {
            actor.require(pick(Scope::AutorespondersRead, Scope::AutorespondersWrite))?;
            let (e, _, list) = authz::autoresponder_email(db, actor, owner.id).await?;
            Ok((
                list.app.unwrap_or_default(),
                Snapshot {
                    template_json: e.template_json,
                    html: e.html_text,
                    plain_text: e.plain_text,
                    subject: e.title,
                    format: e.body_format,
                },
            ))
        }
    }
}

async fn with_authors<C: ConnectionTrait>(
    db: &C,
    rows: Vec<cv::Model>,
) -> AppResult<Vec<VersionView>> {
    let ids: Vec<i32> = rows.iter().filter_map(|r| r.created_by).collect();
    let names: std::collections::HashMap<i32, String> = if ids.is_empty() {
        Default::default()
    } else {
        login::Entity::find()
            .filter(login::Column::Id.is_in(ids))
            .all(db)
            .await?
            .into_iter()
            .map(|u| {
                let name = u
                    .name
                    .filter(|n| !n.trim().is_empty())
                    .or(u.username)
                    .unwrap_or_default();
                (u.id, name)
            })
            .collect()
    };
    Ok(rows
        .into_iter()
        .map(|v| VersionView {
            author_name: v.created_by.and_then(|id| names.get(&id).cloned()),
            version: v,
        })
        .collect())
}

/// An owner's versions, newest first.
pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    owner: Owner,
    page: PageRequest,
) -> AppResult<Page<VersionView>> {
    current(db, actor, owner, false).await?;
    let select = owner_query(owner)
        .order_by_desc(cv::Column::CreatedAt)
        .order_by_desc(cv::Column::Id);
    let page = pagination::fetch(db, select, page).await?;
    Ok(Page {
        items: with_authors(db, page.items).await?,
        total: page.total,
        offset: page.offset,
    })
}

/// Load a version the caller may read (through its owner).
async fn load<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<(cv::Model, Owner)> {
    let row = cv::Entity::find_by_id(id)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found("content version"))?;
    let kind = OwnerKind::from_db(&row.owner_kind)
        .ok_or_else(|| AppError::not_found("content version"))?;
    let owner = Owner {
        kind,
        id: row.owner_id,
    };
    match current(db, actor, owner, false).await {
        Ok((brand, _)) if brand == row.brand_id => Ok((row, owner)),
        Ok(_) | Err(AppError::NotFound(_)) => Err(AppError::not_found("content version")),
        Err(e) => Err(e),
    }
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<VersionView> {
    let (row, _) = load(db, actor, id).await?;
    Ok(with_authors(db, vec![row]).await?.remove(0))
}

fn clean_label(label: Option<String>) -> AppResult<Option<String>> {
    match label
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
    {
        Some(l) if l.chars().count() > MAX_LABEL => Err(AppError::validation(
            "label",
            format!("Must be at most {MAX_LABEL} characters"),
        )),
        other => Ok(other),
    }
}

/// Explicit checkpoint of the owner's current (saved) content.
pub async fn create(
    db: &DatabaseConnection,
    actor: &Actor,
    owner: Owner,
    label: Option<String>,
) -> AppResult<VersionView> {
    let label = clean_label(label)?;
    let txn = db.begin().await?;
    let (brand, snap) = current(&txn, actor, owner, true).await?;
    let row = record(
        &txn,
        actor,
        owner,
        brand,
        snap,
        VersionMode::Explicit { label },
    )
    .await?;
    txn.commit().await?;
    Ok(with_authors(db, vec![row]).await?.remove(0))
}

/// Write a version back as the owner's current content (append-only: a new
/// version is recorded). Returns that new version.
pub async fn restore(db: &DatabaseConnection, actor: &Actor, id: i32) -> AppResult<VersionView> {
    let (row, owner) = load(db, actor, id).await?;
    let when = chrono::DateTime::from_timestamp(row.created_at, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_default();
    let mode = VersionMode::Explicit {
        label: Some(format!("Restored from {when}")),
    };
    let html = row.html.clone().unwrap_or_default();
    let content = campaigns::EmailContent {
        template_json: row.template_json.clone(),
        html: html.clone(),
        plain_text: row.plain_text.clone(),
        format: row.body_format.unwrap_or_default(),
    };
    let version = match owner.kind {
        OwnerKind::Campaign => Some(
            campaigns::update_content_with(db, actor, owner.id, content, mode)
                .await?
                .1,
        ),
        OwnerKind::Template => {
            templates::update_with(
                db,
                actor,
                owner.id,
                templates::TemplatePatch {
                    html_text: Some(html),
                    plain_text: row.plain_text.clone(),
                    template_json: row.template_json.clone(),
                    format: Some(row.body_format.unwrap_or_default()),
                    ..Default::default()
                },
                mode,
            )
            .await?
            .1
        }
        OwnerKind::AresEmail => Some(
            autoresponders::update_email_content_with(db, actor, owner.id, content, mode)
                .await?
                .1,
        ),
    };
    let version =
        version.ok_or_else(|| AppError::Internal("restore recorded no version".into()))?;
    Ok(with_authors(db, vec![version]).await?.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(id: i32, created_at: i64, automatic: bool, html: &str) -> cv::Model {
        cv::Model {
            id,
            owner_kind: "template".into(),
            owner_id: 1,
            brand_id: 1,
            created_at,
            created_by: None,
            is_automatic: automatic,
            label: None,
            template_json: None,
            html: Some(html.into()),
            plain_text: None,
            subject: None,
            body_format: None,
        }
    }

    fn snap(html: &str) -> Snapshot {
        Snapshot {
            html: Some(html.into()),
            ..Default::default()
        }
    }

    #[test]
    fn throttling() {
        let now = 10_000;
        let auto = VersionMode::Auto;
        assert_eq!(plan(None, &snap("a"), now, &auto), Plan::Insert);
        // Unchanged content: nothing recorded.
        let v = version(1, now - 10, true, "a");
        assert_eq!(plan(Some(&v), &snap("a"), now, &auto), Plan::Skip);
        // Changed within the window: update the automatic version in place.
        assert_eq!(plan(Some(&v), &snap("b"), now, &auto), Plan::Update(1));
        assert_eq!(
            plan(
                Some(&version(1, now - 299, true, "a")),
                &snap("b"),
                now,
                &auto
            ),
            Plan::Update(1)
        );
        // Window over: new version.
        assert_eq!(
            plan(
                Some(&version(1, now - 300, true, "a")),
                &snap("b"),
                now,
                &auto
            ),
            Plan::Insert
        );
        // Never overwrite an explicit checkpoint.
        assert_eq!(
            plan(
                Some(&version(1, now - 10, false, "a")),
                &snap("b"),
                now,
                &auto
            ),
            Plan::Insert
        );
        // Explicit saves always add, even when unchanged.
        let explicit = VersionMode::Explicit { label: None };
        assert_eq!(plan(Some(&v), &snap("a"), now, &explicit), Plan::Insert);
    }

    #[test]
    fn pruning() {
        let ids: Vec<i32> = (1..=53).rev().collect(); // newest first
        assert_eq!(prune_ids(&ids), &[3, 2, 1]);
        assert!(prune_ids(&ids[..50]).is_empty());
        assert!(prune_ids(&[]).is_empty());
    }

    #[test]
    fn owner_kinds_round_trip() {
        for k in [
            OwnerKind::Campaign,
            OwnerKind::Template,
            OwnerKind::AresEmail,
        ] {
            assert_eq!(OwnerKind::from_db(k.as_db()), Some(k));
        }
        assert_eq!(OwnerKind::from_db("list"), None);
    }

    /// End-to-end against Postgres: set `MAILER_TEST_DATABASE_URL` to an
    /// empty database (migrations are applied). Skipped otherwise.
    #[tokio::test]
    async fn db_throttle_prune_restore_and_ownership() {
        use crate::auth::{ActorKind, BrandScope, ScopeSet};
        use crate::database::entities::{apps, template};
        use crate::services::templates::{self as tpl, TemplateInput, TemplatePatch};

        let Some(db) = crate::database::test_db().await else {
            return;
        };

        let user = |n: &str| login::ActiveModel {
            name: Set(Some(n.into())),
            username: Set(Some(format!(
                "{n}-{}@example.com",
                chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
            ))),
            ..Default::default()
        };
        let alice = user("Alice").insert(&db).await.unwrap();
        let mallory = user("Mallory").insert(&db).await.unwrap();
        let actor_of = |id: i32| Actor {
            user_id: id,
            owner_id: id,
            kind: ActorKind::ApiKey,
            scope: BrandScope::Owned,
            scopes: ScopeSet::all(),
            account_owner: true,
        };
        let (a, m) = (actor_of(alice.id), actor_of(mallory.id));
        let brand = apps::ActiveModel {
            user_id: Set(Some(alice.id)),
            app_name: Set(Some("Acme".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();

        let t = tpl::create(
            &db,
            &a,
            brand.id,
            TemplateInput {
                name: "T".into(),
                html_text: Some("<p>v1</p>".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let owner = Owner::template(t.id);
        let count = || async {
            list(&db, &a, owner, PageRequest::all())
                .await
                .unwrap()
                .items
        };
        assert_eq!(count().await.len(), 1);

        let save = |html: &'static str| {
            tpl::update(
                &db,
                &a,
                t.id,
                TemplatePatch {
                    html_text: Some(html.into()),
                    ..Default::default()
                },
            )
        };
        // Unchanged: nothing recorded. Changed within 5 min: updated in place.
        save("<p>v1</p>").await.unwrap();
        save("<p>v2</p>").await.unwrap();
        let vs = count().await;
        assert_eq!(vs.len(), 1);
        assert_eq!(vs[0].version.html.as_deref(), Some("<p>v2</p>"));
        assert_eq!(vs[0].author_name.as_deref(), Some("Alice"));

        // Window over → a new automatic version.
        let mut old: cv::ActiveModel = vs[0].version.clone().into();
        old.created_at = Set(vs[0].version.created_at - AUTO_WINDOW_SECS);
        old.update(&db).await.unwrap();
        save("<p>v3</p>").await.unwrap();
        let vs = count().await;
        assert_eq!(vs.len(), 2);
        assert_eq!(vs[0].version.html.as_deref(), Some("<p>v3</p>"));
        let v2 = vs[1].version.id;

        // Restore v2: current content changes, a new explicit version is added.
        let restored = restore(&db, &a, v2).await.unwrap();
        assert!(!restored.version.is_automatic);
        assert!(
            restored
                .version
                .label
                .as_deref()
                .unwrap()
                .starts_with("Restored from")
        );
        let cur = template::Entity::find_by_id(t.id)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(cur.html_text.as_deref(), Some("<p>v2</p>"));
        assert_eq!(count().await.len(), 3);

        // Explicit checkpoints always add; pruning keeps the newest 50.
        for i in 0..55 {
            create(&db, &a, owner, Some(format!("cp {i}")))
                .await
                .unwrap();
        }
        let vs = count().await;
        assert_eq!(vs.len(), MAX_VERSIONS);
        assert_eq!(vs[0].version.label.as_deref(), Some("cp 54"));
        assert!(vs.iter().all(|v| v.version.id != v2));

        // Another account sees nothing.
        let id = vs[0].version.id;
        assert!(matches!(get(&db, &m, id).await, Err(AppError::NotFound(_))));
        assert!(matches!(
            restore(&db, &m, id).await,
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            list(&db, &m, owner, PageRequest::all()).await,
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            create(&db, &m, owner, None).await,
            Err(AppError::NotFound(_))
        ));
        assert!(get(&db, &a, id).await.is_ok());

        // Deleting the owner removes its history.
        tpl::delete(&db, &a, t.id).await.unwrap();
        assert!(matches!(get(&db, &a, id).await, Err(AppError::NotFound(_))));
        assert_eq!(owner_query(owner).all(&db).await.unwrap().len(), 0);
    }

    #[test]
    fn labels() {
        assert_eq!(clean_label(Some("  ".into())).unwrap(), None);
        assert_eq!(clean_label(Some(" v1 ".into())).unwrap(), Some("v1".into()));
        assert!(clean_label(Some("x".repeat(201))).is_err());
    }
}
