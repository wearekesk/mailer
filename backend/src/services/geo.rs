//! IP geolocation with a hot-swappable MaxMind-format database.
//!
//! The active `.mmdb` (City or Country edition, from DB-IP or MaxMind) is
//! loaded once and held in an [`ArcSwapOption`], so the auto-updater
//! (`services::geo_update`) can replace it without a restart. The DB type is
//! detected from its metadata: City databases yield country, region
//! (first subdivision), city, time zone and coordinates (rounded to two
//! decimals, ~1 km); Country databases yield the country only.
//!
//! Path: `GEOIP_DB` if set, else `$GEOIP_DIR/geoip.mmdb` (`GEOIP_DIR`
//! defaults to `./data`), else the legacy `./data/GeoLite2-Country.mmdb`.
//!
//! The default database (DB-IP IP to City Lite) is licensed CC BY 4.0 and
//! must be attributed; see [`ATTRIBUTION`].

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use arc_swap::ArcSwapOption;
use maxminddb::{Reader, geoip2};

/// Attribution required by the DB-IP Lite license (CC BY 4.0).
pub const ATTRIBUTION: &str = "IP geolocation by DB-IP (https://db-ip.com), licensed CC BY 4.0";
/// Attribution text for MaxMind GeoLite2.
pub const MAXMIND_ATTRIBUTION: &str = "This product includes GeoLite2 data created by MaxMind, available from https://www.maxmind.com";

const LEGACY_DB_PATH: &str = "./data/GeoLite2-Country.mmdb";
/// File name of the managed database inside `GEOIP_DIR`.
pub const DB_FILE: &str = "geoip.mmdb";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbKind {
    City,
    Country,
}

/// A loaded database.
pub struct GeoDb {
    reader: Reader<Vec<u8>>,
    pub kind: DbKind,
    /// `database_type` from the metadata (e.g. `DBIP-City-Lite`).
    pub database_type: String,
    /// Build time (epoch seconds) from the metadata.
    pub build_epoch: u64,
}

impl std::fmt::Debug for GeoDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeoDb")
            .field("kind", &self.kind)
            .field("database_type", &self.database_type)
            .field("build_epoch", &self.build_epoch)
            .finish()
    }
}

/// Location of an IP.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoInfo {
    /// ISO 3166-1 alpha-2.
    pub country: Option<String>,
    pub country_name: Option<String>,
    /// First subdivision (state / region) name.
    pub region: Option<String>,
    pub city: Option<String>,
    pub time_zone: Option<String>,
    /// Rounded to two decimals.
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl GeoDb {
    /// Parse and validate a database image.
    pub fn from_bytes(bytes: Vec<u8>) -> anyhow::Result<Self> {
        let reader = Reader::from_source(bytes)?;
        let database_type = reader.metadata().database_type.clone();
        let lower = database_type.to_ascii_lowercase();
        let kind = if lower.contains("city") || lower.contains("enterprise") {
            DbKind::City
        } else if lower.contains("country") {
            DbKind::Country
        } else {
            anyhow::bail!("unsupported GeoIP database type {database_type}");
        };
        let build_epoch = reader.metadata().build_epoch;
        Ok(Self {
            reader,
            kind,
            database_type,
            build_epoch,
        })
    }

    pub fn open(path: &Path) -> anyhow::Result<Self> {
        Self::from_bytes(std::fs::read(path)?)
    }

    pub fn lookup(&self, ip: IpAddr) -> Option<GeoInfo> {
        let result = self.reader.lookup(ip).ok()?;
        // The City model decodes Country records too (city fields absent).
        let rec: geoip2::City = result.decode().ok()??;
        let info = GeoInfo {
            country: rec.country.iso_code.map(str::to_string),
            country_name: rec.country.names.english.map(str::to_string),
            region: rec
                .subdivisions
                .first()
                .and_then(|s| s.names.english)
                .map(str::to_string),
            city: rec.city.names.english.map(str::to_string),
            time_zone: rec.location.time_zone.map(str::to_string),
            latitude: rec.location.latitude.map(round2),
            longitude: rec.location.longitude.map(round2),
        };
        (info != GeoInfo::default()).then_some(info)
    }
}

