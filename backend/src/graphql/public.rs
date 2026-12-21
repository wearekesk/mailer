//! Public, unauthenticated operations (subscribe form, confirmation,
//! unsubscribe, preferences, GDPR deletion). Every resolver is rate-limited
//! per client IP ([`Bucket::Public`]) and acts as the system after the
//! list/subscriber tokens are validated by `services::public`.

use async_graphql::{Context, Enum, InputObject, Object, Result, SimpleObject};

use super::context::{db, req, state};
use super::lists::CustomField;
use super::subscribers::{CustomFieldValueInput, cf_pairs};
use crate::services::public as svc;
use crate::services::rate_limit::{self, Bucket};
use crate::services::subscribers::SubscribeOutcome as Outcome;
use crate::utils::errors::AppResult;
use crate::utils::opaque_id::{List as ListTag, OpaqueId, Subscriber as SubscriberTag};

fn limit(ctx: &Context<'_>) -> AppResult<()> {
    let ip = req(ctx).client.ip.as_deref().unwrap_or("-");
    rate_limit::check(Bucket::Public, &format!("public|{ip}"))
}

fn base(ctx: &Context<'_>) -> String {
    svc::public_base(&state(ctx).config)
}

#[derive(SimpleObject)]
pub struct PublicBrand {
    pub name: String,
    pub logo_url: Option<String>,
}

impl From<svc::PublicBrand> for PublicBrand {
    fn from(b: svc::PublicBrand) -> Self {
        Self {
            name: b.name,
            logo_url: b.logo_url,
        }
    }
}

#[derive(SimpleObject)]
pub struct PublicListForm {
    pub list_name: String,
    pub brand: PublicBrand,
    pub double_opt_in: bool,
    pub custom_fields: Vec<CustomField>,
    pub gdpr_enabled: bool,
    pub marketing_permission: Option<String>,
    pub what_to_expect: Option<String>,
    /// Captcha widget to render on the form (NONE = no widget).
    pub captcha_provider: super::common::CaptchaProvider,
    /// Public site key for the captcha widget.
    pub captcha_site_key: Option<String>,
}

#[derive(InputObject)]
pub struct PublicSubscribeInput {
    pub list_token: OpaqueId<ListTag>,
    pub email: String,
    pub name: Option<String>,
    pub custom_fields: Option<Vec<CustomFieldValueInput>>,
    pub gdpr_consent: Option<bool>,
    /// Token from the reCAPTCHA or Turnstile widget.
    pub captcha_token: Option<String>,
    /// Honeypot; must be empty.
    pub website: Option<String>,
    pub referrer: Option<String>,
}

/// Result of subscribing an email address to a list.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SubscribeOutcome {
    /// Subscribed and confirmed.
    Subscribed,
    /// Already a confirmed subscriber; nothing was sent.
    AlreadySubscribed,
    /// The list uses double opt-in; a confirmation email was sent.
    ConfirmationSent,
    /// On the brand's suppression list, a blocked domain, or a past
    /// complaint; not subscribed.
    Suppressed,
    /// The address has hard-bounced; not subscribed.
    Bounced,
    /// The list does not exist.
    InvalidList,
    /// The person had unsubscribed from the list and gave no marketing
    /// consent, so they were not resubscribed.
    Unsubscribed,
}

impl From<Outcome> for SubscribeOutcome {
    fn from(o: Outcome) -> Self {
        match o {
            Outcome::Subscribed => Self::Subscribed,
            Outcome::AlreadySubscribed => Self::AlreadySubscribed,
            Outcome::ConfirmationSent => Self::ConfirmationSent,
            Outcome::Suppressed => Self::Suppressed,
            Outcome::Bounced => Self::Bounced,
            Outcome::InvalidList => Self::InvalidList,
            Outcome::Unsubscribed => Self::Unsubscribed,
        }
    }
}

#[derive(SimpleObject)]
pub struct SubscribeResult {
    pub outcome: SubscribeOutcome,
    /// List-configured redirect for this outcome, if any.
    pub redirect_url: Option<String>,
}

#[derive(SimpleObject)]
pub struct ConfirmResult {
    pub ok: bool,
    pub list_name: Option<String>,
    pub brand: Option<PublicBrand>,
    pub redirect_url: Option<String>,
}

#[derive(SimpleObject)]
pub struct UnsubscribePreview {
    /// Masked, e.g. j***@example.com
    pub email_masked: String,
    pub list_name: String,
    pub brand: PublicBrand,
    pub already_unsubscribed: bool,
    /// Unsubscribing removes the address from every list of the brand.
    pub applies_to_all_lists: bool,
}

#[derive(SimpleObject)]
pub struct UnsubscribeResult {
    pub ok: bool,
    pub redirect_url: Option<String>,
}

#[derive(SimpleObject)]
pub struct PreferenceList {
    pub list_token: OpaqueId<ListTag>,
    pub name: String,
    pub subscribed: bool,
}

#[derive(SimpleObject)]
pub struct Preferences {
    pub email_masked: String,
    pub brand: PublicBrand,
    pub lists: Vec<PreferenceList>,
}

impl From<svc::Preferences> for Preferences {
    fn from(p: svc::Preferences) -> Self {
        Self {
            email_masked: p.email_masked,
            brand: p.brand.into(),
            lists: p
                .lists
                .into_iter()
                .map(|l| PreferenceList {
                    list_token: OpaqueId::new(l.list_id),
                    name: l.name,
                    subscribed: l.subscribed,
                })
                .collect(),
        }
    }
}

#[derive(Default)]
pub struct PublicQuery;

