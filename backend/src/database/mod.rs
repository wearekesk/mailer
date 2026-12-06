pub mod entities;
pub mod migrations;

/// Test database from `MAILER_TEST_DATABASE_URL`, migrated once per test
/// process (tests run in parallel; concurrent first migrations would race).
/// `None` (test skipped) when the variable is unset.
#[cfg(test)]
pub async fn test_db() -> Option<sea_orm::DatabaseConnection> {
    use sea_orm_migration::MigratorTrait;
    static MIGRATED: tokio::sync::Mutex<bool> = tokio::sync::Mutex::const_new(false);
    let Ok(url) = std::env::var("MAILER_TEST_DATABASE_URL") else {
        eprintln!("MAILER_TEST_DATABASE_URL unset; skipping");
        return None;
    };
    let db = sea_orm::Database::connect(&url).await.unwrap();
    let mut migrated = MIGRATED.lock().await;
    if !*migrated {
        migrations::Migrator::up(&db, None).await.unwrap();
        *migrated = true;
    }
    Some(db)
}
