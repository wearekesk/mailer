//! Liquid engine for personalization: a restricted parser (stdlib filters
//! and control-flow blocks; no `include` / `render`, so no filesystem or
//! partials), source normalisation for editor output, lenient globals
//! (unknown variables render as nil instead of failing the send) and the
//! helpers that type custom-field values.
//!
//! Rendering itself (context, legacy tags, fallbacks) lives in
//! [`crate::services::personalization`].

// liquid's `ObjectView` trait is defined in terms of its deprecated
// `KStringCow` alias, so implementing it needs the alias.
#![allow(deprecated)]

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::{LazyLock, OnceLock};

use liquid::model::{
    ArrayView, DisplayCow, KStringCow, ObjectView, ScalarCow, State, Value, ValueView,
};
use liquid_lib::stdlib;
use regex::Regex;

use crate::services::lists::{CustomField, CustomFieldType};

/// A parsed template, shareable across threads and sends.
pub type Template = liquid::Template;

/// Longest error message returned to the editor.
const MAX_ERROR_LEN: usize = 400;

/// The process-wide restricted parser.
fn parser() -> &'static liquid::Parser {
    static P: OnceLock<liquid::Parser> = OnceLock::new();
    P.get_or_init(|| {
        let mut b = liquid::ParserBuilder::new()
            .tag(stdlib::AssignTag)
            .tag(stdlib::BreakTag)
            .tag(stdlib::ContinueTag)
            .tag(stdlib::CycleTag)
            .tag(stdlib::IncrementTag)
            .tag(stdlib::DecrementTag)
            .block(stdlib::RawBlock)
            .block(stdlib::IfBlock)
            .block(stdlib::UnlessBlock)
            .block(stdlib::IfChangedBlock)
            .block(stdlib::ForBlock)
            .block(stdlib::TableRowBlock)
            .block(stdlib::CommentBlock)
            .block(stdlib::CaptureBlock)
            .block(stdlib::CaseBlock);
        macro_rules! filters {
            ($($f:ident),* $(,)?) => { $( b = b.filter(stdlib::$f); )* };
        }
        filters!(
            Abs,
            Append,
            AtLeast,
            AtMost,
            Capitalize,
            Ceil,
            Compact,
            Concat,
            Date,
            Default,
            DividedBy,
            Downcase,
            Escape,
            EscapeOnce,
            First,
            Floor,
            Join,
            Last,
            Lstrip,
            Map,
            Minus,
            Modulo,
            NewlineToBr,
            Plus,
            Prepend,
            Remove,
            RemoveFirst,
            Replace,
            ReplaceFirst,
            Reverse,
            Round,
            Rstrip,
            Size,
            Slice,
            Sort,
            SortNatural,
            Split,
            Strip,
            StripHtml,
            StripNewlines,
            Times,
            Truncate,
            TruncateWords,
            Uniq,
            Upcase,
            UrlDecode,
            UrlEncode,
            Where,
        );
        b.build().expect("liquid parser")
    })
}

/// Whether `src` contains any Liquid markup at all.
pub fn has_liquid(src: &str) -> bool {
    src.contains("{{") || src.contains("{%")
}

/// Parse `src` (after [`normalize`]) with the restricted parser. The error
/// is a cleaned-up, user-facing parser message.
pub fn parse(src: &str) -> Result<Template, String> {
    parser()
        .parse(&normalize(src))
        .map_err(|e| clean_error(&e.to_string()))
}

/// Render a parsed template against lenient globals.
pub fn render(tpl: &Template, globals: &Obj) -> Result<String, String> {
    tpl.render(globals).map_err(|e| clean_error(&e.to_string()))
}

/// Remove every `{{ … }}` / `{% … %}` (used when a template can't be
/// rendered, so raw markup never reaches a recipient).
pub fn strip(src: &str) -> String {
    let src = normalize(src);
    markup_re().replace_all(&src, "").into_owned()
}

fn clean_error(msg: &str) -> String {
    let msg = msg.trim().trim_start_matches("liquid:").trim();
    let mut out: String = msg.chars().take(MAX_ERROR_LEN).collect();
    if msg.chars().count() > MAX_ERROR_LEN {
        out.push('…');
    }
    out
}

// ── Source normalisation ────────────────────────────────────────────────────

