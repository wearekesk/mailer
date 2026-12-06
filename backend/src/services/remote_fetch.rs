//! Outbound HTTP on behalf of users (HTML import, link checks, rule
//! webhooks), built on shared `reqwest` clients hardened against SSRF:
//!
//! - only `http`/`https` URLs, no embedded credentials, no `localhost` /
//!   `*.internal` names and no non-public IP literals ([`parse_url`]);
//! - DNS goes through [`PublicOnlyResolver`]: if any resolved address is
//!   non-public (loopback, private, link-local, multicast, CGNAT, ULA,
//!   IPv4-mapped forms, …) the lookup fails, so reqwest never connects to it.
//!   Because the check happens inside the connector, it also covers every
//!   redirect hop and DNS rebinding between hops;
//! - reqwest's redirect policy re-validates each hop's URL shape (max
//!   [`MAX_REDIRECTS`]); webhooks never follow redirects;
//! - per-request timeouts and a body-size cap.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use url::{Host, Url};

use crate::utils::errors::{AppError, AppResult};

pub const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_REDIRECTS: usize = 5;

/// Why a URL was refused or a request failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    #[error("Only http and https URLs are allowed")]
    Scheme,
    #[error("Invalid URL")]
    InvalidUrl,
    #[error("This host is not allowed")]
    ForbiddenHost,
    #[error("Could not resolve host")]
    Resolve,
    #[error("Too many redirects")]
    TooManyRedirects,
    #[error("Response is too large")]
    TooLarge,
    #[error("Request timed out")]
    Timeout,
    #[error("Request failed: {0}")]
    Http(String),
}

impl FetchError {
    pub fn into_validation(self, field: &str) -> AppError {
        AppError::validation(field, self.to_string())
    }
}

/// True for addresses an outbound request must never reach.
pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_v4(v4),
        IpAddr::V6(v6) => is_forbidden_v6(v6),
    }
}

fn is_forbidden_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_documentation()
        || o[0] == 0 // 0.0.0.0/8 "this network"
        || (o[0] == 100 && (o[1] & 0xc0) == 64) // 100.64.0.0/10 CGNAT
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24 IETF
        || (o[0] == 198 && (o[1] & 0xfe) == 18) // 198.18.0.0/15 benchmarking
        || o[0] >= 240 // 240.0.0.0/4 reserved
}

fn is_forbidden_v6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return true;
    }
    let seg = ip.segments();
    // Embedded IPv4: mapped ::ffff:a.b.c.d, compatible ::a.b.c.d,
    // NAT64 64:ff9b::a.b.c.d — judge by the inner address.
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_forbidden_v4(v4);
    }
    if seg[..6] == [0, 0, 0, 0, 0, 0] {
        return is_forbidden_v4(Ipv4Addr::from(((seg[6] as u32) << 16) | seg[7] as u32));
    }
    if seg[0] == 0x64 && seg[1] == 0xff9b && seg[2..6] == [0, 0, 0, 0] {
        return is_forbidden_v4(Ipv4Addr::from(((seg[6] as u32) << 16) | seg[7] as u32));
    }
    // 6to4 2002:a.b.c.d::/48
    if seg[0] == 0x2002 {
        return is_forbidden_v4(Ipv4Addr::from(((seg[1] as u32) << 16) | seg[2] as u32));
    }
    (seg[0] & 0xfe00) == 0xfc00 // fc00::/7 unique local
        || (seg[0] & 0xffc0) == 0xfe80 // fe80::/10 link-local
        || (seg[0] & 0xffc0) == 0xfec0 // fec0::/10 site-local (deprecated)
        || (seg[0] == 0x2001 && seg[1] == 0x0db8) // documentation
}

/// Parse and validate the shape of a user-supplied URL.
pub fn parse_url(raw: &str) -> Result<Url, FetchError> {
    let url = Url::parse(raw.trim()).map_err(|_| FetchError::InvalidUrl)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(FetchError::Scheme);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(FetchError::InvalidUrl);
    }
    match url.host() {
        None => Err(FetchError::InvalidUrl),
        Some(Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            if d == "localhost" || d.ends_with(".localhost") || d.ends_with(".internal") {
                Err(FetchError::ForbiddenHost)
            } else {
                Ok(url)
            }
        }
        Some(Host::Ipv4(ip)) if is_forbidden_v4(ip) => Err(FetchError::ForbiddenHost),
        Some(Host::Ipv6(ip)) if is_forbidden_v6(ip) => Err(FetchError::ForbiddenHost),
        Some(_) => Ok(url),
    }
}

/// The resolver error raised for non-public destinations.
#[derive(Debug)]
struct ForbiddenDestination;

