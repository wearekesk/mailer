//! User-Agent classification for open/click tracking, plus the bot and
//! Apple Mail Privacy Protection (MPP) rules.
//!
//! The maintained UA crates (`woothee`, `uaparser`) target browsers and miss
//! the mail clients and image proxies that matter here (Gmail's
//! `GoogleImageProxy`, Outlook desktop, Apple Mail's bare WebKit UA, Yahoo's
//! proxy), so this is a small, table-driven classifier with unit tests.
//!
//! Machine-traffic rules ([`classify`]):
//! - **MPP**: the UA is exactly `Mozilla/5.0` (what Apple's proxy sends), or
//!   an Apple-network (`17.0.0.0/8`) fetch with a WebKit UA that names no
//!   browser.
//! - **Bot**: `HEAD` requests (link scanners probing the redirect), known
//!   security-scanner / crawler / HTTP-library UAs, an empty UA, or an event
//!   within [`BOT_WINDOW_SECS`] of the send (no human opens that fast).

use std::net::IpAddr;

/// Events this close to the send are treated as automated.
pub const BOT_WINDOW_SECS: i64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DeviceKind {
    Desktop,
    Mobile,
    Tablet,
    Unknown,
}

impl DeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Mobile => "mobile",
            Self::Tablet => "tablet",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_db(v: Option<&str>) -> Self {
        match v.unwrap_or("") {
            "desktop" => Self::Desktop,
            "mobile" => Self::Mobile,
            "tablet" => Self::Tablet,
            _ => Self::Unknown,
        }
    }
}

/// What we know about the request that produced an open or click.
#[derive(Debug, Clone, Default)]
pub struct RequestInfo {
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    /// `HEAD` rather than `GET`.
    pub is_head: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub device: DeviceKind,
    pub client: String,
    pub is_bot: bool,
    pub is_mpp: bool,
}

impl Classification {
    pub fn is_machine(&self) -> bool {
        self.is_bot || self.is_mpp
    }
}

/// Substrings (lower-case) of security scanners, crawlers, link-preview
/// fetchers and HTTP libraries.
const BOT_MARKERS: &[&str] = &[
    "bot",
    "crawler",
    "spider",
    "slurp",
    "scanner",
    "preview",
    "barracuda",
    "mimecast",
    "proofpoint",
    "messagelabs",
    "symantec",
    "forcepoint",
    "trendmicro",
    "fortiguard",
    "fortinet",
    "sophos",
    "ironport",
    "zscaler",
    "paloalto",
    "checkpoint",
    "safelinks",
    "urldefense",
    "virustotal",
    "headlesschrome",
    "phantomjs",
    "python-requests",
    "python-urllib",
    "aiohttp",
    "httpx",
    "curl/",
    "wget/",
    "go-http-client",
    "java/",
    "okhttp",
    "libwww",
    "apache-httpclient",
    "node-fetch",
    "axios/",
    "postmanruntime",
    "microsoft office existence discovery",
];

/// Mail clients / proxies, checked before browsers (first match wins).
const CLIENTS: &[(&str, &str)] = &[
    ("googleimageproxy", "Gmail"),
    ("yahoomailproxy", "Yahoo Mail"),
    ("ymailproxy", "Yahoo Mail"),
    ("outlook-ios", "Outlook"),
    ("outlook-android", "Outlook"),
    ("microsoft outlook", "Outlook"),
    ("ms-office", "Outlook"),
    ("msoffice", "Outlook"),
    ("thunderbird", "Thunderbird"),
    ("airmail", "Airmail"),
    ("spark", "Spark"),
    ("edg/", "Edge"),
    ("edge/", "Edge"),
    ("opr/", "Opera"),
    ("opera", "Opera"),
    ("samsungbrowser", "Samsung Internet"),
    ("firefox/", "Firefox"),
    ("fxios", "Firefox"),
    ("crios", "Chrome"),
    ("chrome/", "Chrome"),
];

fn device_of(ua: &str) -> DeviceKind {
    if ua.contains("ipad") || ua.contains("tablet") || ua.contains("kindle") {
        DeviceKind::Tablet
    } else if ua.contains("android") {
        if ua.contains("mobile") {
            DeviceKind::Mobile
        } else {
            DeviceKind::Tablet
        }
    } else if ua.contains("iphone")
        || ua.contains("ipod")
        || ua.contains("mobile")
        || ua.contains("windows phone")
    {
        DeviceKind::Mobile
    } else if ua.contains("windows")
        || ua.contains("macintosh")
        || ua.contains("mac os x")
        || ua.contains("x11")
        || ua.contains("cros")
        || ua.contains("linux")
    {
        DeviceKind::Desktop
    } else {
        DeviceKind::Unknown
    }
}

