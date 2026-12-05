//! Outbound HTTP on behalf of users (HTML import, link checks), guarded
//! against SSRF:
//!
//! - only `http`/`https` URLs, no embedded credentials;
//! - the host is resolved once and every address must be public (no
//!   loopback, private, link-local, multicast, unspecified, CGNAT, IPv6 ULA,
//!   or IPv4-mapped/compatible/NAT64 forms of those); the connection is then
//!   pinned to the vetted address so DNS rebinding can't swap it;
//! - redirects are followed manually (max [`MAX_REDIRECTS`]) and every hop is
//!   re-validated;
//! - a total timeout and a body-size cap.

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

/// Resolve the URL's host and return one vetted public socket address.
/// Every resolved address must be public (an attacker-controlled DNS name
/// returning a mix is refused outright).
pub async fn resolve_public(url: &Url) -> Result<SocketAddr, FetchError> {
    let port = url.port_or_known_default().ok_or(FetchError::InvalidUrl)?;
    let addrs: Vec<SocketAddr> = match url.host() {
        Some(Host::Ipv4(ip)) => vec![SocketAddr::new(IpAddr::V4(ip), port)],
        Some(Host::Ipv6(ip)) => vec![SocketAddr::new(IpAddr::V6(ip), port)],
        Some(Host::Domain(d)) => tokio::net::lookup_host((d, port))
            .await
            .map_err(|_| FetchError::Resolve)?
            .collect(),
        None => return Err(FetchError::InvalidUrl),
    };
    if addrs.is_empty() {
        return Err(FetchError::Resolve);
    }
    if addrs.iter().any(|a| is_forbidden_ip(a.ip())) {
        return Err(FetchError::ForbiddenHost);
    }
    Ok(addrs[0])
}

fn client_for(
    url: &Url,
    addr: SocketAddr,
    timeout: Duration,
) -> Result<reqwest::Client, FetchError> {
    let mut b = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(timeout)
        .connect_timeout(timeout)
        .user_agent(concat!("Mailer/", env!("CARGO_PKG_VERSION")));
    if let Some(Host::Domain(d)) = url.host() {
        b = b.resolve(d, addr);
    }
    b.build().map_err(|e| FetchError::Http(e.to_string()))
}

fn map_reqwest(e: reqwest::Error) -> FetchError {
    if e.is_timeout() {
        FetchError::Timeout
    } else {
        FetchError::Http(e.without_url().to_string())
    }
}

/// Send `method` to `raw`, following redirects safely. Returns the final
/// response (status may be non-2xx).
async fn send_guarded(
    method: reqwest::Method,
    raw: &str,
    timeout: Duration,
) -> Result<reqwest::Response, FetchError> {
    let mut url = parse_url(raw)?;
    for _ in 0..=MAX_REDIRECTS {
        let addr = resolve_public(&url).await?;
        let client = client_for(&url, addr, timeout)?;
        let resp = client
            .request(method.clone(), url.clone())
            .send()
            .await
            .map_err(map_reqwest)?;
        if resp.status().is_redirection()
            && let Some(loc) = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
        {
            let next = url.join(loc).map_err(|_| FetchError::InvalidUrl)?;
            url = parse_url(next.as_str())?;
            continue;
        }
        return Ok(resp);
    }
    Err(FetchError::TooManyRedirects)
}

/// POST a JSON body to a public URL (rule webhooks). Redirects are not
/// followed; the destination is resolved and vetted exactly like fetches, and
/// the connection is pinned to the vetted address (no DNS rebinding).
pub async fn post_json(
    raw: &str,
    body: &serde_json::Value,
    timeout: Duration,
) -> Result<u16, FetchError> {
    let url = parse_url(raw)?;
    let addr = resolve_public(&url).await?;
    let client = client_for(&url, addr, timeout)?;
    let resp = client
        .post(url)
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
        let mut resp = send_guarded(reqwest::Method::GET, raw, FETCH_TIMEOUT).await?;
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
        let resp = send_guarded(reqwest::Method::HEAD, raw, timeout).await?;
        let status = resp.status().as_u16();
        if matches!(status, 405 | 501 | 403) {
            let resp = send_guarded(reqwest::Method::GET, raw, timeout).await?;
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
    async fn resolve_rejects_loopback_names() {
        let url = Url::parse("http://127.0.0.1.nip.invalid/").unwrap();
        // Unresolvable → Resolve error (never a request).
        assert!(resolve_public(&url).await.is_err());
        let url = Url::parse("http://[::1]:80/").unwrap();
        assert_eq!(resolve_public(&url).await, Err(FetchError::ForbiddenHost));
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
}
