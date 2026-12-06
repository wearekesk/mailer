//! Parsers for the retired Sendy engagement strings, used only by the
//! backfill migration (`m20261208_000060_retire_legacy_csv`):
//!
//! - `campaigns.opens` / `ares_emails.opens`: `"sid:country,sid:country,…"`,
//!   one entry per open (no de-dup; the country may be empty).
//! - `links.clicks`: `"sid,sid,…"`, one entry per click.

use std::collections::HashMap;

/// One open from an opens string: `(subscriber id, ISO country)`.
pub type LegacyOpen = (i32, Option<String>);

/// Parse an opens string. Malformed entries are skipped; countries that
/// aren't two letters become `None`.
pub fn parse_opens(raw: &str) -> Vec<LegacyOpen> {
    raw.split(',')
        .filter(|e| !e.trim().is_empty())
        .filter_map(|entry| {
            let mut parts = entry.splitn(2, ':');
            let sid: i32 = parts.next()?.trim().parse().ok()?;
            let country = parts
                .next()
                .map(|c| c.trim().to_ascii_uppercase())
                .filter(|c| c.len() == 2 && c.chars().all(|ch| ch.is_ascii_alphabetic()));
            Some((sid, country))
        })
        .collect()
}

/// Parse a clicks string into subscriber ids (one per click).
pub fn parse_clicks(raw: &str) -> Vec<i32> {
    raw.split(',')
        .filter_map(|s| s.trim().parse::<i32>().ok())
        .collect()
}

/// Drop, per subscriber, as many legacy entries as `tracking_events`
/// already holds (events recorded after the events table existed were
/// written to both places). Keeps the order of the remaining entries.
pub fn missing<T: Clone>(
    entries: &[T],
    subscriber_of: impl Fn(&T) -> i32,
    existing: &HashMap<i32, i64>,
) -> Vec<T> {
    let mut seen: HashMap<i32, i64> = HashMap::new();
    entries
        .iter()
        .filter(|e| {
            let sid = subscriber_of(e);
            let n = seen.entry(sid).or_insert(0);
            *n += 1;
            *n > existing.get(&sid).copied().unwrap_or(0)
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opens() {
        assert_eq!(
            parse_opens("12:us,34:GB,12:US,56:,x:US,7:XYZ,8:1A,, 9 : fr "),
            vec![
                (12, Some("US".into())),
                (34, Some("GB".into())),
                (12, Some("US".into())),
                (56, None),
                (7, None),
                (8, None),
                (9, Some("FR".into())),
            ]
        );
        assert!(parse_opens("").is_empty());
        assert!(parse_opens(",").is_empty());
    }

    #[test]
    fn parses_clicks() {
        assert_eq!(parse_clicks("1,2, 1,,x,3"), vec![1, 2, 1, 3]);
        assert!(parse_clicks("").is_empty());
    }

    #[test]
    fn skips_entries_already_in_events() {
        let entries = parse_opens("1:US,2:GB,1:US,1:US,3:");
        let existing = HashMap::from([(1, 2), (3, 5)]);
        let left = missing(&entries, |e| e.0, &existing);
        assert_eq!(left, vec![(2, Some("GB".into())), (1, Some("US".into()))]);
        let clicks = parse_clicks("4,4,5");
        assert_eq!(missing(&clicks, |s| *s, &HashMap::new()), clicks);
    }
}
