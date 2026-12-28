//! The dates a note keeps about itself: the properties `created` and `updated`, in local time, the
//! way Obsidian writes a date and time. This is the only place that decides what is written. When
//! it isn't sure what the top of a note is, it leaves the note exactly as it is.

use chrono::{NaiveDate, NaiveDateTime};
use std::ops::Range;

/// What happened to the note. Only a new one gets `created`: for an old one it would be a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    New,
    Edited,
}

/// The names a note can already have for the two dates, in lower case. The first is ours.
const CREATED: [&str; 3] = ["created", "date created", "creation date"];
const UPDATED: [&str; 6] = [
    "updated",
    "modified",
    "date modified",
    "last modified",
    "date updated",
    "edited",
];

const FULL: &str = "%Y-%m-%dT%H:%M:%S";
/// The other forms of a date that are refreshed, each in its own form.
const WITH_TIME: [&str; 4] = [
    FULL,
    "%Y-%m-%dT%H:%M",
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%d %H:%M",
];
const DAY: &str = "%Y-%m-%d";

/// The local time now.
pub fn now() -> NaiveDateTime {
    chrono::Local::now().naive_local()
}

/// `text` with its dates brought up to `now`, or as it is when `now` is `None` (dates are off).
pub fn dated(text: String, now: Option<NaiveDateTime>, change: Change) -> String {
    match now {
        Some(now) => stamp(&text, now, change),
        None => text,
    }
}

/// `text` with its dates brought up to `now`. Changes only the date's own line, or adds lines.
pub fn stamp(text: &str, now: NaiveDateTime, change: Change) -> String {
    let line = |name: &str, nl: &str| format!("{name}: {}{nl}", now.format(FULL));
    let mut out = text.to_owned();
    match top(text) {
        Top::Unsure => {}
        Top::Text { from, nl } => {
            let created = match change {
                Change::New => line(CREATED[0], nl),
                Change::Edited => String::new(),
            };
            let updated = line(UPDATED[0], nl);
            out.insert_str(from, &format!("---{nl}{created}{updated}---{nl}"));
        }
        Top::Properties(found) => {
            let has = |name: &&str| found.keys.iter().any(|key| key.name == **name);
            // Last to first, so the places found stay right.
            if !UPDATED.iter().any(&has) {
                out.insert_str(found.close, &line(UPDATED[0], found.nl));
            }
            if change == Change::New && !CREATED.iter().any(&has) {
                out.insert_str(found.close, &line(CREATED[0], found.nl));
            }
            if let Some(name) = UPDATED.iter().find(|name| has(name)) {
                let mut same = found.keys.iter().filter(|key| key.name == *name);
                // Twice the same name is broken, and no one can say which of them counts.
                if let (Some(key), None) = (same.next(), same.next())
                    && let Some(fresh) = refreshed(&text[key.value.clone()], now)
                {
                    out.replace_range(key.value.clone(), &fresh);
                }
            }
        }
    }
    out
}

/// Whether `key` is a name for the date of the last edit.
pub fn is_updated(key: &str) -> bool {
    UPDATED.contains(&key.trim().to_lowercase().as_str())
}

/// Which lines at the top of a note hold only one of its two dates, as line numbers from 0.
pub fn date_lines(text: &str) -> Vec<usize> {
    let Top::Properties(found) = top(text) else {
        return Vec::new();
    };
    let is_date = |key: &&Key| {
        (CREATED.contains(&key.name.as_str()) || UPDATED.contains(&key.name.as_str()))
            && form(&text[key.value.clone()]).is_some()
    };
    let dates = found.keys.iter().filter(is_date);
    dates.map(|key| key.line).collect()
}

/// `now` in the form that `value` has, when that is plainly a date.
fn refreshed(value: &str, now: NaiveDateTime) -> Option<String> {
    form(value).map(|form| now.format(form).to_string())
}

fn form(value: &str) -> Option<&'static str> {
    // Written back it must be the same, because reading is less strict.
    let day = |text: &str| NaiveDate::parse_from_str(text, DAY).ok();
    if day(value).is_some_and(|day| day.format(DAY).to_string() == value) {
        return Some(DAY);
    }
    WITH_TIME.into_iter().find(|form| {
        NaiveDateTime::parse_from_str(value, form)
            .is_ok_and(|time| time.format(form).to_string() == value)
    })
}

