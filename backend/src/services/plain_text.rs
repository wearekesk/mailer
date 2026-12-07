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

fn url_re() -> &'static regex::Regex {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r#"(?i)\bhttps?://[^\s<>"\[\]{}]+"#).unwrap())
}

/// `url` without trailing sentence punctuation (and a closing `)` that has
/// no opening one inside the URL).
fn trim_url(url: &str) -> &str {
    let mut s = url;
    while let Some(c) = s.chars().last() {
        let unbalanced = c == ')' && s.matches('(').count() < s.matches(')').count();
        if ".,;:!?'\"".contains(c) || unbalanced {
            s = &s[..s.len() - c.len_utf8()];
        } else {
            break;
        }
    }
    s
}

/// Byte ranges of the literal URLs written in a text body. A URL that runs
/// straight into a personalization tag (`https://x.test/?id=[ID]`,
/// `…/{{ subscriber.id }}`) is skipped: it isn't known until render time.
pub fn find_urls(text: &str) -> Vec<std::ops::Range<usize>> {
    url_re()
        .find_iter(text)
        .filter_map(|m| {
            let url = trim_url(m.as_str());
            let continued =
                url.len() == m.len() && matches!(text[m.end()..].chars().next(), Some('[' | '{'));
            (!continued && url.len() > "https://".len()).then(|| m.start()..m.start() + url.len())
        })
        .collect()
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A plain-text email as a web page (the "view in browser" version): the
/// text escaped and pre-wrapped, with URLs as links.
pub fn to_web_html(text: &str) -> String {
    let mut body = String::with_capacity(text.len() + 64);
    let mut last = 0;
    for r in find_urls(text) {
        body.push_str(&escape_html(&text[last..r.start]));
        let url = escape_html(&text[r.clone()]);
        body.push_str(&format!("<a href=\"{url}\">{url}</a>"));
        last = r.end;
    }
    body.push_str(&escape_html(&text[last..]));
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head><body style=\"margin:0;background:#fff\"><pre style=\"margin:0 auto;max-width:680px;padding:24px;font:14px/1.6 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;color:#1f2937;white-space:pre-wrap;word-wrap:break-word;\">{body}</pre></body></html>"
    )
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

    fn urls(text: &str) -> Vec<&str> {
        find_urls(text).into_iter().map(|r| &text[r]).collect()
    }

    #[test]
    fn finds_literal_urls() {
        assert_eq!(
            urls(
                "Read https://a.test/post. Or (see https://b.test/x_(y)) and <https://c.test/q?a=1&b=2>!"
            ),
            [
                "https://a.test/post",
                "https://b.test/x_(y)",
                "https://c.test/q?a=1&b=2"
            ]
        );
        assert_eq!(
            urls("[1]: https://a.test/p\n[2]: [webversion]"),
            ["https://a.test/p"]
        );
        // Tags and URLs built from tags are not literal URLs.
        assert!(urls("Hi [Name, fallback=there] [unsubscribe] {{ links.unsubscribe }}").is_empty());
        assert!(urls("https://a.test/?id=[ID] https://a.test/u/{{ subscriber.id }}").is_empty());
        assert!(urls("just https:// here").is_empty());
        // Apostrophes inside a URL stay; quotes around one don't.
        assert_eq!(
            urls("See https://a.test/O'Reilly now"),
            ["https://a.test/O'Reilly"]
        );
        assert_eq!(urls("Go to 'https://a.test/x'."), ["https://a.test/x"]);
    }

    #[test]
    fn web_html_escapes_and_links() {
        let h = to_web_html("<b>Hi</b> & see https://a.test/?a=1&b=2.");
        assert!(h.contains("&lt;b&gt;Hi&lt;/b&gt; &amp; see"), "{h}");
        assert!(
            h.contains(r#"<a href="https://a.test/?a=1&amp;b=2">https://a.test/?a=1&amp;b=2</a>."#),
            "{h}"
        );
    }
}
