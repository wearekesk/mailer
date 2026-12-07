//! Automated database seeding on application startup.
//!
//! Creates the initial admin login row (from `MAILER_ADMIN_EMAIL` /
//! `MAILER_ADMIN_PASSWORD` or fallback `SENDY_ADMIN_EMAIL`). No brands or
//! lists are created: a fresh install starts empty.
//!
//! Runs only on a fresh install: when the `login` table has no account
//! owner (a row with `tied_to IS NULL`) at all. Once an owner exists the
//! seed does nothing, so renaming the admin or changing its email is never
//! undone on restart.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter,
};

use crate::database::entities::login;
use crate::services::auth;

/// Checks and seeds the database with the default admin user.
pub async fn seed_if_needed(db: &DatabaseConnection) -> anyhow::Result<()> {
    let email = std::env::var("MAILER_ADMIN_EMAIL")
        .or_else(|_| std::env::var("SENDY_ADMIN_EMAIL"))
        .unwrap_or_else(|_| "admin@mailer.local".into());
    let configured = std::env::var("MAILER_ADMIN_PASSWORD")
        .or_else(|_| std::env::var("SENDY_ADMIN_PASSWORD"))
        .ok()
        .filter(|p| !p.trim().is_empty());

    let owners = login::Entity::find()
        .filter(login::Column::TiedTo.is_null())
        .count(db)
        .await?;
    if owners > 0 {
        tracing::info!("Account owner exists; skipping seed");
        return Ok(());
    }

    let password = admin_password(configured, crate::utils::config::is_dev());
    let hashed = auth::hash_password(&password.value)?;
    let auth_salt = crate::utils::crypto::random_alphanumeric(16);

    let admin = login::ActiveModel {
        username: Set(Some(email.clone())),
        password: Set(Some(hashed)),
        auth_salt: Set(Some(auth_salt)),
        name: Set(Some("Admin".to_string())),
        company: Set(Some("Mailer".to_string())),
        language: Set(Some("en".to_string())),
        timezone: Set(Some("UTC".to_string())),
        cron: Set(Some(0)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    tracing::info!(user_id = admin.id, %email, "Created admin user");
    if password.generated {
        // Shown once, on the very first start; change it after signing in.
        tracing::warn!(
            admin_email = %email,
            admin_password = %password.value,
            "MAILER_ADMIN_PASSWORD was not set (or is the documented example): \
             generated a random admin password"
        );
    }
    Ok(())
}

/// The documented example password; only accepted with `APP_ENV=dev`.
const EXAMPLE_ADMIN_PASSWORD: &str = "ChangeMe!2026";

struct AdminPassword {
    value: String,
    generated: bool,
}

/// The configured password, except that outside dev a missing or example
/// password is replaced with a random one (so a fresh install never has the
/// login published in the README).
fn admin_password(configured: Option<String>, dev: bool) -> AdminPassword {
    match configured {
        Some(p) if dev || p != EXAMPLE_ADMIN_PASSWORD => AdminPassword {
            value: p,
            generated: false,
        },
        None if dev => AdminPassword {
            value: EXAMPLE_ADMIN_PASSWORD.into(),
            generated: false,
        },
        _ => AdminPassword {
            value: crate::utils::crypto::random_alphanumeric(24),
            generated: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::entities::{apps, lists};
    use sea_orm_migration::MigratorTrait;

    /// Seeds once on an empty install, then never again (even after the
    /// admin's email changes), and creates no brands or lists. Needs a
    /// dedicated, disposable database in `MAILER_TEST_EMPTY_SEED_DATABASE_URL`
    /// (its lists, brands and logins are wiped); skipped otherwise.
    #[tokio::test]
    async fn db_seed_runs_only_without_an_owner() {
        let Ok(url) = std::env::var("MAILER_TEST_EMPTY_SEED_DATABASE_URL") else {
            eprintln!("MAILER_TEST_EMPTY_SEED_DATABASE_URL unset; skipping");
            return;
        };
        let db = sea_orm::Database::connect(&url).await.unwrap();
        crate::database::migrations::Migrator::up(&db, None)
            .await
            .unwrap();
        lists::Entity::delete_many().exec(&db).await.unwrap();
        apps::Entity::delete_many().exec(&db).await.unwrap();
        login::Entity::delete_many().exec(&db).await.unwrap();
        seed_if_needed(&db).await.unwrap();
        let owners = || {
            login::Entity::find()
                .filter(login::Column::TiedTo.is_null())
                .all(&db)
        };
        let admin = owners().await.unwrap().pop().unwrap();
        assert_eq!(apps::Entity::find().count(&db).await.unwrap(), 0);
        assert_eq!(lists::Entity::find().count(&db).await.unwrap(), 0);

        // Owner renames their login.
        let mut a: login::ActiveModel = admin.into();
        a.username = Set(Some("someone-else@example.com".into()));
        a.update(&db).await.unwrap();

        seed_if_needed(&db).await.unwrap();
        assert_eq!(owners().await.unwrap().len(), 1);
        assert_eq!(apps::Entity::find().count(&db).await.unwrap(), 0);
        assert_eq!(lists::Entity::find().count(&db).await.unwrap(), 0);
    }
}

#[cfg(test)]
mod admin_password_tests {
    use super::*;

    #[test]
    fn example_password_only_in_dev() {
        let p = admin_password(None, true);
        assert_eq!(
            (p.value.as_str(), p.generated),
            (EXAMPLE_ADMIN_PASSWORD, false)
        );
        let p = admin_password(Some(EXAMPLE_ADMIN_PASSWORD.into()), false);
        assert!(p.generated && p.value != EXAMPLE_ADMIN_PASSWORD);
        let p = admin_password(None, false);
        assert!(p.generated && p.value.len() == 24);
        let p = admin_password(Some("s3cret-pass".into()), false);
        assert_eq!((p.value.as_str(), p.generated), ("s3cret-pass", false));
    }
}
