//! AWS SNS message authentication.
//!
//! Every SNS message is signed by AWS. We verify it before acting on it
//! (including the `SubscriptionConfirmation` handshake):
//!
//! 1. `SigningCertURL` must be `https://sns.<region>.amazonaws.com[.cn]/….pem`
//!    (strict host check, no port/credentials), so the certificate can only
//!    come from SNS itself. Certificates are fetched without redirects and
//!    cached by URL.
//! 2. The certificate must be currently valid; its RSA public key verifies
//!    the base64 `Signature` over the canonical string, with PKCS#1 v1.5 and
//!    SHA-1 (`SignatureVersion` 1) or SHA-256 (`SignatureVersion` 2).
//!
//! See <https://docs.aws.amazon.com/sns/latest/dg/sns-verify-signature-of-message.html>.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};

use base64::Engine;
use rsa::PublicKey;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::pkcs8::DecodePublicKey;
use rsa::signature::Verifier;
use serde::Deserialize;
use x509_cert::Certificate;
use x509_cert::der::{DecodePem, Encode};

/// How long a fetched signing certificate is trusted without refetching.
const CERT_TTL: Duration = Duration::from_secs(24 * 3600);
/// Cache size bound (SNS uses one certificate per region at a time).
const CERT_CACHE_MAX: usize = 32;
/// Largest certificate body accepted.
const CERT_MAX_BYTES: usize = 16 * 1024;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SnsError {
    #[error("malformed SNS message")]
    Malformed,
    #[error("unsupported SNS message type {0}")]
    UnsupportedType(String),
    #[error("unsupported SignatureVersion {0}")]
    UnsupportedVersion(String),
    #[error("SigningCertURL is not an SNS certificate URL")]
    UntrustedCertUrl,
    #[error("could not fetch the signing certificate: {0}")]
    CertFetch(String),
    #[error("invalid signing certificate: {0}")]
    BadCert(String),
    #[error("signature mismatch")]
    BadSignature,
}

/// The JSON envelope SNS POSTs to HTTP(S) endpoints.
#[derive(Debug, Clone, Deserialize)]
pub struct SnsMessage {
    #[serde(rename = "Type")]
    pub kind: String,
    #[serde(rename = "MessageId")]
    pub message_id: String,
    #[serde(rename = "Token")]
    pub token: Option<String>,
    #[serde(rename = "TopicArn")]
    pub topic_arn: String,
    #[serde(rename = "Subject")]
    pub subject: Option<String>,
    #[serde(rename = "Message")]
    pub message: String,
    #[serde(rename = "Timestamp")]
    pub timestamp: String,
    #[serde(rename = "SignatureVersion")]
    pub signature_version: String,
    #[serde(rename = "Signature")]
    pub signature: String,
    #[serde(rename = "SigningCertURL")]
    pub signing_cert_url: String,
    #[serde(rename = "SubscribeURL")]
    pub subscribe_url: Option<String>,
}

impl SnsMessage {
    pub fn parse(body: &str) -> Result<Self, SnsError> {
        serde_json::from_str(body).map_err(|_| SnsError::Malformed)
    }
}

/// The string AWS signs: `Key\nValue\n` for a fixed, type-dependent key set.
pub fn canonical_string(m: &SnsMessage) -> Result<String, SnsError> {
    let mut fields: Vec<(&str, &str)> = Vec::with_capacity(7);
    match m.kind.as_str() {
        "Notification" => {
            fields.push(("Message", &m.message));
            fields.push(("MessageId", &m.message_id));
            if let Some(s) = &m.subject {
                fields.push(("Subject", s));
            }
            fields.push(("Timestamp", &m.timestamp));
            fields.push(("TopicArn", &m.topic_arn));
            fields.push(("Type", &m.kind));
        }
        "SubscriptionConfirmation" | "UnsubscribeConfirmation" => {
            let url = m.subscribe_url.as_deref().ok_or(SnsError::Malformed)?;
            let token = m.token.as_deref().ok_or(SnsError::Malformed)?;
            fields.push(("Message", &m.message));
            fields.push(("MessageId", &m.message_id));
            fields.push(("SubscribeURL", url));
            fields.push(("Timestamp", &m.timestamp));
            fields.push(("Token", token));
            fields.push(("TopicArn", &m.topic_arn));
            fields.push(("Type", &m.kind));
        }
        other => return Err(SnsError::UnsupportedType(other.to_string())),
    }
    Ok(fields
        .into_iter()
        .map(|(k, v)| format!("{k}\n{v}\n"))
        .collect())
}