static DB: LazyLock<ArcSwapOption<GeoDb>> = LazyLock::new(ArcSwapOption::empty);

/// `GEOIP_DIR` (default `./data`).
pub fn geoip_dir() -> PathBuf {
    std::env::var("GEOIP_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("./data"))
}

/// Path of the active database (see the module docs).
pub fn db_path() -> PathBuf {
    if let Some(p) = std::env::var("GEOIP_DB")
        .ok()
        .filter(|s| !s.trim().is_empty())
    {
        return PathBuf::from(p);
    }
    let managed = geoip_dir().join(DB_FILE);
    if !managed.exists() && Path::new(LEGACY_DB_PATH).exists() {
        return PathBuf::from(LEGACY_DB_PATH);
    }
    managed
}

/// Make `db` the active database.
pub fn install(db: GeoDb) {
    tracing::info!(kind = ?db.kind, database_type = %db.database_type, build_epoch = db.build_epoch, "GeoIP database active");
    DB.store(Some(Arc::new(db)));
}

/// The active database, if any.
pub fn current() -> Option<Arc<GeoDb>> {
    DB.load_full()
}

/// Load the database at `path` (or [`db_path`]). Missing or invalid files
/// leave geolocation disabled (lookups return `None`).
pub fn init(path: Option<&str>) {
    let path = path.map(PathBuf::from).unwrap_or_else(db_path);
    match GeoDb::open(&path) {
        Ok(db) => install(db),
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "GeoIP database unavailable; lookups disabled until it is downloaded")
        }
    }
}

/// Look up `ip` in the active database.
pub fn lookup(ip: &str) -> Option<GeoInfo> {
    let ip: IpAddr = ip.trim().parse().ok()?;
    current()?.lookup(ip)
}

/// ISO-3166 alpha-2 country code for `ip`.
pub fn country_for_ip(ip: &str) -> Option<String> {
    lookup(ip)?.country
}

/// Attribution text for the active database, for UI footers.
pub fn attribution() -> Option<&'static str> {
    let db = current()?;
    let t = db.database_type.to_ascii_lowercase();
    Some(if t.contains("geolite") || t.contains("geoip2") {
        MAXMIND_ATTRIBUTION
    } else {
        ATTRIBUTION
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const CITY: &[u8] = include_bytes!("../../tests/fixtures/geo/test-city.mmdb");
    pub const COUNTRY: &[u8] = include_bytes!("../../tests/fixtures/geo/test-country.mmdb");

    #[test]
    fn city_lookup() {
        let db = GeoDb::from_bytes(CITY.to_vec()).unwrap();
        assert_eq!(db.kind, DbKind::City);
        let g = db.lookup("81.2.69.160".parse().unwrap()).unwrap();
        assert_eq!(g.country.as_deref(), Some("GB"));
        assert_eq!(g.country_name.as_deref(), Some("United Kingdom"));
        assert_eq!(g.region.as_deref(), Some("England"));
        assert_eq!(g.city.as_deref(), Some("London"));
        assert_eq!(g.time_zone.as_deref(), Some("Europe/London"));
        assert_eq!(g.latitude, Some(51.51));
        assert_eq!(g.longitude, Some(-0.09));
        let g = db.lookup("2.125.160.217".parse().unwrap()).unwrap();
        assert_eq!(g.country.as_deref(), Some("DE"));
        assert_eq!(g.city.as_deref(), Some("Berlin"));
        assert!(db.lookup("10.0.0.1".parse().unwrap()).is_none());
    }

    #[test]
    fn country_fallback() {
        let db = GeoDb::from_bytes(COUNTRY.to_vec()).unwrap();
        assert_eq!(db.kind, DbKind::Country);
        let g = db.lookup("81.2.69.160".parse().unwrap()).unwrap();
        assert_eq!(g.country.as_deref(), Some("GB"));
        assert_eq!(g.city, None);
        assert_eq!(g.region, None);
    }

    #[test]
    fn rejects_garbage() {
        assert!(GeoDb::from_bytes(b"not a database".to_vec()).is_err());
    }
}