fn markup_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?s)\{\{.*?\}\}|\{%.*?%\}").unwrap())
}

fn tag_span_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // The editor's tag nodes: `<span data-merge-tag="{{x}}">Label</span>`
    // (or `data-logic-merge-tag`). Their labels never contain markup.
    R.get_or_init(|| {
        Regex::new(
            r#"(?is)<span\b[^>]*?\bdata-(?:logic-)?merge-tag\s*=\s*"([^"]*)"[^>]*>.*?</span>"#,
        )
        .unwrap()
    })
}

fn newline_ws_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"[ \t\u{a0}]*\r?\n[\s\u{a0}]*").unwrap())
}

/// Make editor / HTML output parseable:
///
/// 1. editor tag nodes (`<span data-merge-tag="…">Label</span>`) become their
///    token (the Templatical renderer does the same on export);
/// 2. inside `{{ }}` / `{% %}`, HTML entities are decoded (`&quot;` → `"`,
///    `&gt;` → `>` …) and line breaks introduced by text wrapping collapse
///    to a single space.
pub fn normalize(src: &str) -> Cow<'_, str> {
    let mut out: Cow<'_, str> = Cow::Borrowed(src);
    if out.contains("merge-tag") {
        let replaced = tag_span_re()
            .replace_all(&out, |c: &regex::Captures| {
                html_escape::decode_html_entities(&c[1]).into_owned()
            })
            .into_owned();
        out = Cow::Owned(replaced);
    }
    if !has_liquid(&out) {
        return out;
    }
    let replaced = markup_re().replace_all(&out, |c: &regex::Captures| {
        let tag = html_escape::decode_html_entities(&c[0]);
        let tag = tag.replace('\u{a0}', " ");
        newline_ws_re().replace_all(&tag, " ").into_owned()
    });
    match replaced {
        Cow::Borrowed(_) => out,
        Cow::Owned(s) => Cow::Owned(s),
    }
}

// ── Custom fields ───────────────────────────────────────────────────────────

/// Keys of the `subscriber` object that custom fields can't take.
pub const RESERVED_SUBSCRIBER_KEYS: &[&str] = &[
    "id",
    "name",
    "email",
    "first_name",
    "last_name",
    "joined_at",
    "country",
    "segments",
];

/// Liquid-safe key for a custom-field name: lowercase ASCII letters, digits
/// and `_` (`"Favourite colour"` → `favourite_colour`).
pub fn slug(name: &str) -> String {
    let mut s = String::with_capacity(name.len());
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('_') {
            s.push('_');
        }
    }
    let s = s.trim_matches('_');
    if s.is_empty() {
        "field".into()
    } else if s.starts_with(|c: char| c.is_ascii_digit()) {
        format!("f_{s}")
    } else {
        s.to_string()
    }
}

/// Keys for a list's custom fields, in schema order. A key that clashes
/// with a built-in (`country`, `name` …) gets a `cf_` prefix; later
/// duplicates get `_2`, `_3` …
pub fn field_keys(fields: &[CustomField]) -> Vec<String> {
    let mut used: HashSet<String> = RESERVED_SUBSCRIBER_KEYS
        .iter()
        .map(|s| s.to_string())
        .collect();
    fields
        .iter()
        .map(|f| {
            let mut base = slug(&f.name);
            if RESERVED_SUBSCRIBER_KEYS.contains(&base.as_str()) {
                base = format!("cf_{base}");
            }
            let mut key = base.clone();
            let mut n = 2;
            while used.contains(&key) {
                key = format!("{base}_{n}");
                n += 1;
            }
            used.insert(key.clone());
            key
        })
        .collect()
}

/// Typed Liquid value of a stored custom-field value: DATE fields become
/// dates, text that is exactly a number becomes a number (`"42"`, `"-3.5"`;
/// not `"007"`), anything else stays a string.
pub fn field_value(kind: CustomFieldType, raw: &str) -> Value {
    let t = raw.trim();
    if t.is_empty() {
        return Value::scalar(String::new());
    }
    match kind {
        CustomFieldType::Date => crate::services::scheduler::parse_field_date(t)
            .map(date_value)
            .unwrap_or_else(|| Value::scalar(raw.to_string())),
        CustomFieldType::Text => {
            if let Ok(i) = t.parse::<i64>()
                && i.to_string() == t
            {
                return Value::scalar(i);
            }
            static DEC: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^-?(0|[1-9][0-9]*)\.[0-9]+$").unwrap());
            if DEC.is_match(t)
                && let Ok(f) = t.parse::<f64>()
                && f.is_finite()
            {
                return Value::scalar(f);
            }
            Value::scalar(raw.to_string())
        }
    }
}