fn client_of(ua: &str) -> String {
    if ua.trim().is_empty() {
        return "Unknown".into();
    }
    if let Some((_, name)) = CLIENTS.iter().find(|(m, _)| ua.contains(m)) {
        return (*name).into();
    }
    let apple = ua.contains("iphone")
        || ua.contains("ipad")
        || ua.contains("macintosh")
        || ua.contains("mac os x");
    if ua.contains("safari/") && ua.contains("version/") {
        return "Safari".into();
    }
    // Apple Mail renders with a bare WebKit UA (no Safari/Version tokens).
    if apple && ua.contains("applewebkit") {
        return "Apple Mail".into();
    }
    if ua.trim() == "mozilla/5.0" {
        return "Apple Mail".into();
    }
    "Other".into()
}

fn is_apple_ip(ip: &str) -> bool {
    match ip.trim().parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.octets()[0] == 17,
        _ => false,
    }
}

/// Apple Mail Privacy Protection proxy fetch.
pub fn is_mpp(user_agent: &str, ip: Option<&str>) -> bool {
    let ua = user_agent.trim();
    if ua == "Mozilla/5.0" {
        return true;
    }
    let lower = ua.to_ascii_lowercase();
    ip.is_some_and(is_apple_ip)
        && lower.starts_with("mozilla/5.0")
        && lower.contains("applewebkit")
        && !lower.contains("safari/")
        && !lower.contains("chrome/")
}

/// Security scanner, crawler or HTTP library (or no UA at all).
pub fn is_bot_ua(user_agent: &str) -> bool {
    let lower = user_agent.trim().to_ascii_lowercase();
    lower.is_empty() || BOT_MARKERS.iter().any(|m| lower.contains(m))
}

/// `true` when the event happened within [`BOT_WINDOW_SECS`] of the send.
pub fn too_soon_after_send(sent_at: Option<i64>, event_at: i64) -> bool {
    sent_at.is_some_and(|s| event_at >= s && event_at - s <= BOT_WINDOW_SECS)
}

