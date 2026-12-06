//! Plain-text alternative bodies, generated from HTML with `html2text`.
//!
//! The text part is used when the sender didn't write one themselves: on
//! save (so the editor can show and tweak it) and again at send time for
//! older rows that have none. Personalization tags (`[Name]`, `[unsubscribe]`
//! …) are plain bracketed text and survive conversion unchanged.

/// Line width for wrapped paragraphs (RFC 5322 recommends ≤ 78).
const WIDTH: usize = 78;

/// Render `html` as readable plain text: links become `text [n]` with a
/// numbered reference list, tables and lists are laid out as text.
pub fn from_html(html: &str) -> String {
    let raw = html2text::from_read(html.as_bytes(), WIDTH).unwrap_or_default();
    // html2text writes links as `[label][n]`. A bracketed label such as
    // `[Unsubscribe]` would then be taken for a legacy personalization tag
    // and replaced with its URL, so unwrap it to `label [n]`.
    let text = link_re().replace_all(&raw, "$1 [$2]");
    // Collapse runs of blank lines left by layout tables.
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_string()
}

fn link_re() -> &'static regex::Regex {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"\[([^\[\]\n]+)\]\[(\d+)\]").unwrap())
}

/// The stored plain text when the sender wrote one, otherwise generated.
pub fn or_generate(plain: Option<String>, html: &str) -> String {
    match plain {
        Some(p) if !p.trim().is_empty() => p,
        _ => from_html(html),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_and_keeps_tags() {
        let html = r#"<html><head><style>p{color:red}</style></head><body>
            <h1>Hello [Name, fallback=there]</h1>
            <p>Read <a href="https://example.com/post">the post</a>.</p>
            <table><tr><td></td></tr></table><table><tr><td></td></tr></table>
            <p><a href="[unsubscribe]">Unsubscribe</a></p></body></html>"#;
        let t = from_html(html);
        assert!(t.contains("Hello [Name, fallback=there]"), "{t}");
        assert!(t.contains("https://example.com/post"), "{t}");
        assert!(t.contains("[unsubscribe]"), "{t}");
        assert!(!t.contains("color:red"), "{t}");
        assert!(!t.contains("\n\n\n"), "{t}");
    }

    #[test]
    fn link_labels_are_not_legacy_tags() {
        let t = from_html(
            r#"<p><a href="{{ links.unsubscribe }}">Unsubscribe</a> | <a href="[webversion]">Name</a></p>"#,
        );
        assert!(t.contains("Unsubscribe [1] | Name [2]"), "{t}");
        assert!(t.contains("[1]: {{ links.unsubscribe }}"), "{t}");
        assert!(t.contains("[2]: [webversion]"), "{t}");
    }

    #[test]
    fn keeps_custom_text() {
        assert_eq!(or_generate(Some("mine".into()), "<p>x</p>"), "mine");
        assert_eq!(or_generate(Some("  ".into()), "<p>x</p>"), "x");
        assert_eq!(or_generate(None, "<p>x</p>"), "x");
    }
}