/// A calendar date as a Liquid datetime (midnight UTC), usable with the
/// `date` filter.
pub fn date_value(d: chrono::NaiveDate) -> Value {
    use chrono::Datelike;
    Value::scalar(liquid::model::DateTime::from_ymd(
        d.year(),
        d.month() as u8,
        d.day() as u8,
    ))
}

/// A Unix timestamp as a Liquid datetime (UTC).
pub fn timestamp_value(ts: i64) -> Value {
    liquid::model::DateTime::from_str(&ts.to_string())
        .map(Value::scalar)
        .unwrap_or(Value::Nil)
}

// ── Lenient globals ─────────────────────────────────────────────────────────

static NIL: Value = Value::Nil;

/// A node of the render context: a nested lenient object or a plain value.
#[derive(Debug)]
pub enum Node {
    Obj(Obj),
    Val(Value),
}

impl From<Obj> for Node {
    fn from(o: Obj) -> Self {
        Node::Obj(o)
    }
}

impl From<Value> for Node {
    fn from(v: Value) -> Self {
        Node::Val(v)
    }
}

impl Node {
    fn view(&self) -> &dyn ValueView {
        match self {
            Node::Obj(o) => o,
            Node::Val(v) => v,
        }
    }
}

/// An object whose missing keys read as `nil`, so `{{ subscriber.tier }}`
/// on a list without that field renders empty (as Shopify Liquid does)
/// instead of failing the whole email.
#[derive(Debug, Default)]
pub struct Obj(BTreeMap<String, Node>);

impl Obj {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, v: impl Into<Node>) -> &mut Self {
        self.0.insert(key.into(), v.into());
        self
    }

    pub fn with(mut self, key: impl Into<String>, v: impl Into<Node>) -> Self {
        self.set(key, v);
        self
    }

    pub fn str(self, key: impl Into<String>, v: impl Into<String>) -> Self {
        self.with(key, Value::scalar(v.into()))
    }
}

impl ValueView for Obj {
    fn as_debug(&self) -> &dyn fmt::Debug {
        self
    }
    fn render(&self) -> DisplayCow<'_> {
        DisplayCow::Owned(Box::new(self.to_value().render().to_string()))
    }
    fn source(&self) -> DisplayCow<'_> {
        DisplayCow::Owned(Box::new(self.to_value().source().to_string()))
    }
    fn type_name(&self) -> &'static str {
        "object"
    }
    fn query_state(&self, state: State) -> bool {
        match state {
            State::Truthy => true,
            State::DefaultValue | State::Empty | State::Blank => self.0.is_empty(),
        }
    }
    fn to_kstr(&self) -> KStringCow<'_> {
        KStringCow::from_string(self.render().to_string())
    }
    fn to_value(&self) -> Value {
        let mut o = liquid::Object::new();
        for (k, v) in &self.0 {
            o.insert(k.clone().into(), v.view().to_value());
        }
        Value::Object(o)
    }
    fn as_object(&self) -> Option<&dyn ObjectView> {
        Some(self)
    }
    fn as_scalar(&self) -> Option<ScalarCow<'_>> {
        None
    }
    fn as_array(&self) -> Option<&dyn ArrayView> {
        None
    }
}