/// Classify a tracking request. `sent_at` is when the message went out (if
/// known), `event_at` when the request arrived (epoch seconds).
pub fn classify(req: &RequestInfo, sent_at: Option<i64>, event_at: i64) -> Classification {
    let ua = req.user_agent.as_deref().unwrap_or("");
    let lower = ua.to_ascii_lowercase();
    let is_mpp = is_mpp(ua, req.ip.as_deref());
    let is_bot =
        !is_mpp && (req.is_head || is_bot_ua(ua) || too_soon_after_send(sent_at, event_at));
    let proxy = lower.contains("googleimageproxy") || lower.contains("yahoomailproxy");
    Classification {
        device: if is_mpp || proxy {
            DeviceKind::Unknown
        } else {
            device_of(&lower)
        },
        client: client_of(&lower),
        is_bot,
        is_mpp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ua(s: &str) -> RequestInfo {
        RequestInfo {
            user_agent: Some(s.into()),
            ip: Some("203.0.113.7".into()),
            is_head: false,
        }
    }

    const IPHONE_MAIL: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148";
    const IPAD_MAIL: &str = "Mozilla/5.0 (iPad; CPU OS 16_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148";
    const MAC_MAIL: &str =
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)";
    const GMAIL: &str =
        "Mozilla/5.0 (Windows NT 5.1; rv:11.0) Gecko Firefox/11.0 (via ggpht.com GoogleImageProxy)";
    const OUTLOOK: &str = "Mozilla/4.0 (compatible; ms-office; MSOffice 16)";
    const CHROME_WIN: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
    const ANDROID_CHROME: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Mobile Safari/537.36";
    const ANDROID_TABLET: &str = "Mozilla/5.0 (Linux; Android 13; SM-X700) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
    const SAFARI_MAC: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_4) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15";
    const EDGE: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36 Edg/124.0.2478.80";
    const THUNDERBIRD: &str =
        "Mozilla/5.0 (X11; Linux x86_64; rv:115.0) Gecko/20100101 Thunderbird/115.10.1";
    const FIREFOX: &str =
        "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0";

    #[test]
    fn devices_and_clients() {
        let cases = [
            (IPHONE_MAIL, DeviceKind::Mobile, "Apple Mail"),
            (IPAD_MAIL, DeviceKind::Tablet, "Apple Mail"),
            (MAC_MAIL, DeviceKind::Desktop, "Apple Mail"),
            (GMAIL, DeviceKind::Unknown, "Gmail"),
            (OUTLOOK, DeviceKind::Unknown, "Outlook"),
            (CHROME_WIN, DeviceKind::Desktop, "Chrome"),
            (ANDROID_CHROME, DeviceKind::Mobile, "Chrome"),
            (ANDROID_TABLET, DeviceKind::Tablet, "Chrome"),
            (SAFARI_MAC, DeviceKind::Desktop, "Safari"),
            (EDGE, DeviceKind::Desktop, "Edge"),
            (THUNDERBIRD, DeviceKind::Desktop, "Thunderbird"),
            (FIREFOX, DeviceKind::Desktop, "Firefox"),
            ("SomethingElse/1.0", DeviceKind::Unknown, "Other"),
        ];
        for (u, device, client) in cases {
            let c = classify(&ua(u), None, 1_000);
            assert_eq!(c.device, device, "{u}");
            assert_eq!(c.client, client, "{u}");
            assert!(!c.is_bot && !c.is_mpp, "{u}");
        }
    }

    #[test]
    fn device_kind_round_trip() {
        for d in [
            DeviceKind::Desktop,
            DeviceKind::Mobile,
            DeviceKind::Tablet,
            DeviceKind::Unknown,
        ] {
            assert_eq!(DeviceKind::from_db(Some(d.as_str())), d);
        }
        assert_eq!(DeviceKind::from_db(None), DeviceKind::Unknown);
    }

    #[test]
    fn apple_mpp_rules() {
        // Bare "Mozilla/5.0" from anywhere.
        let c = classify(&ua("Mozilla/5.0"), None, 1_000);
        assert!(c.is_mpp && !c.is_bot);
        assert_eq!(c.device, DeviceKind::Unknown);
        // WebKit without a browser token, from Apple's 17/8 network.
        let r = RequestInfo {
            user_agent: Some(MAC_MAIL.into()),
            ip: Some("17.58.100.1".into()),
            is_head: false,
        };
        assert!(classify(&r, None, 1_000).is_mpp);
        // Same UA from elsewhere is a real Apple Mail open.
        assert!(!classify(&ua(MAC_MAIL), None, 1_000).is_mpp);
        // Safari from Apple's network is not MPP.
        let r = RequestInfo {
            user_agent: Some(SAFARI_MAC.into()),
            ip: Some("17.1.2.3".into()),
            is_head: false,
        };
        assert!(!classify(&r, None, 1_000).is_mpp);
        assert!(!is_mpp(MAC_MAIL, Some("not-an-ip")));
        assert!(!is_mpp(MAC_MAIL, Some("2001:db8::1")));
    }

    #[test]
    fn bot_rules() {
        // HEAD request.
        let mut r = ua(CHROME_WIN);
        r.is_head = true;
        assert!(classify(&r, None, 1_000).is_bot);
        // Scanner / library UAs and empty UA.
        for u in [
            "Mozilla/5.0 (compatible; Barracuda Sentinel)",
            "python-requests/2.31",
            "curl/8.4.0",
            "Go-http-client/1.1",
            "Mozilla/5.0 (compatible; Googlebot/2.1)",
            "Mozilla/5.0 HeadlessChrome/120",
            "",
        ] {
            assert!(classify(&ua(u), None, 1_000).is_bot, "{u:?}");
        }
        assert!(
            classify(
                &RequestInfo {
                    user_agent: None,
                    ..Default::default()
                },
                None,
                0
            )
            .is_bot
        );
        // Within the window of the send.
        assert!(classify(&ua(CHROME_WIN), Some(1_000), 1_002).is_bot);
        assert!(!classify(&ua(CHROME_WIN), Some(1_000), 1_003).is_bot);
        // Clock skew (event "before" the send) isn't flagged.
        assert!(!classify(&ua(CHROME_WIN), Some(1_000), 990).is_bot);
        // MPP is not double-counted as a bot.
        let c = classify(&ua("Mozilla/5.0"), Some(1_000), 1_000);
        assert!(c.is_mpp && !c.is_bot && c.is_machine());
    }
}
