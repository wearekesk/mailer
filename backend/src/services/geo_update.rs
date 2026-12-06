//! Automatic GeoIP database updates (spawned by the scheduler).
//!
//! Once a day (and shortly after boot) it checks the vendor for a newer
//! database and, when there is one, downloads it, verifies that it opens,
//! writes it next to the active file and swaps it in atomically (the
//! previous file is kept as `<name>.prev`), then hot-swaps the in-memory
//! reader ([`geo::install`]).
//!
//! Sources (fixed vendor URLs only):
//! - default: **DB-IP IP to City Lite** (monthly, no key, CC BY 4.0 — the UI
//!   must show [`geo::ATTRIBUTION`]):
//!   `https://download.db-ip.com/free/dbip-city-lite-YYYY-MM.mmdb.gz`
//! - with `MAXMIND_ACCOUNT_ID` + `MAXMIND_LICENSE_KEY`: **MaxMind
//!   GeoLite2-City** from `https://download.maxmind.com/geoip/databases/
//!   GeoLite2-City/download?suffix=tar.gz` (HTTP basic auth).
//!
//! `GEOIP_AUTO_UPDATE=false` disables the task. The target path is
//! `geo::db_path()` (`GEOIP_DB` overrides `$GEOIP_DIR/geoip.mmdb`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{Datelike, TimeZone, Utc};

use crate::services::geo::{self, GeoDb};

/// Largest compressed download accepted.
pub const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;
/// Largest decompressed database accepted.
pub const MAX_DB_BYTES: u64 = 512 * 1024 * 1024;
const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(60);

const MAXMIND_URL: &str =
    "https://download.maxmind.com/geoip/databases/GeoLite2-City/download?suffix=tar.gz";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    DbIpLite,
    MaxMind {
        account_id: String,
        license_key: String,
    },
}

impl Source {
    pub fn from_env() -> Self {
        let get = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        match (get("MAXMIND_ACCOUNT_ID"), get("MAXMIND_LICENSE_KEY")) {
            (Some(account_id), Some(license_key)) => Self::MaxMind {
                account_id,
                license_key,
            },
            _ => Self::DbIpLite,
        }
    }

    fn auth(&self) -> Option<(String, String)> {
        match self {
            Self::MaxMind {
                account_id,
                license_key,
            } => Some((account_id.clone(), license_key.clone())),
            Self::DbIpLite => None,
        }
    }
}

/// DB-IP Lite URL for a month.
pub fn dbip_url(year: i32, month: u32) -> String {
    format!("https://download.db-ip.com/free/dbip-city-lite-{year:04}-{month:02}.mmdb.gz")
}

/// `(year, month)` of `epoch`, and of the month before.
fn month_of(epoch: i64) -> (i32, u32) {
    let d = Utc
        .timestamp_opt(epoch, 0)
        .single()
        .unwrap_or_else(Utc::now);
    (d.year(), d.month())
}

fn prev_month((y, m): (i32, u32)) -> (i32, u32) {
    if m == 1 { (y - 1, 12) } else { (y, m - 1) }
}

/// HTTP access, mockable in tests.
#[async_trait]
pub trait Fetcher: Send + Sync {
    /// `Last-Modified` (epoch seconds) of `url`, if the server reports it.
    async fn last_modified(
        &self,
        url: &str,
        auth: Option<(String, String)>,
    ) -> anyhow::Result<Option<i64>>;
    /// Body of `url`; `None` on 404 (e.g. this month's file not yet out).
    async fn get(
        &self,
        url: &str,
        auth: Option<(String, String)>,
    ) -> anyhow::Result<Option<Vec<u8>>>;
}

