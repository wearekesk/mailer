use sea_orm_migration::prelude::*;

mod m20240101_000001_login;
mod m20240101_000002_apps;
mod m20240101_000003_lists;
mod m20240101_000004_subscribers;
mod m20240101_000005_campaigns;
mod m20240101_000006_links;
mod m20240101_000007_queue;
mod m20240101_000008_ares;
mod m20240101_000009_ares_emails;
mod m20240101_000010_template;
mod m20240101_000011_zapier;
mod m20240101_000012_seg;
mod m20240101_000013_seg_cons;
mod m20240101_000014_subscribers_seg;
mod m20240101_000015_suppression_list;
mod m20240101_000016_blocked_domains;
mod m20240101_000017_skipped_emails;
mod m20240101_000018_rules;
mod m20240101_000019_webhooks_log;
mod m20261206_000020_sessions_and_template_json;
mod m20261206_000030_tracking_events;
mod m20261207_000030_media_assets;
mod m20261208_000040_captcha_provider;
mod m20261208_000050_delivery_tracking;
mod m20261208_000060_retire_legacy_csv;
mod m20261209_000050_content_versions;
mod m20261209_000060_permissions;
mod m20261210_000010_sns_topic_allowlist;
mod m20261210_000020_totp_last_step;
mod m20261211_000010_email_body_format;
mod m20261222_000010_forms;
mod m20261222_000020_rule_form;
mod m20261222_000030_list_email_subjects;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20240101_000001_login::Migration),
            Box::new(m20240101_000002_apps::Migration),
            Box::new(m20240101_000003_lists::Migration),
            Box::new(m20240101_000004_subscribers::Migration),
            Box::new(m20240101_000005_campaigns::Migration),
            Box::new(m20240101_000006_links::Migration),
            Box::new(m20240101_000007_queue::Migration),
            Box::new(m20240101_000008_ares::Migration),
            Box::new(m20240101_000009_ares_emails::Migration),
            Box::new(m20240101_000010_template::Migration),
            Box::new(m20240101_000011_zapier::Migration),
            Box::new(m20240101_000012_seg::Migration),
            Box::new(m20240101_000013_seg_cons::Migration),
            Box::new(m20240101_000014_subscribers_seg::Migration),
            Box::new(m20240101_000015_suppression_list::Migration),
            Box::new(m20240101_000016_blocked_domains::Migration),
            Box::new(m20240101_000017_skipped_emails::Migration),
            Box::new(m20240101_000018_rules::Migration),
            Box::new(m20240101_000019_webhooks_log::Migration),
            Box::new(m20261206_000020_sessions_and_template_json::Migration),
            Box::new(m20261206_000030_tracking_events::Migration),
            Box::new(m20261207_000030_media_assets::Migration),
            Box::new(m20261208_000040_captcha_provider::Migration),
            Box::new(m20261208_000050_delivery_tracking::Migration),
            Box::new(m20261208_000060_retire_legacy_csv::Migration),
            Box::new(m20261209_000050_content_versions::Migration),
            Box::new(m20261209_000060_permissions::Migration),
            Box::new(m20261210_000010_sns_topic_allowlist::Migration),
            Box::new(m20261210_000020_totp_last_step::Migration),
            Box::new(m20261211_000010_email_body_format::Migration),
            Box::new(m20261222_000010_forms::Migration),
            Box::new(m20261222_000020_rule_form::Migration),
            Box::new(m20261222_000030_list_email_subjects::Migration),
        ]
    }
}
