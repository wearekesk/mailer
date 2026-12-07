//! Body format of a template, campaign or autoresponder email.

use sea_orm::entity::prelude::*;

/// Which MIME parts an email is sent with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, EnumIter, DeriveActiveEnum)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::N(8))")]
pub enum EmailFormat {
    /// `text/plain` only.
    #[sea_orm(string_value = "plain")]
    Plain,
    /// `text/html` only.
    #[sea_orm(string_value = "html")]
    Html,
    /// `multipart/alternative` with both parts; the client picks.
    #[default]
    #[sea_orm(string_value = "both")]
    Both,
}

impl EmailFormat {
    /// Sent with an HTML part.
    pub fn has_html(self) -> bool {
        self != Self::Plain
    }

    /// Sent with a plain-text part.
    pub fn has_text(self) -> bool {
        self != Self::Html
    }

    /// Opens can be tracked (needs the HTML pixel).
    pub fn tracks_opens(self) -> bool {
        self.has_html()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Html => "html",
            Self::Both => "both",
        }
    }

    /// Parse `plain` / `html` / `both` (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "plain" | "text" => Some(Self::Plain),
            "html" => Some(Self::Html),
            "both" => Some(Self::Both),
            _ => None,
        }
    }
}