impl ObjectView for Obj {
    fn as_value(&self) -> &dyn ValueView {
        self
    }
    fn size(&self) -> i64 {
        self.0.len() as i64
    }
    fn keys<'k>(&'k self) -> Box<dyn Iterator<Item = KStringCow<'k>> + 'k> {
        Box::new(self.0.keys().map(|k| KStringCow::from_ref(k.as_str())))
    }
    fn values<'k>(&'k self) -> Box<dyn Iterator<Item = &'k dyn ValueView> + 'k> {
        Box::new(self.0.values().map(Node::view))
    }
    fn iter<'k>(&'k self) -> Box<dyn Iterator<Item = (KStringCow<'k>, &'k dyn ValueView)> + 'k> {
        Box::new(
            self.0
                .iter()
                .map(|(k, v)| (KStringCow::from_ref(k.as_str()), v.view())),
        )
    }
    fn contains_key(&self, _index: &str) -> bool {
        true
    }
    fn get<'s>(&'s self, index: &str) -> Option<&'s dyn ValueView> {
        Some(self.0.get(index).map(Node::view).unwrap_or(&NIL))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str, g: &Obj) -> String {
        render(&parse(src).unwrap(), g).unwrap()
    }

    #[test]
    fn restricted_parser_rejects_include() {
        assert!(parse("{% include 'x' %}").is_err());
        assert!(parse("{% render 'x' %}").is_err());
        assert!(parse("{% if a %}x{% endif %}").is_ok());
        assert!(parse("{% if a %}x").is_err());
    }

    #[test]
    fn unknown_variables_are_nil() {
        let g = Obj::new().with("subscriber", Obj::new().str("name", "Ada"));
        assert_eq!(run("{{ subscriber.name }}", &g), "Ada");
        assert_eq!(run("[{{ subscriber.tier }}]", &g), "[]");
        assert_eq!(run("[{{ nope }}]", &g), "[]");
        assert_eq!(
            run("{{ subscriber.tier | default: \"basic\" }}", &g),
            "basic"
        );
        assert_eq!(
            run(
                "{% if subscriber.tier != blank %}y{% else %}n{% endif %}",
                &g
            ),
            "n"
        );
    }

    #[test]
    fn normalizes_editor_output() {
        let src = r#"<p>Hi <span data-merge-tag="{{ subscriber.name | default: &quot;there&quot; }}">Name</span>, {% if x &gt; 1 %}big{% endif %}</p>"#;
        let n = normalize(src);
        assert_eq!(
            n,
            r#"<p>Hi {{ subscriber.name | default: "there" }}, {% if x > 1 %}big{% endif %}</p>"#
        );
        // Wrapped plain text.
        assert_eq!(
            normalize("{{ today | date: \"%B\n   %Y\" }}"),
            "{{ today | date: \"%B %Y\" }}"
        );
        assert!(matches!(normalize("plain [Name]"), Cow::Borrowed(_)));
    }

    #[test]
    fn strips_markup() {
        assert_eq!(strip("a{% if x %}b{{ y }}{% endif %}c"), "abc");
    }

    #[test]
    fn slugs_and_keys() {
        assert_eq!(slug("Favourite colour"), "favourite_colour");
        assert_eq!(slug("  ZIP-Code "), "zip_code");
        assert_eq!(slug("1st order"), "f_1st_order");
        assert_eq!(slug("££"), "field");
        let fields = crate::services::lists::parse_custom_fields(
            "Country:Text%s%City:Text%s%city:Text%s%Birthday:Date",
        );
        assert_eq!(
            field_keys(&fields),
            vec!["cf_country", "city", "city_2", "birthday"]
        );
    }

    #[test]
    fn typed_values() {
        assert_eq!(
            field_value(CustomFieldType::Text, "42"),
            Value::scalar(42i64)
        );
        assert_eq!(
            field_value(CustomFieldType::Text, "-3.5"),
            Value::scalar(-3.5f64)
        );
        assert_eq!(
            field_value(CustomFieldType::Text, "007"),
            Value::scalar("007")
        );
        assert_eq!(
            field_value(CustomFieldType::Text, "1e3"),
            Value::scalar("1e3")
        );
        // DATE fields are stored as epochs.
        let g = Obj::new().with(
            "d",
            field_value(CustomFieldType::Date, "641520000"), // 1990-05-01
        );
        assert_eq!(run("{{ d | date: \"%Y-%m-%d\" }}", &g), "1990-05-01");
        let g = Obj::new().with("d", field_value(CustomFieldType::Date, "1990-05-01"));
        assert_eq!(run("{{ d | date: \"%B %-d, %Y\" }}", &g), "May 1, 1990");
        let g = Obj::new().with("n", field_value(CustomFieldType::Text, "42"));
        assert_eq!(run("{% if n > 40 %}old{% endif %}", &g), "old");
    }
}