/// Decompress a downloaded file into the `.mmdb` image.
pub fn unpack(source: &Source, body: &[u8]) -> anyhow::Result<Vec<u8>> {
    let gz = flate2::read::GzDecoder::new(body);
    let mut out = Vec::new();
    match source {
        Source::DbIpLite => {
            gz.take(MAX_DB_BYTES + 1).read_to_end(&mut out)?;
        }
        Source::MaxMind { .. } => {
            let mut archive = tar::Archive::new(gz);
            let mut found = false;
            for entry in archive.entries()? {
                let entry = entry?;
                let is_mmdb = entry
                    .path()?
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("mmdb"));
                if is_mmdb {
                    entry.take(MAX_DB_BYTES + 1).read_to_end(&mut out)?;
                    found = true;
                    break;
                }
            }
            anyhow::ensure!(found, "no .mmdb file in the archive");
        }
    }
    anyhow::ensure!(
        (out.len() as u64) <= MAX_DB_BYTES,
        "database larger than {MAX_DB_BYTES} bytes"
    );
    Ok(out)
}

/// Write `image` (already verified) to `path` atomically, keeping the
/// previous file as `<path>.prev`.
pub fn swap_file(path: &Path, image: &[u8]) -> anyhow::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = with_suffix(path, "download");
    std::fs::write(&tmp, image)?;
    if path.exists() {
        std::fs::rename(path, with_suffix(path, "prev"))?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".");
    s.push(suffix);
    PathBuf::from(s)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    UpToDate,
    /// Nothing published yet for the period.
    NotAvailable,
    Updated {
        database_type: String,
        build_epoch: u64,
    },
}

/// One update check against `source`, writing to `path` and installing the
/// new reader. `now` is the current epoch; `current_build` the build epoch
/// of the active database (`None` when there is none).
pub async fn check(
    fetcher: &dyn Fetcher,
    source: &Source,
    path: &Path,
    current_build: Option<u64>,
    now: i64,
) -> anyhow::Result<Outcome> {
    let body = match source {
        Source::DbIpLite => {
            let this = month_of(now);
            if current_build.is_some_and(|b| month_of(b as i64) >= this) {
                return Ok(Outcome::UpToDate);
            }
            match fetcher.get(&dbip_url(this.0, this.1), None).await? {
                Some(b) => b,
                // Early in the month: fall back to last month's file when
                // ours is older than that (or missing).
                None => {
                    let prev = prev_month(this);
                    if current_build.is_some_and(|b| month_of(b as i64) >= prev) {
                        return Ok(Outcome::NotAvailable);
                    }
                    match fetcher.get(&dbip_url(prev.0, prev.1), None).await? {
                        Some(b) => b,
                        None => return Ok(Outcome::NotAvailable),
                    }
                }
            }
        }
        Source::MaxMind { .. } => {
            if let (Some(build), Some(modified)) = (
                current_build,
                fetcher.last_modified(MAXMIND_URL, source.auth()).await?,
            ) && modified <= build as i64
            {
                return Ok(Outcome::UpToDate);
            }
            match fetcher.get(MAXMIND_URL, source.auth()).await? {
                Some(b) => b,
                None => return Ok(Outcome::NotAvailable),
            }
        }
    };
    let image = unpack(source, &body)?;
    // Verify before touching the active file.
    let db = GeoDb::from_bytes(image.clone())?;
    if current_build.is_some_and(|b| db.build_epoch <= b) {
        return Ok(Outcome::UpToDate);
    }
    swap_file(path, &image)?;
    let outcome = Outcome::Updated {
        database_type: db.database_type.clone(),
        build_epoch: db.build_epoch,
    };
    geo::install(db);
    Ok(outcome)
}

// ── HTTP ────────────────────────────────────────────────────────────────────

/// Plain reqwest client: fixed vendor URLs, timeouts, size cap, no
/// redirects to other hosts beyond the vendor CDN (reqwest's default
/// limited redirect policy; MaxMind redirects to its R2 storage).
pub struct HttpFetcher {
    client: reqwest::Client,
}

impl HttpFetcher {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(15))
                .timeout(Duration::from_secs(600))
                .redirect(reqwest::redirect::Policy::limited(3))
                .user_agent(concat!("mailer/", env!("CARGO_PKG_VERSION")))
                .build()?,
        })
    }

    fn request(
        &self,
        method: reqwest::Method,
        url: &str,
        auth: Option<(String, String)>,
    ) -> reqwest::RequestBuilder {
        let r = self.client.request(method, url);
        match auth {
            Some((u, p)) => r.basic_auth(u, Some(p)),
            None => r,
        }
    }
}

