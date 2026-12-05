//! Deliverability: suppression list and blocked domains. Entries are listed
//! through `Brand.suppressions` / `Brand.blockedDomains`; CSV exports are
//! served by `GET /files/brands/{id}/suppression.csv` and
//! `/files/brands/{id}/blocked-domains.csv`.

use async_graphql::{Context, Object, Result, Upload};
use chrono::{DateTime, Utc};

use super::common::{BulkResult, read_upload};
use super::context::{actor, db};
use crate::database::entities::{blocked_domains, suppression_list};
use crate::services::deliverability as svc;
use crate::utils::opaque_id::{
    BlockedDomain as BlockedDomainTag, Brand as BrandTag, OpaqueId, Suppression as SuppressionTag,
};

fn ts(t: Option<i64>) -> Option<DateTime<Utc>> {
    t.filter(|t| *t > 0)
        .and_then(|t| DateTime::from_timestamp(t, 0))
}

pub struct Suppression(pub suppression_list::Model);

#[Object]
impl Suppression {
    async fn id(&self) -> OpaqueId<SuppressionTag> {
        OpaqueId::new(self.0.id)
    }

    async fn email(&self) -> &str {
        self.0.email.as_deref().unwrap_or_default()
    }

    async fn created_at(&self) -> Option<DateTime<Utc>> {
        ts(self.0.timestamp)
    }

    async fn block_attempts(&self) -> i32 {
        self.0.block_attempts.unwrap_or(0)
    }
}

pub struct BlockedDomain(pub blocked_domains::Model);

#[Object]
impl BlockedDomain {
    async fn id(&self) -> OpaqueId<BlockedDomainTag> {
        OpaqueId::new(self.0.id)
    }

    async fn domain(&self) -> &str {
        self.0.domain.as_deref().unwrap_or_default()
    }

    async fn created_at(&self) -> Option<DateTime<Utc>> {
        ts(self.0.timestamp)
    }

    async fn block_attempts(&self) -> i32 {
        self.0.block_attempts.unwrap_or(0)
    }
}

#[derive(Default)]
pub struct DeliverabilityMutation;

#[Object]
impl DeliverabilityMutation {
    async fn add_suppressions(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        emails: Vec<String>,
    ) -> Result<BulkResult> {
        let n = svc::add_suppressions(db(ctx), actor(ctx)?, brand_id.raw(), &emails).await?;
        Ok(BulkResult::new(n))
    }

    async fn import_suppressions(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        file: Upload,
    ) -> Result<BulkResult> {
        let actor = actor(ctx)?;
        let bytes = read_upload(ctx, &file).await?;
        let n = svc::import_suppressions(db(ctx), actor, brand_id.raw(), &bytes).await?;
        Ok(BulkResult::new(n))
    }

    async fn delete_suppression(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SuppressionTag>,
    ) -> Result<bool> {
        svc::delete_suppression(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }

    async fn clear_suppressions(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
    ) -> Result<BulkResult> {
        let n = svc::clear_suppressions(db(ctx), actor(ctx)?, brand_id.raw()).await?;
        Ok(BulkResult::new(n))
    }

    async fn add_blocked_domains(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        domains: Vec<String>,
    ) -> Result<BulkResult> {
        let n = svc::add_blocked_domains(db(ctx), actor(ctx)?, brand_id.raw(), &domains).await?;
        Ok(BulkResult::new(n))
    }

    async fn import_blocked_domains(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        file: Upload,
    ) -> Result<BulkResult> {
        let actor = actor(ctx)?;
        let bytes = read_upload(ctx, &file).await?;
        let n = svc::import_blocked_domains(db(ctx), actor, brand_id.raw(), &bytes).await?;
        Ok(BulkResult::new(n))
    }

    async fn delete_blocked_domain(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<BlockedDomainTag>,
    ) -> Result<bool> {
        svc::delete_blocked_domain(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }

    async fn clear_blocked_domains(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
    ) -> Result<BulkResult> {
        let n = svc::clear_blocked_domains(db(ctx), actor(ctx)?, brand_id.raw()).await?;
        Ok(BulkResult::new(n))
    }
}
