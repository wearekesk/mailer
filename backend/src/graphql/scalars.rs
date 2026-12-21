//! GraphQL scalars for opaque ids: one named scalar per resource type
//! (`BrandId`, `ListId`, …). Values are the same encrypted tokens used
//! everywhere else; a token for one type never parses as another.

use async_graphql::{InputValueError, InputValueResult, Scalar, ScalarType, Value};

use crate::utils::opaque_id::*;

macro_rules! opaque_scalar {
    ($tag:ty, $name:literal, $desc:literal) => {
        #[Scalar(name = $name, use_type_description = false)]
        /// Opaque identifier
        impl ScalarType for OpaqueId<$tag> {
            fn parse(value: Value) -> InputValueResult<Self> {
                match &value {
                    Value::String(s) => s
                        .parse::<OpaqueId<$tag>>()
                        .map_err(|_| InputValueError::custom(concat!("invalid ", $name))),
                    _ => Err(InputValueError::expected_type(value)),
                }
            }

            fn to_value(&self) -> Value {
                Value::String(self.to_string())
            }
        }
    };
}

opaque_scalar!(Brand, "BrandId", "brand");
opaque_scalar!(List, "ListId", "list");
opaque_scalar!(Campaign, "CampaignId", "campaign");
opaque_scalar!(Segment, "SegmentId", "segment");
opaque_scalar!(SegmentCondition, "SegmentConditionId", "segment condition");
opaque_scalar!(Subscriber, "SubscriberId", "subscriber");
opaque_scalar!(Link, "LinkId", "link");
opaque_scalar!(Template, "TemplateId", "template");
opaque_scalar!(Rule, "RuleId", "rule");
opaque_scalar!(Autoresponder, "AutoresponderId", "autoresponder");
opaque_scalar!(AresEmail, "AresEmailId", "autoresponder email");
opaque_scalar!(Suppression, "SuppressionId", "suppression entry");
opaque_scalar!(BlockedDomain, "BlockedDomainId", "blocked domain");
opaque_scalar!(User, "UserId", "user");
opaque_scalar!(ImportJob, "ImportJobId", "import job");
opaque_scalar!(MediaAsset, "MediaAssetId", "media asset");
opaque_scalar!(ContentVersion, "ContentVersionId", "content version");
opaque_scalar!(ApiKey, "ApiKeyId", "API key");
opaque_scalar!(Form, "FormId", "form");
opaque_scalar!(FormSubmission, "FormSubmissionId", "form submission");

/// Calendar date, YYYY-MM-DD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date(pub chrono::NaiveDate);

#[Scalar(name = "Date", use_type_description = true)]
impl ScalarType for Date {
    fn parse(value: Value) -> InputValueResult<Self> {
        match &value {
            Value::String(s) => chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map(Date)
                .map_err(|_| InputValueError::custom("expected YYYY-MM-DD")),
            _ => Err(InputValueError::expected_type(value)),
        }
    }

    fn to_value(&self) -> Value {
        Value::String(self.0.format("%Y-%m-%d").to_string())
    }
}

impl async_graphql::Description for Date {
    fn description() -> &'static str {
        "Calendar date, YYYY-MM-DD."
    }
}

/// Opaque login-session identifier (a SHA-256 digest; never a credential).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionId(pub String);

#[Scalar(name = "SessionId")]
impl ScalarType for SessionId {
    fn parse(value: Value) -> InputValueResult<Self> {
        match &value {
            Value::String(s) if s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Ok(SessionId(s.clone()))
            }
            Value::String(_) => Err(InputValueError::custom("invalid SessionId")),
            _ => Err(InputValueError::expected_type(value)),
        }
    }

    fn to_value(&self) -> Value {
        Value::String(self.0.clone())
    }
}