impl std::fmt::Display for ForbiddenDestination {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("destination resolves to a non-public address")
    }
}

impl std::error::Error for ForbiddenDestination {}

/// DNS resolver that refuses names resolving to any non-public address.
/// Refusing the whole name (rather than filtering) stops attacker DNS from
/// mixing a public and a private record.
#[derive(Debug, Default, Clone, Copy)]
pub struct PublicOnlyResolver;

impl reqwest::dns::Resolve for PublicOnlyResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let addrs: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            if addrs.is_empty() || addrs.iter().any(|a| is_forbidden_ip(a.ip())) {
                return Err(Box::new(ForbiddenDestination) as _);
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .dns_resolver(PublicOnlyResolver)
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("Mailer/", env!("CARGO_PKG_VERSION")))
}

/// Client for user-supplied URLs: follows up to [`MAX_REDIRECTS`] redirects,
/// re-checking each hop's URL (hostnames are vetted by the resolver).
static FOLLOWING: std::sync::LazyLock<reqwest::Client> = std::sync::LazyLock::new(|| {
    builder()
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS {
                attempt.error(FetchError::TooManyRedirects)
            } else if let Err(e) = parse_url(attempt.url().as_str()) {
                attempt.error(e)
            } else {
                attempt.follow()
            }
        }))
        .build()
        .expect("reqwest client")
});

/// Client that never follows redirects (webhooks).
static NO_REDIRECT: std::sync::LazyLock<reqwest::Client> = std::sync::LazyLock::new(|| {
    builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client")
});

