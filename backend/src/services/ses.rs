//! AWS SES (Simple Email Service) management — identity verification,
//! verification status, send-quota lookup.
//!
//! Outbound email itself goes through lettre/SMTP; this module
//! allows brands to verify their from-addresses directly inside Mailer without
//! leaving the admin UI.

use aws_config::{BehaviorVersion, Region};
use aws_credential_types::Credentials;
use aws_sdk_sesv2::{
    Client,
    config::Builder as SesConfigBuilder,
    types::{IdentityType, VerificationStatus as SdkStatus},
};

use crate::utils::errors::{AppError, AppResult};

/// Verification status mirrored across SES values + a `NotFound` variant
/// for identities the SDK doesn't recognise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Verified,
    Pending,
    Failed,
    TemporaryFailure,
    NotStarted,
    NotFound,
}

impl From<SdkStatus> for VerificationStatus {
    fn from(s: SdkStatus) -> Self {
        match s {
            SdkStatus::Success => Self::Verified,
            SdkStatus::Pending => Self::Pending,
            SdkStatus::Failed => Self::Failed,
            SdkStatus::TemporaryFailure => Self::TemporaryFailure,
            SdkStatus::NotStarted => Self::NotStarted,
            _ => Self::NotFound,
        }
    }
}

/// Build an SES client from explicit static credentials so each brand can
/// use its own AWS keys (no global config dependence).
fn client(access_key: &str, secret_key: &str, region: &str) -> Client {
    client_with_endpoint(access_key, secret_key, region, None)
}

/// [`client`] with an optional endpoint override (tests point it at a local
/// mock server).
pub fn client_with_endpoint(
    access_key: &str,
    secret_key: &str,
    region: &str,
    endpoint_url: Option<&str>,
) -> Client {
    let creds = Credentials::new(access_key, secret_key, None, None, "mailer-brand");
    let region_owned = region.to_string();
    let mut cfg = SesConfigBuilder::new()
        .behavior_version(BehaviorVersion::latest())
        .credentials_provider(creds)
        .region(Region::new(region_owned));
    if let Some(url) = endpoint_url {
        cfg = cfg.endpoint_url(url);
    }
    Client::from_conf(cfg.build())
}

/// SNS client with the same static credentials.
pub fn sns_client(access_key: &str, secret_key: &str, region: &str) -> aws_sdk_sns::Client {
    let creds = Credentials::new(access_key, secret_key, None, None, "mailer-brand");
    let cfg = aws_sdk_sns::config::Builder::new()
        .behavior_version(aws_sdk_sns::config::BehaviorVersion::latest())
        .credentials_provider(creds)
        .region(aws_sdk_sns::config::Region::new(region.to_string()))
        .build();
    aws_sdk_sns::Client::from_conf(cfg)
}

/// Owner SES credentials resolved for one brand.
#[derive(Debug, Clone)]
pub struct SesCredentials {
    pub access_key: String,
    pub secret_key: String,
    pub region: String,
}

/// Trimmed, non-empty value of a stored credential field.
pub fn clean_key(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl SesCredentials {
    /// The owner's stored SES credentials, if both keys are set. Values are
    /// trimmed: a pasted secret with stray whitespace fails SigV4 with
    /// `SignatureDoesNotMatch`.
    pub fn from_login(user: &crate::database::entities::login::Model) -> Option<Self> {
        Some(Self {
            access_key: clean_key(user.s3_key.as_deref())?,
            secret_key: clean_key(user.s3_secret.as_deref())?,
            region: region_from_endpoint(user.ses_endpoint.as_deref().unwrap_or("").trim()),
        })
    }

    pub fn sesv2(&self) -> Client {
        client(&self.access_key, &self.secret_key, &self.region)
    }

    pub fn sns(&self) -> aws_sdk_sns::Client {
        sns_client(&self.access_key, &self.secret_key, &self.region)
    }
}

/// Region encoded in an SES SMTP/API endpoint string. Defaults to
/// `us-east-1` when the brand stored only a hostname or left the field
/// empty.
pub fn region_from_endpoint(endpoint: &str) -> String {
    // Common formats:
    //   email.us-east-1.amazonaws.com
    //   email-smtp.eu-west-1.amazonaws.com
    //   us-east-1
    if endpoint.is_empty() {
        return "us-east-1".to_string();
    }
    if !endpoint.contains('.') {
        return endpoint.to_string();
    }
    for part in endpoint.split('.') {
        if part.starts_with("us-")
            || part.starts_with("eu-")
            || part.starts_with("ap-")
            || part.starts_with("sa-")
            || part.starts_with("ca-")
            || part.starts_with("af-")
            || part.starts_with("me-")
        {
            return part.to_string();
        }
    }
    "us-east-1".to_string()
}

/// Ask SES to verify the address `email`. SES sends a confirmation email
/// to it; the recipient must click the link before SES will accept outbound
/// mail from that address. Not needed when the address's domain is already a
/// verified identity: check [`verification_status`] first.
pub async fn verify_identity(
    access_key: &str,
    secret_key: &str,
    region: &str,
    email: &str,
) -> AppResult<()> {
    let client = client(access_key, secret_key, region);
    client
        .create_email_identity()
        .email_identity(email)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("ses verify failed: {e}")))?;
    Ok(())
}