#[async_trait]
impl Fetcher for HttpFetcher {
    async fn last_modified(
        &self,
        url: &str,
        auth: Option<(String, String)>,
    ) -> anyhow::Result<Option<i64>> {
        let resp = self
            .request(reqwest::Method::HEAD, url, auth)
            .send()
            .await?;
        if !resp.status().is_success() {
            anyhow::bail!("HEAD {url}: HTTP {}", resp.status());
        }
        Ok(resp
            .headers()
            .get(reqwest::header::LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| chrono::DateTime::parse_from_rfc2822(v).ok())
            .map(|d| d.timestamp()))
    }

    async fn get(
        &self,
        url: &str,
        auth: Option<(String, String)>,
    ) -> anyhow::Result<Option<Vec<u8>>> {
        let mut resp = self.request(reqwest::Method::GET, url, auth).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            anyhow::bail!("GET {url}: HTTP {}", resp.status());
        }
        if resp
            .content_length()
            .is_some_and(|n| n > MAX_DOWNLOAD_BYTES)
        {
            anyhow::bail!("download larger than {MAX_DOWNLOAD_BYTES} bytes");
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await? {
            body.extend_from_slice(&chunk);
            anyhow::ensure!(
                (body.len() as u64) <= MAX_DOWNLOAD_BYTES,
                "download larger than {MAX_DOWNLOAD_BYTES} bytes"
            );
        }
        Ok(Some(body))
    }
}

/// `GEOIP_AUTO_UPDATE` (default on).
pub fn enabled() -> bool {
    !matches!(
        std::env::var("GEOIP_AUTO_UPDATE")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "false" | "0" | "no" | "off"
    )
}