fn map_reqwest(e: reqwest::Error) -> FetchError {
    // Walk the source chain for our own guard errors.
    let mut src: Option<&(dyn std::error::Error + 'static)> = Some(&e);
    while let Some(err) = src {
        if err.is::<ForbiddenDestination>() {
            return FetchError::ForbiddenHost;
        }
        if let Some(f) = err.downcast_ref::<FetchError>() {
            return f.clone();
        }
        src = err.source();
    }
    if e.is_timeout() {
        FetchError::Timeout
    } else if e.is_connect() {
        FetchError::Resolve
    } else {
        FetchError::Http(e.without_url().to_string())
    }
}

async fn send(
    client: &reqwest::Client,
    method: reqwest::Method,
    raw: &str,
    timeout: Duration,
) -> Result<reqwest::Response, FetchError> {
    let url = parse_url(raw)?;
    client
        .request(method, url)
        .timeout(timeout)
        .send()
        .await
        .map_err(map_reqwest)
}

/// POST a JSON body to a public URL (rule webhooks); redirects are not
/// followed. Returns the HTTP status.
pub async fn post_json(
    raw: &str,
    body: &serde_json::Value,
    timeout: Duration,
) -> Result<u16, FetchError> {
    let url = parse_url(raw)?;
    let resp = NO_REDIRECT
        .post(url)
        .timeout(timeout)
        .json(body)
        .send()
        .await
        .map_err(map_reqwest)?;
    Ok(resp.status().as_u16())
}

/// A fetched text document.
#[derive(Debug, Clone)]
pub struct FetchedText {
    pub status: u16,
    pub body: String,
}

/// GET `raw` and return its body as text (lossy UTF-8), capped at
/// `max_bytes`, within [`FETCH_TIMEOUT`] overall.
pub async fn fetch_text(raw: &str, max_bytes: usize) -> Result<FetchedText, FetchError> {
    let fut = async {
        let mut resp = send(&FOLLOWING, reqwest::Method::GET, raw, FETCH_TIMEOUT).await?;
        if resp
            .content_length()
            .is_some_and(|n| n as usize > max_bytes)
        {
            return Err(FetchError::TooLarge);
        }
        let status = resp.status().as_u16();
        let mut buf: Vec<u8> = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(map_reqwest)? {
            if buf.len() + chunk.len() > max_bytes {
                return Err(FetchError::TooLarge);
            }
            buf.extend_from_slice(&chunk);
        }
        Ok(FetchedText {
            status,
            body: String::from_utf8_lossy(&buf).into_owned(),
        })
    };
    tokio::time::timeout(FETCH_TIMEOUT, fut)
        .await
        .map_err(|_| FetchError::Timeout)?
}

/// Probe a link: HEAD, falling back to GET when HEAD is rejected. Returns
/// the final HTTP status.
pub async fn probe(raw: &str, timeout: Duration) -> Result<u16, FetchError> {
    let fut = async {
        let resp = send(&FOLLOWING, reqwest::Method::HEAD, raw, timeout).await?;
        let status = resp.status().as_u16();
        if matches!(status, 405 | 501 | 403) {
            let resp = send(&FOLLOWING, reqwest::Method::GET, raw, timeout).await?;
            return Ok(resp.status().as_u16());
        }
        Ok(status)
    };
    tokio::time::timeout(timeout * 2, fut)
        .await
        .map_err(|_| FetchError::Timeout)?
}

/// Convenience for services: fetch an HTML document for import.
pub async fn fetch_html_for_import(raw: &str, field: &str) -> AppResult<String> {
    let page = fetch_text(raw, MAX_BODY_BYTES)
        .await
        .map_err(|e| e.into_validation(field))?;
    if !(200..300).contains(&page.status) {
        return Err(AppError::validation(
            field,
            format!("The URL returned HTTP {}", page.status),
        ));
    }
    if page.body.trim().is_empty() {
        return Err(AppError::validation(
            field,
            "The URL returned an empty page",
        ));
    }
    Ok(page.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4(s: &str) -> bool {
        is_forbidden_ip(s.parse().unwrap())
    }

    #[test]
    fn forbidden_ipv4() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "0.1.2.3",
            "100.64.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "198.18.0.1",
            "240.0.0.1",
        ] {
            assert!(v4(ip), "{ip} should be forbidden");
        }
        for ip in ["8.8.8.8", "1.1.1.1", "93.184.216.34", "100.128.0.1"] {
            assert!(!v4(ip), "{ip} should be allowed");
        }
    }

    #[test]
    fn forbidden_ipv6() {
        for ip in [
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
            "::127.0.0.1",
            "64:ff9b::10.0.0.1",
            "2002:7f00:1::",
            "2001:db8::1",
        ] {
            assert!(v4(ip), "{ip} should be forbidden");
        }
        for ip in ["2606:4700:4700::1111", "::ffff:8.8.8.8", "2001:4860::8888"] {
            assert!(!v4(ip), "{ip} should be allowed");
        }
    }

    #[test]
    fn url_shape() {
        assert_eq!(parse_url("ftp://example.com/x"), Err(FetchError::Scheme));
        assert_eq!(parse_url("file:///etc/passwd"), Err(FetchError::Scheme));
        assert_eq!(parse_url("javascript:alert(1)"), Err(FetchError::Scheme));
        assert_eq!(parse_url("not a url"), Err(FetchError::InvalidUrl));
        assert_eq!(
            parse_url("http://user:pw@example.com/"),
            Err(FetchError::InvalidUrl)
        );
        assert_eq!(
            parse_url("http://localhost:8080/"),
            Err(FetchError::ForbiddenHost)
        );
        assert_eq!(
            parse_url("http://127.0.0.1/"),
            Err(FetchError::ForbiddenHost)
        );
        assert_eq!(parse_url("http://[::1]/"), Err(FetchError::ForbiddenHost));
        assert_eq!(
            parse_url("http://[::ffff:7f00:1]/"),
            Err(FetchError::ForbiddenHost)
        );
        // Decimal / hex IPv4 forms are normalised by the URL parser.
        assert_eq!(
            parse_url("http://2130706433/"),
            Err(FetchError::ForbiddenHost)
        );
        assert_eq!(
            parse_url("http://0x7f.0.0.1/"),
            Err(FetchError::ForbiddenHost)
        );
        assert!(parse_url("https://example.com/newsletter.html").is_ok());
    }

    #[tokio::test]
    async fn resolver_refuses_names_pointing_inside() {
        use reqwest::dns::Resolve;
        // `localhost` resolves to loopback: the resolver must refuse it, so a
        // hostname (e.g. a redirect target or rebinding DNS) can never reach
        // an internal address.
        let name: reqwest::dns::Name = "localhost".parse().unwrap();
        let err = PublicOnlyResolver
            .resolve(name)
            .await
            .err()
            .expect("refused");
        assert!(err.is::<ForbiddenDestination>());
    }

    #[tokio::test]
    async fn fetch_refuses_private_targets() {
        assert_eq!(
            fetch_text("http://169.254.169.254/latest/meta-data", 1024)
                .await
                .unwrap_err(),
            FetchError::ForbiddenHost
        );
        assert_eq!(
            fetch_text("http://10.0.0.1/", 1024).await.unwrap_err(),
            FetchError::ForbiddenHost
        );
    }

    /// Needs network: `cargo test -- --ignored remote_fetch`.
    #[tokio::test]
    #[ignore]
    async fn fetches_public_page_and_follows_redirects() {
        let page = fetch_text("http://example.com/", 1 << 20).await.unwrap();
        assert_eq!(page.status, 200);
        assert!(page.body.contains("Example Domain"));
        // http→https style redirect chain on a public host
        assert_eq!(
            probe("http://github.com/", Duration::from_secs(10))
                .await
                .unwrap(),
            200
        );
    }
}