/// The domain of an address, lowercased: `Hello@News.Example.com` gives
/// `news.example.com`. `None` when there is no non-empty domain part.
fn domain_of(email: &str) -> Option<String> {
    let (_, domain) = email.trim().rsplit_once('@')?;
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    (!domain.is_empty()).then_some(domain)
}

/// The status of one SES identity (an address or a domain), or `None` when
/// SES does not have it or the lookup fails. A caller whose IAM policy names
/// only some identities gets `AccessDenied` for the others, which is treated
/// the same as "not there".
async fn identity_status(client: &Client, identity: &str) -> Option<VerificationStatus> {
    let out = client
        .get_email_identity()
        .email_identity(identity)
        .send()
        .await
        .ok()?;
    if out.verified_for_sending_status() {
        return Some(VerificationStatus::Verified);
    }
    Some(
        out.verification_status
            .map(VerificationStatus::from)
            .unwrap_or(VerificationStatus::Pending),
    )
}

/// Whether SES will send as `email`, from the status of the address identity
/// and of its domain identity. A verified domain covers every address under
/// it, so either one being verified is enough; otherwise the address's own
/// state wins, since that is the identity the verify action creates.
fn sendable_status(
    address: Option<VerificationStatus>,
    domain: Option<VerificationStatus>,
) -> VerificationStatus {
    use VerificationStatus::Verified;
    if address == Some(Verified) || domain == Some(Verified) {
        return Verified;
    }
    address.or(domain).unwrap_or(VerificationStatus::NotFound)
}

/// Look up whether SES will send as `email`: the address may be a verified
/// identity itself, or be covered by its verified domain. Returns
/// `VerificationStatus::NotFound` when SES knows neither.
pub async fn verification_status(
    access_key: &str,
    secret_key: &str,
    region: &str,
    email: &str,
) -> AppResult<VerificationStatus> {
    let client = client(access_key, secret_key, region);
    Ok(verification_status_with(&client, email).await)
}

async fn verification_status_with(client: &Client, email: &str) -> VerificationStatus {
    let address = identity_status(client, email).await;
    if address == Some(VerificationStatus::Verified) {
        return VerificationStatus::Verified;
    }
    let domain = match domain_of(email) {
        Some(d) => identity_status(client, &d).await,
        None => None,
    };
    sendable_status(address, domain)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SendQuota {
    /// Max sends per 24h.
    pub max_24_hour: f64,
    /// Sends in the last 24h.
    pub sent_last_24_hours: f64,
    /// Max send rate per second.
    pub max_send_rate: f64,
}

pub async fn get_send_quota(
    access_key: &str,
    secret_key: &str,
    region: &str,
) -> AppResult<SendQuota> {
    let client = client(access_key, secret_key, region);
    let out = client
        .get_account()
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("ses get_account failed: {e}")))?;

    let send_quota = out.send_quota;
    Ok(SendQuota {
        max_24_hour: send_quota
            .as_ref()
            .map(|q| q.max24_hour_send)
            .unwrap_or(0.0),
        sent_last_24_hours: send_quota
            .as_ref()
            .map(|q| q.sent_last24_hours)
            .unwrap_or(0.0),
        max_send_rate: send_quota.as_ref().map(|q| q.max_send_rate).unwrap_or(0.0),
    })
}

