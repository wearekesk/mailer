//! Retire the Sendy engagement strings: backfill `tracking_events` from
//! `campaigns.opens`, `ares_emails.opens` (`"sid:country,…"`) and
//! `links.clicks` (`"sid,…"`), then drop the three columns.
//!
//! The strings carry no timestamps, so backfilled events are dated at the
//! campaign's send time (`campaigns.sent`; `ares_emails.created` for
//! autoresponder emails). Entries already present as human events (written
//! to both places since `tracking_events` existed) are skipped per
//! subscriber. Backfilled events are human (`is_bot = is_mpp = false`); the
//! country of an open comes from the string.
//!
//! It also adds the analytics columns of `tracking_events` when missing:
//! databases that ran `m20261206_000030` before those columns were folded
//! into it.

use std::collections::HashMap;

use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::{ConnectionTrait, QueryResult};

use crate::services::legacy_csv::{missing, parse_clicks, parse_opens};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[derive(DeriveIden, Clone, Copy)]
enum Campaigns {
    Table,
    Id,
    Sent,
    Opens,
}

#[derive(DeriveIden, Clone, Copy)]
enum AresEmails {
    Table,
    Id,
    Created,
    Opens,
}

#[derive(DeriveIden, Clone, Copy)]
enum Links {
    Table,
    Id,
    CampaignId,
    AresEmailsId,
    Clicks,
}

#[derive(DeriveIden, Clone, Copy)]
enum TrackingEvents {
    Table,
    Id,
    CampaignId,
    AresEmailId,
    SubscriberId,
    LinkId,
    Kind,
    CreatedAt,
    Device,
    Client,
    IsBot,
    IsMpp,
    Country,
    Region,
    City,
}

const KIND_OPEN: i16 = 1;
const KIND_CLICK: i16 = 2;
const BATCH: usize = 1000;
/// Source rows read per query (keyset pagination by id), so large installs
/// aren't loaded into memory at once.
const PAGE: u64 = 500;

/// A backfilled event.
struct Row {
    campaign_id: Option<i32>,
    ares_email_id: Option<i32>,
    subscriber_id: i32,
    link_id: Option<i32>,
    kind: i16,
    created_at: i64,
    country: Option<String>,
}

fn get<T: sea_orm_migration::sea_orm::TryGetable>(r: &QueryResult, col: &str) -> Result<T, DbErr> {
    r.try_get("", col)
}

async fn insert_rows<C: ConnectionTrait>(db: &C, rows: Vec<Row>) -> Result<(), DbErr> {
    use TrackingEvents as T;
    for chunk in rows.chunks(BATCH) {
        let mut q = Query::insert();
        q.into_table(T::Table).columns([
            T::CampaignId,
            T::AresEmailId,
            T::SubscriberId,
            T::LinkId,
            T::Kind,
            T::CreatedAt,
            T::IsBot,
            T::IsMpp,
            T::Country,
        ]);
        for r in chunk {
            q.values_panic([
                r.campaign_id.into(),
                r.ares_email_id.into(),
                r.subscriber_id.into(),
                r.link_id.into(),
                r.kind.into(),
                r.created_at.into(),
                false.into(),
                false.into(),
                r.country.clone().into(),
            ]);
        }
        db.execute(&q).await?;
    }
    Ok(())
}

/// Human events already stored per subscriber for one source/kind/link.
async fn existing<C: ConnectionTrait>(
    db: &C,
    source: (Option<i32>, Option<i32>),
    kind: i16,
    link: Option<i32>,
) -> Result<HashMap<i32, i64>, DbErr> {
    use TrackingEvents as T;
    let mut q = Query::select();
    q.column(T::SubscriberId)
        .expr_as(Expr::col(T::Id).count(), Alias::new("n"))
        .from(T::Table)
        .and_where(Expr::col(T::Kind).eq(kind))
        .and_where(Expr::col(T::IsBot).eq(false))
        .and_where(Expr::col(T::IsMpp).eq(false))
        .group_by_col(T::SubscriberId);
    match source {
        (Some(c), _) => q.and_where(Expr::col(T::CampaignId).eq(c)),
        (None, Some(a)) => q.and_where(Expr::col(T::AresEmailId).eq(a)),
        _ => return Ok(HashMap::new()),
    };
    if let Some(l) = link {
        q.and_where(Expr::col(T::LinkId).eq(l));
    }
    let mut out = HashMap::new();
    for r in db.query_all(&q).await? {
        out.insert(get::<i32>(&r, "subscriber_id")?, get::<i64>(&r, "n")?);
    }
    Ok(out)
}

/// The next page of `q` after id `after`, ordered by `id_col`.
async fn page<C: ConnectionTrait, I: IntoColumnRef + Clone>(
    db: &C,
    q: &SelectStatement,
    id_col: I,
    after: i32,
) -> Result<Vec<QueryResult>, DbErr> {
    let mut q = q.clone();
    q.and_where(Expr::col(id_col.clone()).gt(after))
        .order_by(id_col, Order::Asc)
        .limit(PAGE);
    db.query_all(&q).await
}

