//! Client IP resolution behind trusted proxies, and the install-wide IP
//! storage policy.
//!
//! `X-Forwarded-For` is honoured only when the direct peer is a trusted
//! proxy (`TRUSTED_PROXIES`: comma-separated CIDRs or addresses; default
//! loopback only). The client is the right-most address that isn't itself
//! a trusted proxy.
//!
//! Only list proxies that **append** the real client address to
//! `X-Forwarded-For`. Next.js forwards a client-supplied header unchanged,
//! so it must never be trusted as the edge: with the default, a Next.js
//! container reaching the API over a network address is treated as the
//! client itself (docker-compose), while in the Helm chart the Gateway
//! appends the client and Next.js reaches the API over 127.0.0.1 in the
//! same Pod.
//!
//! `IP_STORAGE` (`full` | `truncate` | `none`, default `truncate`) decides
//! what is persisted (subscribers, sessions): the full address, the
//! network (IPv4 /24, IPv6 /48), or nothing. Geolocation always uses the
//! full address before it is reduced.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;

use ipnet::IpNet;
use poem::Request;

/// Default trusted proxies: loopback only.
pub const DEFAULT_TRUSTED: &[&str] = &["127.0.0.0/8", "::1/128"];

/// Parse a `TRUSTED_PROXIES` value. Bare addresses become host networks;
/// invalid entries are skipped (and logged).
pub fn parse_trusted(raw: &str) -> Vec<IpNet> {
    raw.split([',', ' ', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| {
            s.parse::<IpNet>()
                .ok()
                .or_else(|| s.parse::<IpAddr>().ok().map(IpNet::from))
                .or_else(|| {
                    tracing::warn!(entry = s, "ignoring invalid TRUSTED_PROXIES entry");
                    None
                })
        })
        .collect()
}

static TRUSTED: LazyLock<Vec<IpNet>> = LazyLock::new(|| match std::env::var("TRUSTED_PROXIES") {
    Ok(v) if !v.trim().is_empty() => parse_trusted(&v),
    _ => parse_trusted(&DEFAULT_TRUSTED.join(",")),
});

fn normalize(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

fn is_trusted(ip: IpAddr, trusted: &[IpNet]) -> bool {
    let ip = normalize(ip);
    trusted.iter().any(|n| n.contains(&ip))
}

/// The client address given the socket peer and `X-Forwarded-For`.
pub fn resolve(peer: Option<IpAddr>, xff: Option<&str>, trusted: &[IpNet]) -> Option<IpAddr> {
    let peer = peer.map(normalize);
    if !peer.is_some_and(|p| is_trusted(p, trusted)) {
        return peer;
    }
    let hops: Vec<IpAddr> = xff
        .unwrap_or("")
        .split(',')
        .filter_map(|h| h.trim().parse::<IpAddr>().ok())
        .map(normalize)
        .collect();
    hops.iter()
        .rev()
        .find(|h| !is_trusted(**h, trusted))
        .or_else(|| hops.first())
        .copied()
        .or(peer)
}

/// Client IP of a request (see the module docs). The one helper used by
/// GraphQL, rate limiting, subscribe forms and tracking.
pub fn client_ip(req: &Request) -> Option<String> {
    let peer = req.remote_addr().as_socket_addr().map(|a| a.ip());
    let xff = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok());
    resolve(peer, xff, &TRUSTED).map(|ip| ip.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpStorage {
    Full,
    Truncate,
    None,
}

impl IpStorage {
    pub fn parse(v: &str) -> Self {
        match v.trim().to_ascii_lowercase().as_str() {
            "full" => Self::Full,
            "none" | "off" => Self::None,
            _ => Self::Truncate,
        }
    }

    pub fn from_env() -> Self {
        static MODE: LazyLock<IpStorage> =
            LazyLock::new(|| IpStorage::parse(&std::env::var("IP_STORAGE").unwrap_or_default()));
        *MODE
    }

    /// What to persist for `ip` under this policy.
    pub fn apply(self, ip: &str) -> Option<String> {
        let ip = ip.trim();
        match self {
            Self::None => None,
            Self::Full => Some(ip.to_string()).filter(|s| !s.is_empty()),
            Self::Truncate => ip.parse::<IpAddr>().ok().map(|a| truncate(a).to_string()),
        }
    }
}

/// IPv4 → /24, IPv6 → /48 network address.
pub fn truncate(ip: IpAddr) -> IpAddr {
    match normalize(ip) {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            IpAddr::V4(Ipv4Addr::new(a, b, c, 0))
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], 0, 0, 0, 0, 0))
        }
    }
}