struct Key {
    /// In lower case, without quotes.
    name: String,
    /// Where the value is in the text, without the spaces around it.
    value: Range<usize>,
    line: usize,
}

struct Properties<'a> {
    keys: Vec<Key>,
    /// Where the closing `---` starts.
    close: usize,
    /// The line ending the block uses.
    nl: &'a str,
}

/// What a note starts with.
enum Top<'a> {
    Properties(Properties<'a>),
    /// No properties; the text starts at `from`, after a byte order mark.
    Text {
        from: usize,
        nl: &'a str,
    },
    /// It starts with `---`, but that can as well be a horizontal line.
    Unsure,
}

/// The editor folds the same block: keep `blockOf` in src/editor/properties.ts the same. Both are
/// tested with src/editor/properties.cases.json.
fn top(text: &str) -> Top<'_> {
    let from = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut lines = text[from..].split_inclusive('\n');
    let first = lines.next().unwrap_or_default();
    let nl = if first.ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    if !first.starts_with("---") {
        return Top::Text { from, nl };
    }
    if bare(first) != "---" {
        return Top::Unsure;
    }
    let mut keys: Vec<Key> = Vec::new();
    // A comment alone can as well be a heading between two horizontal lines.
    let mut comment = false;
    let mut at = from + first.len();
    for (i, whole) in lines.enumerate() {
        let line = bare(whole);
        if line == "---" {
            if keys.is_empty() && comment {
                return Top::Unsure;
            }
            return Top::Properties(Properties {
                keys,
                close: at,
                nl,
            });
        }
        if line.contains('\r') {
            return Top::Unsure;
        }
        let blank = line.trim_matches([' ', '\t']).is_empty();
        let nested = line == "-" || line.starts_with([' ', '\t']) || line.starts_with("- ");
        if line.starts_with('#') {
            comment = true;
        } else if let Some((name, colon)) = key(line) {
            let value = &line[colon + 1..];
            let start = at + colon + 1 + value.len() - value.trim_start_matches([' ', '\t']).len();
            keys.push(Key {
                name: name.to_lowercase(),
                value: start..start + value.trim_matches([' ', '\t']).len(),
                line: i + 1,
            });
        } else if !blank && (!nested || keys.is_empty()) {
            return Top::Unsure;
        }
        at += whole.len();
    }
    Top::Unsure
}