fn epoch(raw: Option<String>) -> i64 {
    raw.and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(0)
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Columns folded into m20261206_000030 after some databases ran it.
        {
            use TrackingEvents as T;
            manager
                .alter_table(
                    Table::alter()
                        .table(T::Table)
                        .add_column_if_not_exists(ColumnDef::new(T::Device).string_len(16).null())
                        .add_column_if_not_exists(ColumnDef::new(T::Client).string_len(64).null())
                        .add_column_if_not_exists(
                            ColumnDef::new(T::IsBot).boolean().not_null().default(false),
                        )
                        .add_column_if_not_exists(
                            ColumnDef::new(T::IsMpp).boolean().not_null().default(false),
                        )
                        .add_column_if_not_exists(ColumnDef::new(T::Country).string_len(2).null())
                        .add_column_if_not_exists(ColumnDef::new(T::Region).string_len(128).null())
                        .add_column_if_not_exists(ColumnDef::new(T::City).string_len(128).null())
                        .to_owned(),
                )
                .await?;
        }

        let db = manager.get_connection();
        // Send time per source, for dating events.
        let mut campaign_sent: HashMap<i32, i64> = HashMap::new();
        let mut ares_created: HashMap<i32, i64> = HashMap::new();

        if manager.has_column("campaigns", "opens").await? {
            let q = Query::select()
                .columns([Campaigns::Id, Campaigns::Sent, Campaigns::Opens])
                .from(Campaigns::Table)
                .to_owned();
            let mut after = i32::MIN;
            loop {
                let rows = page(db, &q, Campaigns::Id, after).await?;
                let Some(last) = rows.last() else { break };
                after = get(last, "id")?;
                for r in rows {
                    let id: i32 = get(&r, "id")?;
                    let sent = epoch(get(&r, "sent")?);
                    campaign_sent.insert(id, sent);
                    let opens: Option<String> = get(&r, "opens")?;
                    let entries = parse_opens(opens.as_deref().unwrap_or(""));
                    if entries.is_empty() {
                        continue;
                    }
                    let have = existing(db, (Some(id), None), KIND_OPEN, None).await?;
                    let rows = missing(&entries, |e| e.0, &have)
                        .into_iter()
                        .map(|(sid, country)| Row {
                            campaign_id: Some(id),
                            ares_email_id: None,
                            subscriber_id: sid,
                            link_id: None,
                            kind: KIND_OPEN,
                            created_at: sent,
                            country,
                        })
                        .collect();
                    insert_rows(db, rows).await?;
                }
            }
        }

        if manager.has_column("ares_emails", "opens").await? {
            let q = Query::select()
                .columns([AresEmails::Id, AresEmails::Created, AresEmails::Opens])
                .from(AresEmails::Table)
                .to_owned();
            let mut after = i32::MIN;
            loop {
                let rows = page(db, &q, AresEmails::Id, after).await?;
                let Some(last) = rows.last() else { break };
                after = get(last, "id")?;
                for r in rows {
                    let id: i32 = get(&r, "id")?;
                    let created: i64 = get::<Option<i64>>(&r, "created")?.unwrap_or(0);
                    ares_created.insert(id, created);
                    let opens: Option<String> = get(&r, "opens")?;
                    let entries = parse_opens(opens.as_deref().unwrap_or(""));
                    if entries.is_empty() {
                        continue;
                    }
                    let have = existing(db, (None, Some(id)), KIND_OPEN, None).await?;
                    let rows = missing(&entries, |e| e.0, &have)
                        .into_iter()
                        .map(|(sid, country)| Row {
                            campaign_id: None,
                            ares_email_id: Some(id),
                            subscriber_id: sid,
                            link_id: None,
                            kind: KIND_OPEN,
                            created_at: created,
                            country,
                        })
                        .collect();
                    insert_rows(db, rows).await?;
                }
            }
        }

        if manager.has_column("links", "clicks").await? {
            let q = Query::select()
                .columns([
                    Links::Id,
                    Links::CampaignId,
                    Links::AresEmailsId,
                    Links::Clicks,
                ])
                .from(Links::Table)
                .to_owned();
            let mut after = i32::MIN;
            loop {
                let rows = page(db, &q, Links::Id, after).await?;
                let Some(last) = rows.last() else { break };
                after = get(last, "id")?;
                for r in rows {
                    let id: i32 = get(&r, "id")?;
                    let campaign_id: Option<i32> = get(&r, "campaign_id")?;
                    let ares_email_id: Option<i32> = get(&r, "ares_emails_id")?;
                    let clicks: Option<String> = get(&r, "clicks")?;
                    let entries = parse_clicks(clicks.as_deref().unwrap_or(""));
                    if entries.is_empty() {
                        continue;
                    }
                    // Autoresponder links carry the email id; campaign ids are
                    // left unset for them (as the tracker records them).
                    let source = match ares_email_id {
                        Some(a) => (None, Some(a)),
                        None => (campaign_id, None),
                    };
                    let created_at = match source {
                        (None, Some(a)) => ares_created.get(&a).copied().unwrap_or(0),
                        (Some(c), _) => campaign_sent.get(&c).copied().unwrap_or(0),
                        _ => 0,
                    };
                    let have = existing(db, source, KIND_CLICK, Some(id)).await?;
                    let rows = missing(&entries, |s| *s, &have)
                        .into_iter()
                        .map(|sid| Row {
                            campaign_id: source.0,
                            ares_email_id: source.1,
                            subscriber_id: sid,
                            link_id: Some(id),
                            kind: KIND_CLICK,
                            created_at,
                            country: None,
                        })
                        .collect();
                    insert_rows(db, rows).await?;
                }
            }
        }

        for (table, col) in [
            (Campaigns::Table.into_iden(), Campaigns::Opens.into_iden()),
            (AresEmails::Table.into_iden(), AresEmails::Opens.into_iden()),
            (Links::Table.into_iden(), Links::Clicks.into_iden()),
        ] {
            if manager
                .has_column(table.to_string(), col.to_string())
                .await?
            {
                manager
                    .alter_table(Table::alter().table(table).drop_column(col).to_owned())
                    .await?;
            }
        }
        Ok(())
    }

    /// Restores the (empty) columns; the strings themselves aren't rebuilt.
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Campaigns::Table)
                    .add_column_if_not_exists(ColumnDef::new(Campaigns::Opens).text().null())
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(AresEmails::Table)
                    .add_column_if_not_exists(ColumnDef::new(AresEmails::Opens).text().null())
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(Links::Table)
                    .add_column_if_not_exists(ColumnDef::new(Links::Clicks).text().null())
                    .to_owned(),
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations::Migrator;
    use sea_orm_migration::MigratorTrait;

    /// Backfill over more than one page of campaigns and links. Needs an
    /// EMPTY database in `MAILER_TEST_EMPTY_LEGACY_DATABASE_URL`; skipped
    /// otherwise.
    #[tokio::test]
    async fn db_backfill_pages_through_every_row() {
        let Ok(url) = std::env::var("MAILER_TEST_EMPTY_LEGACY_DATABASE_URL") else {
            eprintln!("MAILER_TEST_EMPTY_LEGACY_DATABASE_URL unset; skipping");
            return;
        };
        let db = sea_orm_migration::sea_orm::Database::connect(&url)
            .await
            .unwrap();
        let before = Migrator::migrations()
            .iter()
            .position(|m| m.name() == "m20261208_000060_retire_legacy_csv")
            .unwrap() as u32;
        Migrator::up(&db, Some(before)).await.unwrap();

        let n = PAGE as i32 * 2 + 7;
        for chunk in (1..=n).collect::<Vec<_>>().chunks(200) {
            let mut q = Query::insert();
            q.into_table(Campaigns::Table).columns([
                Campaigns::Id,
                Campaigns::Sent,
                Campaigns::Opens,
            ]);
            for id in chunk {
                q.values_panic([
                    (*id).into(),
                    "1700000000".into(),
                    format!("{id}:US,{}:DE", id + 100_000).into(),
                ]);
            }
            db.execute(&q).await.unwrap();
            let mut q = Query::insert();
            q.into_table(Links::Table)
                .columns([Links::Id, Links::CampaignId, Links::Clicks]);
            for id in chunk {
                q.values_panic([(*id).into(), (*id).into(), format!("{id}").into()]);
            }
            db.execute(&q).await.unwrap();
        }

        Migrator::up(&db, None).await.unwrap();

        let count = |kind: i16| {
            Query::select()
                .expr_as(Expr::col(TrackingEvents::Id).count(), Alias::new("n"))
                .from(TrackingEvents::Table)
                .and_where(Expr::col(TrackingEvents::Kind).eq(kind))
                .to_owned()
        };
        let opens: i64 = get(
            &db.query_one(&count(KIND_OPEN)).await.unwrap().unwrap(),
            "n",
        )
        .unwrap();
        let clicks: i64 = get(
            &db.query_one(&count(KIND_CLICK)).await.unwrap().unwrap(),
            "n",
        )
        .unwrap();
        assert_eq!(opens, 2 * n as i64);
        assert_eq!(clicks, n as i64);
        assert!(!manager_has_opens(&db).await);
    }

    async fn manager_has_opens(db: &sea_orm_migration::sea_orm::DatabaseConnection) -> bool {
        SchemaManager::new(db)
            .has_column("campaigns", "opens")
            .await
            .unwrap()
    }
}