/// List every email identity registered with SES under these credentials.
pub async fn list_identities(
    access_key: &str,
    secret_key: &str,
    region: &str,
) -> AppResult<Vec<String>> {
    let client = client(access_key, secret_key, region);
    let out = client
        .list_email_identities()
        .page_size(1000)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("ses list_email_identities failed: {e}")))?;

    let mut identities = Vec::new();
    for it in out.email_identities() {
        if matches!(it.identity_type(), Some(IdentityType::EmailAddress))
            && let Some(name) = it.identity_name()
        {
            identities.push(name.to_string());
        }
    }
    Ok(identities)
}

#[cfg(test)]
mod clean_key_tests {
    use super::clean_key;

    #[test]
    fn trims_pasted_whitespace() {
        assert_eq!(
            clean_key(Some(" abc/def+1\n")).as_deref(),
            Some("abc/def+1")
        );
        assert_eq!(clean_key(Some(" \t\n")), None);
        assert_eq!(clean_key(None), None);
    }
}

#[cfg(test)]
mod identity_tests {
    use super::VerificationStatus as V;
    use super::{domain_of, sendable_status, verification_status_with};

    #[test]
    fn domain_of_address() {
        assert_eq!(
            domain_of("Hello@News.Example.com").as_deref(),
            Some("news.example.com")
        );
        assert_eq!(domain_of(" a@b.example. ").as_deref(), Some("b.example"));
        assert_eq!(domain_of("no-at-sign"), None);
        assert_eq!(domain_of("trailing@"), None);
    }

    #[test]
    fn verified_domain_covers_an_unknown_address() {
        assert_eq!(sendable_status(None, Some(V::Verified)), V::Verified);
        assert_eq!(
            sendable_status(Some(V::Pending), Some(V::Verified)),
            V::Verified
        );
        assert_eq!(sendable_status(Some(V::Verified), None), V::Verified);
    }

    #[test]
    fn unverified_states_prefer_the_address() {
        assert_eq!(
            sendable_status(Some(V::Pending), Some(V::Failed)),
            V::Pending
        );
        assert_eq!(sendable_status(None, Some(V::Pending)), V::Pending);
        assert_eq!(sendable_status(None, None), V::NotFound);
    }

    /// A mock SES that knows only the domain identity `example.com`
    /// (verified); any other identity is a 404. Returns the request lines it
    /// served.
    async fn mock_ses_domain_only() -> (String, tokio::sync::mpsc::UnboundedReceiver<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = sock.read(&mut chunk).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                let head = String::from_utf8_lossy(&buf).to_string();
                let line = head.lines().next().unwrap_or_default().to_string();
                let (status, extra, body) = if line
                    .starts_with("GET /v2/email/identities/example.com ")
                {
                    (
                        "200 OK",
                        "",
                        "{\"IdentityType\":\"DOMAIN\",\"VerifiedForSendingStatus\":true,\"VerificationStatus\":\"SUCCESS\"}",
                    )
                } else {
                    (
                        "404 Not Found",
                        "x-amzn-errortype: NotFoundException\r\n",
                        "{\"message\":\"Email identity does not exist.\"}",
                    )
                };
                let out = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                sock.write_all(out.as_bytes()).await.unwrap();
                let _ = tx.send(line);
            }
        });
        (format!("http://{addr}"), rx)
    }

    #[tokio::test]
    async fn address_under_a_verified_domain_is_verified() {
        let (url, mut rx) = mock_ses_domain_only().await;
        let client = super::client_with_endpoint("AKID", "SECRET", "us-east-1", Some(&url));
        assert_eq!(
            verification_status_with(&client, "Hello@Example.com").await,
            V::Verified
        );
        let first = rx.recv().await.unwrap();
        let second = rx.recv().await.unwrap();
        assert!(
            first.starts_with("GET /v2/email/identities/Hello%40Example.com "),
            "{first}"
        );
        assert!(
            second.starts_with("GET /v2/email/identities/example.com "),
            "{second}"
        );
    }

    #[tokio::test]
    async fn address_under_an_unknown_domain_is_not_found() {
        let (url, _rx) = mock_ses_domain_only().await;
        let client = super::client_with_endpoint("AKID", "SECRET", "us-east-1", Some(&url));
        assert_eq!(
            verification_status_with(&client, "hello@other.example").await,
            V::NotFound
        );
    }
}