/// A line without its line ending.
fn bare(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

/// The name of a `key:` line, and where its colon is.
fn key(line: &str) -> Option<(&str, usize)> {
    let first = line.chars().next()?;
    if let '"' | '\'' = first {
        let name = line[1..].split(first).next()?;
        let after = &line[(name.len() + 2).min(line.len())..];
        let colon = line.len() - after.trim_start_matches([' ', '\t']).len();
        let found = !name.is_empty() && ends_key(line, colon);
        return found.then_some((name, colon));
    }
    // What YAML or Markdown starts something else with.
    if " \t#-?:,[]{}&*!|>%@`".contains(first) {
        return None;
    }
    let colon = (0..line.len()).find(|&i| ends_key(line, i))?;
    Some((line[..colon].trim_end_matches([' ', '\t']), colon))
}

/// Whether the byte at `at` is a colon with a space or nothing after it.
fn ends_key(line: &str, at: usize) -> bool {
    let bytes = line.as_bytes();
    bytes.get(at) == Some(&b':') && matches!(bytes.get(at + 1), None | Some(b' ' | b'\t'))
}

#[cfg(test)]
mod tests {
    use super::Change::{Edited, New};
    use super::*;

    const NOW: &str = "2026-12-28T14:03:07";

    fn at(time: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(time, FULL).unwrap()
    }

    fn new(text: &str) -> String {
        stamp(text, at(NOW), New)
    }

    fn edited(text: &str) -> String {
        stamp(text, at(NOW), Edited)
    }

    #[test]
    fn a_new_note_gets_both_dates_and_an_edited_one_only_the_last() {
        let both = "created: 2026-12-28T14:03:07\nupdated: 2026-12-28T14:03:07\n";
        assert_eq!(new(""), format!("---\n{both}---\n"));
        assert_eq!(new("text 🦊"), format!("---\n{both}---\ntext 🦊"));
        assert_eq!(new("---\na: 1\n---\n"), format!("---\na: 1\n{both}---\n"));
        assert_eq!(edited(""), "---\nupdated: 2026-12-28T14:03:07\n---\n");
        assert_eq!(
            edited("\ntext"),
            "---\nupdated: 2026-12-28T14:03:07\n---\n\ntext"
        );
        assert_eq!(
            edited("---\na: 1\n---"),
            "---\na: 1\nupdated: 2026-12-28T14:03:07\n---"
        );
        assert_eq!(
            edited("---\ncreated: 2020-01-01\nupdated: 2020-01-02T03:04:05\n---\ntext"),
            "---\ncreated: 2020-01-01\nupdated: 2026-12-28T14:03:07\n---\ntext"
        );
        assert_eq!(dated("text".into(), None, New), "text");
        assert_eq!(dated("text".into(), Some(at(NOW)), New), new("text"));
    }

    #[test]
    fn line_endings_and_a_byte_order_mark_stay() {
        assert_eq!(
            edited("a\r\nb"),
            "---\r\nupdated: 2026-12-28T14:03:07\r\n---\r\na\r\nb"
        );
        assert_eq!(
            edited("---\r\na: 1\r\n---\r\nb\nc\r\n"),
            "---\r\na: 1\r\nupdated: 2026-12-28T14:03:07\r\n---\r\nb\nc\r\n"
        );
        assert_eq!(
            edited("\u{feff}a"),
            "\u{feff}---\nupdated: 2026-12-28T14:03:07\n---\na"
        );
        assert_eq!(
            edited("\u{feff}---\r\nupdated: 2020-01-01\r\n---\r\n"),
            "\u{feff}---\r\nupdated: 2026-12-28\r\n---\r\n"
        );
    }

    #[test]
    fn a_date_keeps_its_form_and_anything_else_stays() {
        let note = |value: &str| format!("---\nupdated:{value}\nb: 2\n---\ntext");
        for (before, after) in [
            (" 2020-01-02", " 2026-12-28"),
            (" 2020-01-02T03:04", " 2026-12-28T14:03"),
            (" 2020-01-02 03:04", " 2026-12-28 14:03"),
            (" 2020-01-02T03:04:05", " 2026-12-28T14:03:07"),
            ("\t 2020-01-02 03:04:05  ", "\t 2026-12-28 14:03:07  "),
        ] {
            assert_eq!(edited(&note(before)), note(after));
        }
        for other in [
            "",
            " \"2020-01-02\"",
            " {{date}}",
            " [2020-01-02]",
            "\n  - 2020-01-02",
            " 2020-01-02T03:04:05Z",
            " 2020-01-02T03:04:05+02:00",
            " 2020-01-02T03:04:05.123",
            " 2020-01-02 # mine",
            " 2020-13-02",
            " 2020-02-30",
            " 2020-1-2",
            " 02-01-2020",
            " yesterday",
        ] {
            assert_eq!(edited(&note(other)), note(other), "{other}");
        }
    }

    #[test]
    fn other_names_are_used_when_the_note_has_them() {
        for name in [
            "Updated",
            "modified",
            "Date Modified",
            "last modified",
            "date updated",
            "EDITED",
            "\"date modified\"",
        ] {
            let note = |day: &str| format!("---\n{name}: {day}\na: 1\n---\n");
            assert_eq!(edited(&note("2020-01-01")), note("2026-12-28"), "{name}");
            assert_eq!(edited(&note("soon")), note("soon"), "nothing is added");
        }
        for name in ["created", "Date created", "creation date", "CREATED"] {
            assert_eq!(
                new(&format!("---\n{name}: 2020-01-01\n---\n")),
                format!("---\n{name}: 2020-01-01\nupdated: 2026-12-28T14:03:07\n---\n")
            );
        }
        // Ours counts first, and only one line changes.
        assert_eq!(
            edited("---\nmodified: 2020-01-01\nupdated: 2020-01-01\n---\n"),
            "---\nmodified: 2020-01-01\nupdated: 2026-12-28\n---\n"
        );
        let twice = "---\nupdated: 2020-01-01\nUpdated: 2020-01-01\n---\n";
        assert_eq!(edited(twice), twice);
        // Only a property of the note itself counts.
        assert_eq!(
            edited("---\na:\n  updated: 2020-01-01\n---\nupdated: 2020-01-01\n"),
            "---\na:\n  updated: 2020-01-01\nupdated: 2026-12-28T14:03:07\n---\nupdated: 2020-01-01\n"
        );
        assert!(is_updated("Date Modified") && !is_updated("created"));
    }

    #[derive(serde::Deserialize)]
    struct Cases {
        properties: Vec<(String, usize)>,
        unsure: Vec<String>,
        text: Vec<String>,
    }

    /// The editor's tests use the same file, so both agree on what properties are.
    fn cases() -> Cases {
        serde_json::from_str(include_str!("../../src/editor/properties.cases.json")).unwrap()
    }

    #[test]
    fn only_plain_properties_are_touched() {
        let cases = cases();
        for (text, keys) in &cases.properties {
            let Top::Properties(found) = top(text) else {
                panic!("{text:?}");
            };
            assert_eq!(found.keys.len(), *keys, "{text:?}");
            assert_ne!(edited(text), *text);
        }
        for text in &cases.unsure {
            assert_eq!(edited(text), *text);
            assert_eq!(new(text), *text);
        }
        for text in &cases.text {
            assert!(matches!(top(text), Top::Text { .. }), "{text:?}");
            assert_ne!(edited(text), *text);
        }
    }

    #[test]
    fn finds_the_lines_that_only_hold_a_date() {
        let text = "---\na: 2020-01-01\nCreated: 2020-01-01\nupdated: soon\nedited: 2020-01-01 10:00\n---\ncreated: 2020-01-01";
        assert_eq!(date_lines(text), [2, 4]);
        assert!(date_lines("created: 2020-01-01").is_empty());
    }

    /// Many made-up notes: without the lines of the dates, the text is what it was.
    #[test]
    fn taking_the_dates_out_gives_the_note_back() {
        const PIECES: [&str; 24] = [
            "---",
            "---",
            "---",
            "--- ",
            "----",
            "a: 1",
            "tags:",
            "- x",
            "  - y",
            "# c",
            "",
            " ",
            "text",
            "🦊 ąč",
            "\u{feff}",
            "x: \"q\"",
            "\"k\": v",
            "d: 2020-01-01",
            "...",
            "é:",
            ":",
            "'",
            "\t",
            "a\rb",
        ];
        let mut seed = 7u32;
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % below
        };
        let (mut same, mut inside, mut on_top) = (0, 0, 0);
        for _ in 0..50_000 {
            let mut text = String::new();
            if random(8) == 0 {
                text.push('\u{feff}');
            }
            if random(2) == 0 {
                text.push_str(["---\n", "---\r\n"][random(2)]);
            }
            for _ in 0..random(8) {
                text.push_str(PIECES[random(PIECES.len())]);
                text.push_str(["\n", "\n", "\r\n", ""][random(4)]);
            }
            for change in [New, Edited] {
                let out = stamp(&text, at(NOW), change);
                if out == text {
                    same += 1;
                    continue;
                }
                let mut left = out.clone();
                for (name, there) in [("created", change == New), ("updated", true)] {
                    let count = left.matches(&format!("{name}: {NOW}")).count();
                    assert_eq!(count, usize::from(there), "{text:?}");
                    for nl in ["\r\n", "\n"] {
                        left = left.replacen(&format!("{name}: {NOW}{nl}"), "", 1);
                    }
                }
                if left == text {
                    inside += 1;
                } else {
                    let from = if text.starts_with('\u{feff}') { 3 } else { 0 };
                    let empty = ["---\r\n---\r\n", "---\n---\n"];
                    let block = empty.iter().find(|block| left[from..].starts_with(**block));
                    left.replace_range(from..from + block.unwrap().len(), "");
                    assert_eq!(left, text);
                    on_top += 1;
                }
                // A later edit changes only the time.
                let later = stamp(&out, at("2027-01-02T03:04:05"), Edited);
                let old = format!("updated: {NOW}");
                assert_eq!(later, out.replacen(&old, "updated: 2027-01-02T03:04:05", 1));
            }
        }
        assert!(same > 1000 && inside > 1000 && on_top > 1000);
    }

    #[test]
    fn a_big_note_keeps_every_byte() {
        let body = "ąč 🦊 line\r\n".repeat(80_000);
        assert!(body.len() > 1_000_000);
        assert!(edited(&body).ends_with(&format!("---\r\n{body}")));
        let open = format!("---\n{}", "a: 1\n".repeat(200_000));
        assert_eq!(edited(&open), open);
    }
}