/// Apply the install's `IP_STORAGE` policy.
pub fn store_ip(ip: Option<&str>) -> Option<String> {
    ip.and_then(|i| IpStorage::from_env().apply(i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn trusted_parsing() {
        let t = parse_trusted("10.0.0.0/8, 192.0.2.7 ;fd00::/8 bogus,,");
        assert_eq!(t.len(), 3);
        assert!(is_trusted(ip("10.1.2.3"), &t));
        assert!(is_trusted(ip("192.0.2.7"), &t));
        assert!(!is_trusted(ip("192.0.2.8"), &t));
        assert!(is_trusted(ip("fd12::1"), &t));
        assert!(parse_trusted("").is_empty());
        let d = parse_trusted(&DEFAULT_TRUSTED.join(","));
        assert_eq!(d.len(), DEFAULT_TRUSTED.len());
        assert!(is_trusted(ip("::ffff:127.0.0.1"), &d));
    }

    #[test]
    fn default_trusts_loopback_only() {
        let d = parse_trusted(&DEFAULT_TRUSTED.join(","));
        assert!(is_trusted(ip("127.0.0.1"), &d) && is_trusted(ip("::1"), &d));
        for private in [
            "10.0.0.5",
            "172.18.0.3",
            "192.168.1.2",
            "100.64.0.1",
            "fd00::1",
        ] {
            assert!(!is_trusted(ip(private), &d), "{private}");
        }
        // docker-compose: Next.js (a private peer) forwards a client-made
        // header verbatim; the peer is used instead.
        assert_eq!(
            resolve(Some(ip("172.18.0.3")), Some("1.2.3.4"), &d),
            Some(ip("172.18.0.3"))
        );
        // Helm: the Gateway appended the real client, Next.js forwarded the
        // header to the API over loopback; a spoofed left-most hop is ignored.
        assert_eq!(
            resolve(Some(ip("127.0.0.1")), Some("6.6.6.6, 203.0.113.4"), &d),
            Some(ip("203.0.113.4"))
        );
    }

    #[test]
    fn forwarded_for_only_from_trusted_peers() {
        let t = parse_trusted("127.0.0.0/8,::1/128,10.0.0.0/8,192.168.0.0/16");
        // Direct untrusted peer: header ignored (spoofing).
        assert_eq!(
            resolve(Some(ip("198.51.100.9")), Some("1.2.3.4"), &t),
            Some(ip("198.51.100.9"))
        );
        // Trusted proxy: right-most untrusted hop wins.
        assert_eq!(
            resolve(
                Some(ip("10.0.0.5")),
                Some("6.6.6.6, 203.0.113.4, 10.0.0.9"),
                &t
            ),
            Some(ip("203.0.113.4"))
        );
        // All hops trusted: the left-most one.
        assert_eq!(
            resolve(Some(ip("127.0.0.1")), Some("192.168.1.2, 10.0.0.1"), &t),
            Some(ip("192.168.1.2"))
        );
        // Trusted peer without header, or garbage header.
        assert_eq!(
            resolve(Some(ip("127.0.0.1")), None, &t),
            Some(ip("127.0.0.1"))
        );
        assert_eq!(
            resolve(Some(ip("127.0.0.1")), Some("nope"), &t),
            Some(ip("127.0.0.1"))
        );
        assert_eq!(resolve(None, Some("1.2.3.4"), &t), None);
    }

    #[test]
    fn truncation() {
        assert_eq!(truncate(ip("203.0.113.77")), ip("203.0.113.0"));
        assert_eq!(
            truncate(ip("2001:db8:abcd:12:1:2:3:4")),
            ip("2001:db8:abcd::")
        );
        assert_eq!(truncate(ip("::ffff:198.51.100.200")), ip("198.51.100.0"));
        assert_eq!(
            IpStorage::Truncate.apply("203.0.113.77").as_deref(),
            Some("203.0.113.0")
        );
        assert_eq!(IpStorage::Truncate.apply("garbage"), None);
        assert_eq!(
            IpStorage::Full.apply(" 203.0.113.77 ").as_deref(),
            Some("203.0.113.77")
        );
        assert_eq!(IpStorage::None.apply("203.0.113.77"), None);
        assert_eq!(IpStorage::parse("FULL"), IpStorage::Full);
        assert_eq!(IpStorage::parse("none"), IpStorage::None);
        assert_eq!(IpStorage::parse(""), IpStorage::Truncate);
    }
}
