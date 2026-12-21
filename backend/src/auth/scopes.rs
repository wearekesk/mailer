//! Permission scopes: functional areas × read/write, plus `campaigns:send`.
//!
//! Account owners (main users) hold every scope. Team members and API keys
//! hold an explicit [`ScopeSet`]; an API key never exceeds the scopes of
//! the user who created it.

use std::fmt;

macro_rules! scopes {
    ($($variant:ident => $s:literal),* $(,)?) => {
        /// One permission.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Scope {
            $($variant),*
        }

        impl Scope {
            pub const ALL: &'static [Scope] = &[$(Scope::$variant),*];

            /// Stored / wire form, e.g. `campaigns:write`.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Scope::$variant => $s),*
                }
            }

            pub fn parse(s: &str) -> Option<Self> {
                match s.trim() {
                    $($s => Some(Scope::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

scopes! {
    BrandsRead => "brands:read",
    BrandsWrite => "brands:write",
    ListsRead => "lists:read",
    ListsWrite => "lists:write",
    SubscribersRead => "subscribers:read",
    SubscribersWrite => "subscribers:write",
    SegmentsRead => "segments:read",
    SegmentsWrite => "segments:write",
    CampaignsRead => "campaigns:read",
    CampaignsWrite => "campaigns:write",
    CampaignsSend => "campaigns:send",
    TemplatesRead => "templates:read",
    TemplatesWrite => "templates:write",
    AutorespondersRead => "autoresponders:read",
    AutorespondersWrite => "autoresponders:write",
    RulesRead => "rules:read",
    RulesWrite => "rules:write",
    DeliverabilityRead => "deliverability:read",
    DeliverabilityWrite => "deliverability:write",
    ReportsRead => "reports:read",
    ReportsWrite => "reports:write",
    TeamRead => "team:read",
    TeamWrite => "team:write",
    MediaRead => "media:read",
    MediaWrite => "media:write",
    FormsRead => "forms:read",
    FormsWrite => "forms:write",
}

impl Scope {
    fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A set of scopes.
#[derive(Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct ScopeSet(u32);

impl ScopeSet {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub fn all() -> Self {
        Scope::ALL.iter().copied().collect()
    }

    pub fn contains(self, s: Scope) -> bool {
        self.0 & s.bit() != 0
    }

    pub fn insert(&mut self, s: Scope) {
        self.0 |= s.bit();
    }

    pub fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn is_subset(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Scope> {
        Scope::ALL
            .iter()
            .copied()
            .filter(move |s| self.contains(*s))
    }

    /// Stored form: a JSON array of scope strings.
    pub fn to_json(self) -> serde_json::Value {
        serde_json::Value::Array(
            self.iter()
                .map(|s| serde_json::Value::String(s.as_str().into()))
                .collect(),
        )
    }

    /// Parse a stored JSON array; unknown entries are ignored.
    pub fn from_json(v: Option<&serde_json::Value>) -> Self {
        v.and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().and_then(Scope::parse))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The scopes a team member had under the old per-brand restriction
    /// flags (`campaigns_only` / `templates_only` / `lists_only`; none set =
    /// everything except brand settings and team management).
    pub fn from_legacy_restriction(
        campaigns_only: bool,
        templates_only: bool,
        lists_only: bool,
    ) -> Self {
        use Scope::*;
        let set: &[Scope] = if campaigns_only {
            &[
                BrandsRead,
                CampaignsRead,
                CampaignsWrite,
                CampaignsSend,
                ReportsRead,
                MediaRead,
                MediaWrite,
            ]
        } else if templates_only {
            &[
                BrandsRead,
                TemplatesRead,
                TemplatesWrite,
                MediaRead,
                MediaWrite,
            ]
        } else if lists_only {
            &[
                BrandsRead,
                ListsRead,
                ListsWrite,
                SubscribersRead,
                SubscribersWrite,
                SegmentsRead,
                SegmentsWrite,
                AutorespondersRead,
                AutorespondersWrite,
                ReportsRead,
                MediaRead,
                MediaWrite,
            ]
        } else {
            return Scope::ALL
                .iter()
                .copied()
                .filter(|s| !matches!(s, BrandsWrite | TeamRead | TeamWrite))
                .collect();
        };
        set.iter().copied().collect()
    }
}

impl FromIterator<Scope> for ScopeSet {
    fn from_iter<I: IntoIterator<Item = Scope>>(iter: I) -> Self {
        let mut s = Self::empty();
        for x in iter {
            s.insert(x);
        }
        s
    }
}

impl fmt::Debug for ScopeSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set()
            .entries(self.iter().map(Scope::as_str))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_round_trip() {
        assert_eq!(Scope::ALL.len(), 27);
        for s in Scope::ALL {
            assert_eq!(Scope::parse(s.as_str()), Some(*s));
        }
        assert_eq!(Scope::CampaignsSend.as_str(), "campaigns:send");
        assert_eq!(Scope::parse("campaigns:admin"), None);
    }

    #[test]
    fn set_operations_and_json() {
        let a: ScopeSet = [Scope::ListsRead, Scope::ListsWrite].into_iter().collect();
        let b: ScopeSet = [Scope::ListsRead].into_iter().collect();
        assert!(b.is_subset(a));
        assert!(!a.is_subset(b));
        assert_eq!(a.intersect(b), b);
        assert!(ScopeSet::all().contains(Scope::TeamWrite));
        let j = a.to_json();
        assert_eq!(j, serde_json::json!(["lists:read", "lists:write"]));
        assert_eq!(ScopeSet::from_json(Some(&j)), a);
        assert_eq!(
            ScopeSet::from_json(Some(&serde_json::json!(["lists:read", "bogus", 3]))),
            b
        );
        assert!(ScopeSet::from_json(None).is_empty());
    }

    #[test]
    fn legacy_flags_map_to_equivalent_scopes() {
        let c = ScopeSet::from_legacy_restriction(true, false, false);
        assert!(c.contains(Scope::CampaignsSend) && c.contains(Scope::ReportsRead));
        assert!(!c.contains(Scope::ListsRead) && !c.contains(Scope::TemplatesWrite));
        let t = ScopeSet::from_legacy_restriction(false, true, false);
        assert!(t.contains(Scope::TemplatesWrite) && !t.contains(Scope::CampaignsRead));
        let l = ScopeSet::from_legacy_restriction(false, false, true);
        assert!(l.contains(Scope::SubscribersWrite) && l.contains(Scope::AutorespondersWrite));
        assert!(!l.contains(Scope::CampaignsWrite));
        let none = ScopeSet::from_legacy_restriction(false, false, false);
        assert!(none.contains(Scope::RulesWrite) && none.contains(Scope::CampaignsSend));
        assert!(none.contains(Scope::FormsRead) && none.contains(Scope::FormsWrite));
        assert!(!l.contains(Scope::FormsWrite));
        assert!(!none.contains(Scope::BrandsWrite) && !none.contains(Scope::TeamWrite));
        // The first set flag wins, as before.
        assert_eq!(ScopeSet::from_legacy_restriction(true, true, true), c);
    }
}