/// Spawn the daily update loop (no-op when disabled).
pub fn spawn() {
    if !enabled() {
        tracing::info!("GeoIP auto-update disabled (GEOIP_AUTO_UPDATE=false)");
        return;
    }
    tokio::spawn(async move {
        let fetcher = match HttpFetcher::new() {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!(error = %e, "GeoIP updater disabled: HTTP client failed");
                return;
            }
        };
        tokio::time::sleep(FIRST_CHECK_AFTER).await;
        loop {
            let source = Source::from_env();
            let current = geo::current().map(|d| d.build_epoch);
            match check(
                &fetcher,
                &source,
                &geo::db_path(),
                current,
                Utc::now().timestamp(),
            )
            .await
            {
                Ok(Outcome::Updated {
                    database_type,
                    build_epoch,
                }) => tracing::info!(%database_type, build_epoch, "GeoIP database updated"),
                Ok(o) => tracing::debug!(outcome = ?o, "GeoIP database check"),
                Err(e) => tracing::warn!(error = %e, "GeoIP database update failed"),
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::Write;
    use std::sync::Mutex;

    use crate::services::geo::tests::{CITY, COUNTRY};

    #[derive(Default)]
    struct MockFetcher {
        bodies: HashMap<String, Vec<u8>>,
        last_modified: Option<i64>,
        requests: Mutex<Vec<(String, bool)>>,
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn last_modified(
            &self,
            url: &str,
            auth: Option<(String, String)>,
        ) -> anyhow::Result<Option<i64>> {
            self.requests
                .lock()
                .unwrap()
                .push((format!("HEAD {url}"), auth.is_some()));
            Ok(self.last_modified)
        }
        async fn get(
            &self,
            url: &str,
            auth: Option<(String, String)>,
        ) -> anyhow::Result<Option<Vec<u8>>> {
            self.requests
                .lock()
                .unwrap()
                .push((format!("GET {url}"), auth.is_some()));
            Ok(self.bodies.get(url).cloned())
        }
    }

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    fn tar_gz(name: &str, data: &[u8]) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, "GeoLite2-City_20261201/COPYRIGHT.txt", &b"c"[..])
            .unwrap();
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, name, data).unwrap();
        gz(&b.into_inner().unwrap())
    }

    fn tmp_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mailer-geo-{tag}-{}",
            crate::utils::crypto::random_hex(6)
        ));
        dir.join("geoip.mmdb")
    }

    // 2026-12-15
    const NOW: i64 = 1_797_292_800;

    #[test]
    fn urls_and_months() {
        assert_eq!(
            dbip_url(2026, 3),
            "https://download.db-ip.com/free/dbip-city-lite-2026-03.mmdb.gz"
        );
        assert_eq!(month_of(NOW), (2026, 12));
        assert_eq!(prev_month((2027, 1)), (2026, 12));
    }

    #[tokio::test]
    async fn dbip_download_swaps_and_keeps_previous() {
        let path = tmp_path("dbip");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, COUNTRY).unwrap();
        let f = MockFetcher {
            bodies: HashMap::from([(dbip_url(2026, 12), gz(CITY))]),
            ..Default::default()
        };
        // Active DB from an older month (fixture build epoch is 2025-12).
        let out = check(&f, &Source::DbIpLite, &path, Some(1_700_000_000), NOW)
            .await
            .unwrap();
        assert!(matches!(out, Outcome::Updated { .. }));
        assert_eq!(std::fs::read(&path).unwrap(), CITY);
        assert_eq!(std::fs::read(with_suffix(&path, "prev")).unwrap(), COUNTRY);
        assert!(!with_suffix(&path, "download").exists());
        assert_eq!(geo::current().unwrap().kind, geo::DbKind::City);
        // Already this month's build → no request at all.
        let f2 = MockFetcher::default();
        let out = check(&f2, &Source::DbIpLite, &path, Some(NOW as u64), NOW)
            .await
            .unwrap();
        assert_eq!(out, Outcome::UpToDate);
        assert!(f2.requests.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[tokio::test]
    async fn dbip_falls_back_to_previous_month_and_rejects_bad_files() {
        let path = tmp_path("dbip-prev");
        let f = MockFetcher {
            bodies: HashMap::from([(dbip_url(2026, 11), gz(CITY))]),
            ..Default::default()
        };
        let out = check(&f, &Source::DbIpLite, &path, None, NOW)
            .await
            .unwrap();
        assert!(matches!(out, Outcome::Updated { .. }));
        assert_eq!(f.requests.lock().unwrap().len(), 2);

        // Corrupt download: the active file is untouched.
        let bad = MockFetcher {
            bodies: HashMap::from([(dbip_url(2026, 12), gz(b"garbage"))]),
            ..Default::default()
        };
        assert!(
            check(&bad, &Source::DbIpLite, &path, None, NOW)
                .await
                .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), CITY);

        // Nothing published.
        let none = MockFetcher::default();
        assert_eq!(
            check(&none, &Source::DbIpLite, &path, None, NOW)
                .await
                .unwrap(),
            Outcome::NotAvailable
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[tokio::test]
    async fn maxmind_uses_auth_last_modified_and_tarballs() {
        let path = tmp_path("maxmind");
        let src = Source::MaxMind {
            account_id: "1".into(),
            license_key: "k".into(),
        };
        // Not modified since our build.
        let f = MockFetcher {
            last_modified: Some(1_000),
            ..Default::default()
        };
        assert_eq!(
            check(&f, &src, &path, Some(2_000), NOW).await.unwrap(),
            Outcome::UpToDate
        );
        assert_eq!(f.requests.lock().unwrap().len(), 1);
        // Newer: downloads the tarball with basic auth.
        let f = MockFetcher {
            last_modified: Some(NOW),
            bodies: HashMap::from([(
                MAXMIND_URL.to_string(),
                tar_gz("GeoLite2-City_20261201/GeoLite2-City.mmdb", CITY),
            )]),
            ..Default::default()
        };
        let out = check(&f, &src, &path, Some(2_000), NOW).await.unwrap();
        assert!(matches!(out, Outcome::Updated { .. }));
        assert!(f.requests.lock().unwrap().iter().all(|(_, auth)| *auth));
        assert_eq!(std::fs::read(&path).unwrap(), CITY);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn unpack_limits_and_errors() {
        assert!(unpack(&Source::DbIpLite, b"not gzip").is_err());
        let src = Source::MaxMind {
            account_id: "a".into(),
            license_key: "b".into(),
        };
        assert!(unpack(&src, &tar_gz("README.txt", b"x")).is_err());
        assert_eq!(unpack(&Source::DbIpLite, &gz(CITY)).unwrap(), CITY);
    }
}
