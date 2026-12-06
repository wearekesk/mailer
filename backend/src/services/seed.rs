//! Automated database seeding on application startup.
//!
//! Creates the initial admin login row (from `MAILER_ADMIN_EMAIL` /
//! `MAILER_ADMIN_PASSWORD` or fallback `SENDY_ADMIN_EMAIL`), plus
//! demo brands and lists so the dashboard isn't empty on a clean installation.
//!
//! Runs only on a fresh install: when the `login` table has no account
//! owner (a row with `tied_to IS NULL`) at all. Once an owner exists the
//! seed does nothing, so renaming the admin, changing its email or deleting
//! the demo brands and lists is never undone on restart.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, PaginatorTrait, QueryFilter, TransactionTrait,
};

use crate::database::entities::{apps, lists, login};
use crate::services::auth;

/// Checks and seeds the database with the default admin user and demo brands.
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

    // One transaction: either the owner and the demo data exist, or nothing.
    let txn = db.begin().await?;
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
    .insert(&txn)
    .await?;
    tracing::info!(user_id = admin.id, %email, "Created admin user");
    let demo_brands = seed_demo_brands(&txn, admin.id).await?;
    txn.commit().await?;
    tracing::info!(admin_email = %email, brands = ?demo_brands, "Database seeding complete");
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

struct DemoBrand {
    name: &'static str,
    from_name: &'static str,
    from_email: &'static str,
    reply_to: &'static str,
    lists: &'static [&'static str],
}

const DEMO_BRANDS: &[DemoBrand] = &[
    DemoBrand {
        name: "Acme Newsletter",
        from_name: "Acme Inc",
        from_email: "newsletter@acme.example",
        reply_to: "support@acme.example",
        lists: &["Weekly digest", "Product updates", "Customer announcements"],
    },
    DemoBrand {
        name: "Globex Marketing",
        from_name: "Globex",
        from_email: "hello@globex.example",
        reply_to: "hello@globex.example",
        lists: &["Promotions", "Beta program"],
    },
];

async fn seed_demo_brands<C: ConnectionTrait>(db: &C, user_id: i32) -> anyhow::Result<Vec<String>> {
    let mut names = Vec::with_capacity(DEMO_BRANDS.len());
    for spec in DEMO_BRANDS {
        let app_key = crate::utils::crypto::random_alphanumeric(32);
        let brand = apps::ActiveModel {
            user_id: Set(Some(user_id)),
            app_name: Set(Some(spec.name.to_string())),
            from_name: Set(Some(spec.from_name.to_string())),
            from_email: Set(Some(spec.from_email.to_string())),
            reply_to: Set(Some(spec.reply_to.to_string())),
            app_key: Set(Some(app_key)),
            opens_tracking: Set(Some(1)),
            links_tracking: Set(Some(1)),
            // Demo brands send to a local Mailpit. Inside docker-compose the
            // host is the `mailpit` service, not localhost.
            smtp_host: Set(Some(
                std::env::var("SEED_SMTP_HOST").unwrap_or_else(|_| "localhost".into()),
            )),
            smtp_port: Set(Some(
                std::env::var("SEED_SMTP_PORT").unwrap_or_else(|_| "1025".into()),
            )),
            ..Default::default()
        }
        .insert(db)
        .await?;
        tracing::info!(brand_id = brand.id, name = spec.name, "created demo brand");
        for list_name in spec.lists {
            lists::ActiveModel {
                app: Set(Some(brand.id)),
                user_id: Set(Some(user_id)),
                name: Set(Some(list_name.to_string())),
                opt_in: Set(Some(0)),
                hide: Set(Some(0)),
                ..Default::default()
            }
            .insert(db)
            .await?;
        }
        names.push(spec.name.to_string());
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm_migration::MigratorTrait;

    /// Seeds once on an empty install, then never again (even after the
    /// admin's email changes or the demo brands are deleted). Needs a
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
        let brands = apps::Entity::find().count(&db).await.unwrap();
        assert_eq!(brands as usize, DEMO_BRANDS.len());

        // Owner renames their login and deletes the demo data.
        let mut a: login::ActiveModel = admin.into();
        a.username = Set(Some("someone-else@example.com".into()));
        a.update(&db).await.unwrap();
        lists::Entity::delete_many().exec(&db).await.unwrap();
        apps::Entity::delete_many().exec(&db).await.unwrap();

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