/// `sns.<region>.amazonaws.com` or `sns.<region>.amazonaws.com.cn`.
fn is_sns_host(host: &str) -> bool {
    let rest = host
        .strip_suffix(".amazonaws.com")
        .or_else(|| host.strip_suffix(".amazonaws.com.cn"));
    let Some(region) = rest.and_then(|r| r.strip_prefix("sns.")) else {
        return false;
    };
    !region.is_empty()
        && region.len() <= 32
        && region
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !region.starts_with('-')
        && !region.ends_with('-')
}

/// An `https://sns.<region>.amazonaws.com/` URL without port or credentials.
pub fn is_sns_url(raw: &str) -> bool {
    let Ok(u) = url::Url::parse(raw) else {
        return false;
    };
    u.scheme() == "https"
        && u.port().is_none()
        && u.username().is_empty()
        && u.password().is_none()
        && u.host_str().is_some_and(is_sns_host)
}

/// A trusted signing-certificate URL: an SNS URL whose path ends in `.pem`.
pub fn is_trusted_cert_url(raw: &str) -> bool {
    is_sns_url(raw)
        && url::Url::parse(raw).is_ok_and(|u| u.path().ends_with(".pem") && u.query().is_none())
}

/// RSA public key of a PEM certificate that is valid at `now`.
pub fn public_key_from_pem(pem: &[u8], now: SystemTime) -> Result<PublicKey, SnsError> {
    let cert = Certificate::from_pem(pem).map_err(|e| SnsError::BadCert(e.to_string()))?;
    let tbs = cert.tbs_certificate();
    let since_epoch = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| SnsError::BadCert(e.to_string()))?;
    let validity = tbs.validity();
    if since_epoch < validity.not_before.to_unix_duration()
        || since_epoch > validity.not_after.to_unix_duration()
    {
        return Err(SnsError::BadCert(
            "certificate expired or not yet valid".into(),
        ));
    }
    let spki = tbs
        .subject_public_key_info()
        .to_der()
        .map_err(|e| SnsError::BadCert(e.to_string()))?;
    PublicKey::from_public_key_der(&spki).map_err(|e| SnsError::BadCert(e.to_string()))
}

/// Verify `m`'s signature with `key`.
pub fn verify_with_key(m: &SnsMessage, key: &PublicKey) -> Result<(), SnsError> {
    let canonical = canonical_string(m)?;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(m.signature.trim())
        .map_err(|_| SnsError::BadSignature)?;
    let sig = Signature::try_from(raw.as_slice()).map_err(|_| SnsError::BadSignature)?;
    let ok = match m.signature_version.as_str() {
        "1" => VerifyingKey::<sha1::Sha1>::new(key.clone()).verify(canonical.as_bytes(), &sig),
        "2" => {
            VerifyingKey::<rsa::sha2::Sha256>::new(key.clone()).verify(canonical.as_bytes(), &sig)
        }
        other => return Err(SnsError::UnsupportedVersion(other.to_string())),
    };
    ok.map_err(|_| SnsError::BadSignature)
}

static CERT_CACHE: LazyLock<Mutex<HashMap<String, (PublicKey, Instant)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn cached_key(url: &str) -> Option<PublicKey> {
    let cache = CERT_CACHE.lock().ok()?;
    cache
        .get(url)
        .filter(|(_, at)| at.elapsed() < CERT_TTL)
        .map(|(k, _)| k.clone())
}