#[Object]
impl PublicQuery {
    async fn public_list_form(
        &self,
        ctx: &Context<'_>,
        list_token: OpaqueId<ListTag>,
    ) -> Result<Option<PublicListForm>> {
        limit(ctx)?;
        Ok(svc::list_form(db(ctx), list_token.raw())
            .await?
            .map(|f| PublicListForm {
                list_name: f.list_name,
                brand: f.brand.into(),
                double_opt_in: f.double_opt_in,
                custom_fields: f.custom_fields.into_iter().map(Into::into).collect(),
                gdpr_enabled: f.gdpr_enabled,
                marketing_permission: f.marketing_permission,
                what_to_expect: f.what_to_expect,
                captcha_provider: f
                    .captcha
                    .as_ref()
                    .map(|(p, _)| (*p).into())
                    .unwrap_or(super::common::CaptchaProvider::None),
                captcha_site_key: f.captcha.as_ref().map(|(_, k)| k.clone()),
            }))
    }

    async fn unsubscribe_preview(
        &self,
        ctx: &Context<'_>,
        list_token: OpaqueId<ListTag>,
        subscriber_token: OpaqueId<SubscriberTag>,
    ) -> Result<Option<UnsubscribePreview>> {
        limit(ctx)?;
        Ok(
            svc::unsubscribe_preview(db(ctx), list_token.raw(), subscriber_token.raw())
                .await?
                .map(|p| UnsubscribePreview {
                    email_masked: p.email_masked,
                    list_name: p.list_name,
                    brand: p.brand.into(),
                    already_unsubscribed: p.already_unsubscribed,
                    applies_to_all_lists: p.applies_to_all_lists,
                }),
        )
    }

    async fn preferences(
        &self,
        ctx: &Context<'_>,
        list_token: OpaqueId<ListTag>,
        subscriber_token: OpaqueId<SubscriberTag>,
    ) -> Result<Option<Preferences>> {
        limit(ctx)?;
        Ok(
            svc::preferences(db(ctx), list_token.raw(), subscriber_token.raw())
                .await?
                .map(Into::into),
        )
    }
}

#[derive(Default)]
pub struct PublicMutation;

#[Object]
impl PublicMutation {
    async fn subscribe(
        &self,
        ctx: &Context<'_>,
        input: PublicSubscribeInput,
    ) -> Result<SubscribeResult> {
        limit(ctx)?;
        let r = svc::subscribe(
            db(ctx),
            &base(ctx),
            svc::SubscribeInput {
                list_id: input.list_token.raw(),
                email: input.email,
                name: input.name,
                custom_fields: cf_pairs(input.custom_fields),
                gdpr_consent: input.gdpr_consent.unwrap_or(false),
                captcha_token: input.captcha_token,
                website: input.website,
                referrer: input.referrer,
                ip: req(ctx).client.ip.clone(),
            },
        )
        .await?;
        Ok(SubscribeResult {
            outcome: r.outcome.into(),
            redirect_url: r.redirect_url,
        })
    }

    async fn confirm_subscription(
        &self,
        ctx: &Context<'_>,
        list_token: OpaqueId<ListTag>,
        subscriber_token: OpaqueId<SubscriberTag>,
    ) -> Result<ConfirmResult> {
        limit(ctx)?;
        let r = svc::confirm(
            db(ctx),
            &base(ctx),
            list_token.raw(),
            subscriber_token.raw(),
        )
        .await?;
        Ok(ConfirmResult {
            ok: r.ok,
            list_name: r.list_name,
            brand: r.brand.map(Into::into),
            redirect_url: r.redirect_url,
        })
    }

    async fn unsubscribe(
        &self,
        ctx: &Context<'_>,
        list_token: OpaqueId<ListTag>,
        subscriber_token: OpaqueId<SubscriberTag>,
    ) -> Result<UnsubscribeResult> {
        limit(ctx)?;
        let r = svc::unsubscribe(
            db(ctx),
            &base(ctx),
            list_token.raw(),
            subscriber_token.raw(),
        )
        .await?;
        Ok(UnsubscribeResult {
            ok: r.ok,
            redirect_url: r.redirect_url,
        })
    }

    async fn save_preferences(
        &self,
        ctx: &Context<'_>,
        list_token: OpaqueId<ListTag>,
        subscriber_token: OpaqueId<SubscriberTag>,
        subscribed_lists: Vec<OpaqueId<ListTag>>,
    ) -> Result<Preferences> {
        limit(ctx)?;
        let wanted: Vec<i32> = subscribed_lists.iter().map(|l| l.raw()).collect();
        let p = svc::save_preferences(
            db(ctx),
            &base(ctx),
            list_token.raw(),
            subscriber_token.raw(),
            &wanted,
        )
        .await?
        .ok_or_else(|| crate::utils::errors::AppError::not_found("subscriber"))?;
        Ok(p.into())
    }

    /// Sends a confirmation email; deletion happens after the link is clicked.
    async fn request_data_deletion(
        &self,
        ctx: &Context<'_>,
        list_token: OpaqueId<ListTag>,
        email: String,
    ) -> Result<bool> {
        limit(ctx)?;
        svc::request_data_deletion(db(ctx), &base(ctx), list_token.raw(), &email).await?;
        Ok(true)
    }

    /// Completes `requestDataDeletion`: `token` comes from the emailed link
    /// (`/data-deletion/confirm?token=…`). Returns false for invalid or
    /// expired tokens.
    async fn confirm_data_deletion(&self, ctx: &Context<'_>, token: String) -> Result<bool> {
        limit(ctx)?;
        Ok(svc::confirm_data_deletion(db(ctx), &token).await?)
    }
}