pub(crate) fn cache_key(url: &str, key: &PublicKey) {
    if let Ok(mut cache) = CERT_CACHE.lock() {
        if cache.len() >= CERT_CACHE_MAX {
            cache.retain(|_, (_, at)| at.elapsed() < CERT_TTL);
            if cache.len() >= CERT_CACHE_MAX {
                cache.clear();
            }
        }
        cache.insert(url.to_string(), (key.clone(), Instant::now()));
    }
}

async fn fetch_key(url: &str) -> Result<PublicKey, SnsError> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| SnsError::CertFetch(e.to_string()))?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| SnsError::CertFetch(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(SnsError::CertFetch(format!("HTTP {}", resp.status())));
    }
    let body = resp
        .bytes()
        .await
        .map_err(|e| SnsError::CertFetch(e.to_string()))?;
    if body.len() > CERT_MAX_BYTES {
        return Err(SnsError::CertFetch("certificate too large".into()));
    }
    public_key_from_pem(&body, SystemTime::now())
}

/// Full verification: trusted cert URL, (cached) certificate, signature.
pub async fn verify(m: &SnsMessage) -> Result<(), SnsError> {
    if !is_trusted_cert_url(&m.signing_cert_url) {
        return Err(SnsError::UntrustedCertUrl);
    }
    // Reject unsupported types/versions before any network I/O.
    canonical_string(m)?;
    if !matches!(m.signature_version.as_str(), "1" | "2") {
        return Err(SnsError::UnsupportedVersion(m.signature_version.clone()));
    }
    let key = match cached_key(&m.signing_cert_url) {
        Some(k) => k,
        None => {
            let k = fetch_key(&m.signing_cert_url).await?;
            cache_key(&m.signing_cert_url, &k);
            k
        }
    };
    verify_with_key(m, &key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CERT: &str = include_str!("../../../tests/fixtures/sns/signing-cert.pem");
    const NOTIFICATION_V1: &str = include_str!("../../../tests/fixtures/sns/notification_v1.json");
    const NOTIFICATION_V2: &str = include_str!("../../../tests/fixtures/sns/notification_v2.json");
    const CONFIRMATION_V2: &str =
        include_str!("../../../tests/fixtures/sns/subscription_confirmation_v2.json");

    fn key() -> PublicKey {
        public_key_from_pem(CERT.as_bytes(), SystemTime::now()).unwrap()
    }

    #[test]
    fn verifies_signature_version_1_sha1() {
        let m = SnsMessage::parse(NOTIFICATION_V1).unwrap();
        assert_eq!(m.signature_version, "1");
        assert!(m.subject.is_some());
        verify_with_key(&m, &key()).unwrap();
    }

    #[test]
    fn verifies_signature_version_2_sha256() {
        let m = SnsMessage::parse(NOTIFICATION_V2).unwrap();
        verify_with_key(&m, &key()).unwrap();
        let c = SnsMessage::parse(CONFIRMATION_V2).unwrap();
        assert_eq!(c.kind, "SubscriptionConfirmation");
        verify_with_key(&c, &key()).unwrap();
    }

    #[test]
    fn rejects_tampered_messages() {
        let key = key();
        let mut m = SnsMessage::parse(NOTIFICATION_V2).unwrap();
        m.message = m
            .message
            .replace("bounced@example.com", "victim@example.com");
        assert_eq!(verify_with_key(&m, &key), Err(SnsError::BadSignature));

        let mut c = SnsMessage::parse(CONFIRMATION_V2).unwrap();
        c.subscribe_url = Some("https://sns.us-east-1.amazonaws.com/?Action=Other".into());
        assert_eq!(verify_with_key(&c, &key), Err(SnsError::BadSignature));

        // Same signature presented with the other digest.
        let mut m = SnsMessage::parse(NOTIFICATION_V2).unwrap();
        m.signature_version = "1".into();
        assert_eq!(verify_with_key(&m, &key), Err(SnsError::BadSignature));

        let mut m = SnsMessage::parse(NOTIFICATION_V2).unwrap();
        m.signature = "not base64!".into();
        assert_eq!(verify_with_key(&m, &key), Err(SnsError::BadSignature));

        let mut m = SnsMessage::parse(NOTIFICATION_V2).unwrap();
        m.signature_version = "3".into();
        assert!(matches!(
            verify_with_key(&m, &key),
            Err(SnsError::UnsupportedVersion(_))
        ));
    }

    #[test]
    fn canonical_string_depends_on_type() {
        let m = SnsMessage::parse(NOTIFICATION_V1).unwrap();
        let s = canonical_string(&m).unwrap();
        assert!(s.starts_with("Message\n"));
        assert!(s.contains("\nSubject\nAmazon SES Email Event Notification\n"));
        assert!(s.ends_with("Type\nNotification\n"));
        let c = SnsMessage::parse(CONFIRMATION_V2).unwrap();
        let s = canonical_string(&c).unwrap();
        assert!(s.contains("\nSubscribeURL\n") && s.contains("\nToken\n"));
        let mut bad = c.clone();
        bad.kind = "Weird".into();
        assert!(matches!(
            canonical_string(&bad),
            Err(SnsError::UnsupportedType(_))
        ));
        bad.kind = "SubscriptionConfirmation".into();
        bad.token = None;
        assert_eq!(canonical_string(&bad), Err(SnsError::Malformed));
    }

    #[test]
    fn cert_url_host_is_strict() {
        for ok in [
            "https://sns.us-east-1.amazonaws.com/SimpleNotificationService-abc.pem",
            "https://sns.eu-west-2.amazonaws.com/SimpleNotificationService-x.pem",
            "https://sns.cn-north-1.amazonaws.com.cn/SimpleNotificationService-x.pem",
        ] {
            assert!(is_trusted_cert_url(ok), "{ok}");
        }
        for bad in [
            "http://sns.us-east-1.amazonaws.com/x.pem",
            "https://sns.us-east-1.amazonaws.com.evil.com/x.pem",
            "https://evil.com/sns.us-east-1.amazonaws.com/x.pem",
            "https://s3.amazonaws.com/x.pem",
            "https://sns.amazonaws.com/x.pem",
            "https://bucket.s3.us-east-1.amazonaws.com/x.pem",
            "https://sns.us-east-1.amazonaws.com:8443/x.pem",
            "https://user@sns.us-east-1.amazonaws.com/x.pem",
            "https://sns.us-east-1.amazonaws.com/x.txt",
            "https://sns.us-east-1.amazonaws.com/x.pem?redirect=1",
            "https://sns.us_east.amazonaws.com/x.pem",
            "not a url",
        ] {
            assert!(!is_trusted_cert_url(bad), "{bad}");
        }
        assert!(is_sns_url(
            "https://sns.us-east-1.amazonaws.com/?Action=ConfirmSubscription&Token=x"
        ));
        assert!(!is_sns_url(
            "https://example.com/?Action=ConfirmSubscription"
        ));
    }

    #[test]
    fn expired_certificate_is_rejected() {
        let far_future = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000_000_000);
        assert!(matches!(
            public_key_from_pem(CERT.as_bytes(), far_future),
            Err(SnsError::BadCert(_))
        ));
        assert!(matches!(
            public_key_from_pem(b"garbage", SystemTime::now()),
            Err(SnsError::BadCert(_))
        ));
    }

    #[tokio::test]
    async fn untrusted_cert_url_fails_before_fetch() {
        let mut m = SnsMessage::parse(NOTIFICATION_V2).unwrap();
        m.signing_cert_url = "https://attacker.example.com/cert.pem".into();
        assert_eq!(verify(&m).await, Err(SnsError::UntrustedCertUrl));
    }

    #[tokio::test]
    async fn cached_certificate_is_used() {
        let mut m = SnsMessage::parse(NOTIFICATION_V2).unwrap();
        // Unique URL so other tests can't interfere; never fetched.
        m.signing_cert_url =
            "https://sns.test-cache-1.amazonaws.com/SimpleNotificationService-test.pem".into();
        cache_key(&m.signing_cert_url, &key());
        verify(&m).await.unwrap();
    }
}
