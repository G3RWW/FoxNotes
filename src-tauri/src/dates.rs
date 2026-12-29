//! The dates a note keeps about itself: the properties `created` and `updated`, or the names
//! chosen for them, in local time, the way Obsidian writes a date and time. This is the only place
//! that decides what is written. When it isn't sure what the top of a note is, it leaves the note
//! exactly as it is.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use std::collections::BTreeMap;
use std::ops::Range;
use std::time::SystemTime;

/// What happened to the note. Only a new one gets `created`: for an old one it would be a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    New,
    Edited,
}

/// The names a note can already have for the two dates, in lower case. The first is ours, unless
/// another one is chosen.
const CREATED: [&str; 3] = ["created", "date created", "creation date"];
const UPDATED: [&str; 6] = [
    "updated",
    "modified",
    "date modified",
    "last modified",
    "date updated",
    "edited",
];

/// What Obsidian, or FoxNotes itself, uses for something else.
const TAKEN: [&str; 18] = [
    "tags",
    "tag",
    "aliases",
    "alias",
    "cssclasses",
    "cssclass",
    "publish",
    "permalink",
    "description",
    "image",
    "cover",
    "event",
    "calendar",
    "start",
    "end",
    "title",
    "due",
    "date",
];

/// The names of the two dates: the ones FoxNotes adds, and every one it knows.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Names {
    /// As they are added.
    created: String,
    updated: String,
    /// In lower case, the added one first.
    known_created: Vec<String>,
    #[serde(skip)]
    known_updated: Vec<String>,
}

impl Default for Names {
    fn default() -> Self {
        Self::of(CREATED[0].into(), UPDATED[0].into())
    }
}

impl Names {
    /// The names to add from now on; an empty one is the usual one. Refused, with the reason, when
    /// a note could not keep its date under it.
    pub fn new(created: &str, updated: &str) -> Result<Self, String> {
        let created = usable(created, CREATED[0], &UPDATED, "the last edit")?;
        let updated = usable(updated, UPDATED[0], &CREATED, "the creation date")?;
        if created.to_lowercase() == updated.to_lowercase() {
            return Err("The two dates need different names.".into());
        }
        Ok(Self::of(created, updated))
    }

    fn of(created: String, updated: String) -> Self {
        let known = |chosen: &str, others: &[&str]| {
            let chosen = chosen.to_lowercase();
            let others = others.iter().filter(|name| **name != chosen);
            let others: Vec<String> = others.map(|name| (*name).to_owned()).collect();
            [vec![chosen], others].concat()
        };
        Self {
            known_created: known(&created, &CREATED),
            known_updated: known(&updated, &UPDATED),
            created,
            updated,
        }
    }

    pub fn created(&self) -> &str {
        &self.created
    }

    pub fn updated(&self) -> &str {
        &self.updated
    }

    /// Whether `key` is a name for the date of the last edit.
    pub fn is_updated(&self, key: &str) -> bool {
        self.known_updated.contains(&key.trim().to_lowercase())
    }
}

/// `name` as it can be added to a note, or why it can't. `others` are the names of the other date.
fn usable(name: &str, usual: &str, others: &[&str], other: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(usual.into());
    }
    if name.chars().count() > 40 {
        return Err("Use a name of at most 40 characters.".into());
    }
    // Read back by this file, by props.rs (which stops at the first colon) and by Obsidian.
    let line = format!("{name}: 2026-12-29");
    let plain = key(&line) == Some((name, name.len()))
        && !name.contains(|c: char| c == ':' || c.is_control())
        && name.contains(char::is_alphabetic)
        && crate::safe::scalar(name).as_deref() == Some(name);
    if !plain {
        return Err(format!(
            "\"{name}\" can't be the name of a property. Use letters, digits and spaces."
        ));
    }
    let lower = name.to_lowercase();
    if others.contains(&lower.as_str()) {
        return Err(format!("\"{name}\" is already a name for {other}."));
    }
    if TAKEN.contains(&lower.as_str()) {
        return Err(format!("\"{name}\" is already used for something else."));
    }
    Ok(name.into())
}

/// The time to write in a note, and the names to write it under.
#[derive(Debug, Clone)]
pub struct Dating {
    pub now: NaiveDateTime,
    pub names: Names,
}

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

/// A file's time as local time.
pub fn local(time: SystemTime) -> NaiveDateTime {
    chrono::DateTime::<chrono::Local>::from(time).naive_local()
}

/// `text` with its dates brought up to now, or as it is when `dating` is `None` (dates are off).
pub fn dated(text: String, dating: Option<&Dating>, change: Change) -> String {
    match dating {
        Some(dating) => stamp(&text, dating.now, change, &dating.names),
        None => text,
    }
}

/// `text` with its dates brought up to `now`. Changes only the date's own line, or adds lines.
pub fn stamp(text: &str, now: NaiveDateTime, change: Change, names: &Names) -> String {
    let top = top(text);
    let created = (change == Change::New).then_some(now);
    // The lines come after every date that is there, so the places found stay right.
    let mut out = match insert(&top, created, Some(now), names) {
        Some(insert) => insert.into_text(text),
        None => text.to_owned(),
    };
    if let Top::Properties(found) = top
        && let Some(name) = first_of(&found, &names.known_updated)
    {
        let mut same = found.keys.iter().filter(|key| key.name == *name);
        // Twice the same name is broken, and no one can say which of them counts.
        if let (Some(key), None) = (same.next(), same.next())
            && let Some(fresh) = refreshed(&text[key.value.clone()], now)
        {
            out.replace_range(key.value.clone(), &fresh);
        }
    }
    out
}

/// The lines that give a note its missing dates.
#[derive(Debug, PartialEq, Eq)]
pub struct Insert {
    /// Where they go in the text, in bytes.
    pub at: usize,
    pub lines: String,
    pub created: bool,
    pub updated: bool,
}

impl Insert {
    pub fn into_text(&self, text: &str) -> String {
        [&text[..self.at], &self.lines, &text[self.at..]].concat()
    }
}

/// The lines for the dates that are given and that the note has under no known name, or nothing.
fn insert(
    top: &Top,
    created: Option<NaiveDateTime>,
    updated: Option<NaiveDateTime>,
    names: &Names,
) -> Option<Insert> {
    let (at, nl, block) = match top {
        Top::Unsure => return None,
        Top::Text { from, nl } => (*from, nl, true),
        Top::Properties(found) => (found.close, &found.nl, false),
    };
    let missing = |known: &[String]| match top {
        Top::Properties(found) => first_of(found, known).is_none(),
        _ => true,
    };
    let created = created.filter(|_| missing(&names.known_created));
    let updated = updated.filter(|_| missing(&names.known_updated));
    let line = |name: &str, time: Option<NaiveDateTime>| {
        time.map(|time| format!("{name}: {}{nl}", time.format(FULL)))
            .unwrap_or_default()
    };
    let mut lines = line(&names.created, created) + &line(&names.updated, updated);
    if lines.is_empty() {
        return None;
    }
    if block {
        lines = format!("---{nl}{lines}---{nl}");
    }
    Some(Insert {
        at,
        lines,
        created: created.is_some(),
        updated: updated.is_some(),
    })
}

/// What a note without all its dates can get from its file.
#[derive(Debug, PartialEq, Eq)]
pub enum FromFile {
    /// Nothing is missing, or what is missing isn't known.
    Nothing,
    /// The top of the note is unclear.
    Unsure,
    Add(Insert),
}

/// The missing dates of a note with this `text`, whose file was made at `made` and last changed at
/// `modified`. The creation time only counts when it isn't later than that (see `shown`), nor than
/// the note's own date of the last edit: copies and sync give a file a new one.
pub fn from_file(
    text: &str,
    made: Option<NaiveDateTime>,
    modified: NaiveDateTime,
    names: &Names,
) -> FromFile {
    let top = top(text);
    if matches!(top, Top::Unsure) {
        return FromFile::Unsure;
    }
    let own = match &top {
        Top::Properties(found) => kept(&keys_of(text, found), &names.known_updated),
        _ => None,
    };
    let made = made.filter(|made| *made <= modified && own.is_none_or(|own| !own.is_before(*made)));
    match insert(&top, made, Some(modified), names) {
        Some(insert) => FromFile::Add(insert),
        None => FromFile::Nothing,
    }
}

/// The first of `names` that the note has.
fn first_of<'a>(found: &Properties, names: &'a [String]) -> Option<&'a String> {
    let has = |name: &&String| found.keys.iter().any(|key| key.name == **name);
    names.iter().find(has)
}

/// Which lines at the top of a note hold only one of its two dates, as line numbers from 0.
pub fn date_lines(text: &str, names: &Names) -> Vec<usize> {
    let Top::Properties(found) = top(text) else {
        return Vec::new();
    };
    let is_date = |key: &&Key| {
        (names.known_created.contains(&key.name) || names.known_updated.contains(&key.name))
            && form(&text[key.value.clone()]).is_some()
    };
    let dates = found.keys.iter().filter(is_date);
    dates.map(|key| key.line).collect()
}

/// A date as it is shown: `YYYY-MM-DDTHH:MM:SS` in local time, or `YYYY-MM-DD` when only the day
/// is known.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Shown {
    pub at: String,
    /// Why it is only about right; `None` when it is the note's own date.
    pub about: Option<About>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum About {
    /// The note has no date of its own, so this is the file's.
    File,
    /// The file changed after the note's own date, so this is the file's.
    Changed,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct NoteDates {
    pub created: Option<Shown>,
    pub edited: Option<Shown>,
}

/// A date the note keeps.
#[derive(Clone, Copy)]
enum Kept {
    Time(NaiveDateTime),
    Day(NaiveDate),
}

impl Kept {
    /// Whether `time` is after this date, by more than a minute or, for a day, on a later day.
    fn is_before(self, time: NaiveDateTime) -> bool {
        match self {
            Kept::Time(kept) => time - kept > TimeDelta::minutes(1),
            Kept::Day(day) => time.date() > day,
        }
    }

    fn shown(self, about: Option<About>) -> Shown {
        let at = match self {
            Kept::Time(time) => time.format(FULL),
            Kept::Day(day) => day.and_time(NaiveTime::MIN).format(DAY),
        };
        Shown {
            at: at.to_string(),
            about,
        }
    }
}

/// What the top of a note says under each name, in lower case: the value when it is plainly a date
/// and the name is there once, else nothing. The index keeps this, so that the note list decides a
/// date from the same things as the line under the title.
pub fn keys(text: &str) -> BTreeMap<String, String> {
    match top(text) {
        Top::Properties(found) => keys_of(text, &found),
        _ => BTreeMap::new(),
    }
}

fn keys_of(text: &str, found: &Properties) -> BTreeMap<String, String> {
    let mut keys = BTreeMap::new();
    for key in &found.keys {
        let value = &text[key.value.clone()];
        let date = form(value).map_or("", |_| value).to_owned();
        keys.entry(key.name.clone())
            // Twice the same name is broken.
            .and_modify(|seen: &mut String| seen.clear())
            .or_insert(date);
    }
    keys
}

/// The note's date under the first of `names` it has, when that is plainly a date.
fn kept(keys: &BTreeMap<String, String>, names: &[String]) -> Option<Kept> {
    let value = names.iter().find_map(|name| keys.get(name))?;
    match form(value)? {
        DAY => NaiveDate::parse_from_str(value, DAY).ok().map(Kept::Day),
        form => NaiveDateTime::parse_from_str(value, form)
            .ok()
            .map(Kept::Time),
    }
}

/// The dates to show for a note with this `text`, whose file the system says was made at `made`
/// and last changed at `modified`. The note's own dates come first.
pub fn shown(
    text: &str,
    made: Option<NaiveDateTime>,
    modified: Option<NaiveDateTime>,
    names: &Names,
) -> NoteDates {
    shown_from(&keys(text), made, modified, names)
}

/// `shown` for a note of which only its `keys` are at hand.
pub fn shown_from(
    keys: &BTreeMap<String, String>,
    made: Option<NaiveDateTime>,
    modified: Option<NaiveDateTime>,
    names: &Names,
) -> NoteDates {
    let created = kept(keys, &names.known_created);
    let updated = kept(keys, &names.known_updated);
    let edited = match (updated, modified) {
        (Some(kept), Some(time)) if kept.is_before(time) => {
            Some((Kept::Time(time), Some(About::Changed)))
        }
        (Some(kept), _) => Some((kept, None)),
        (None, time) => time.map(|time| (Kept::Time(time), Some(About::File))),
    };
    // Copies and sync give a file a new creation time, later than its last edit.
    let believable = |made: &NaiveDateTime| edited.is_none_or(|(kept, _)| !kept.is_before(*made));
    let created = match created {
        Some(kept) => Some(kept.shown(None)),
        None => made
            .filter(believable)
            .map(|time| Kept::Time(time).shown(Some(About::File))),
    };
    NoteDates {
        created,
        edited: edited.map(|(kept, about)| kept.shown(about)),
    }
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
        stamp(text, at(NOW), New, &Names::default())
    }

    fn edited(text: &str) -> String {
        stamp(text, at(NOW), Edited, &Names::default())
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
        let dating = Dating {
            now: at(NOW),
            names: Names::default(),
        };
        assert_eq!(dated("text".into(), Some(&dating), New), new("text"));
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
        let names = Names::default();
        assert!(names.is_updated("Date Modified") && !names.is_updated("created"));
    }

    #[test]
    fn only_names_that_can_be_read_back_are_accepted() {
        let names = Names::new("  Made on ", "").unwrap();
        assert_eq!((names.created(), names.updated()), ("Made on", "updated"));
        assert_eq!(Names::new("", " "), Ok(Names::default()));
        let forty = "ą".repeat(40);
        for good in [
            "modified",
            "Last Modified",
            "laiks 🦊",
            "a_b-c",
            "v1.2",
            &forty,
        ] {
            let names = Names::new("made", good).unwrap();
            let note = stamp("---\na: 1\n---\n", at(NOW), New, &names);
            assert_eq!(
                note,
                format!("---\na: 1\nmade: {NOW}\n{good}: {NOW}\n---\n")
            );
            assert_eq!(crate::props::properties(&note)[good], NOW);
            assert_eq!(date_lines(&note, &names), [2, 3]);
            assert!(names.is_updated(good));
        }
        let long = "a".repeat(41);
        for bad in [
            &long,
            "a: b",
            "a:b",
            "a:",
            "a\nb",
            "a\rb",
            "a\tb",
            "a #b",
            "#a",
            "- a",
            "-a",
            "?",
            "\"a\"",
            "'a'",
            "[a",
            "{a",
            "*a",
            "&a",
            "!a",
            "|",
            ">a",
            "%a",
            "@a",
            "`a",
            "---",
            "<<",
            "=",
            "12",
            "2020-01-01",
            "yes",
            "null",
            "\u{feff}a",
            "a\u{2028}b",
            "tags",
            "Aliases",
            "date",
            "Event",
            "due",
            "TITLE",
            "cssclasses",
        ] {
            assert!(Names::new(bad, "").is_err(), "{bad:?}");
            assert!(Names::new("", bad).is_err(), "{bad:?}");
        }
        for (created, updated) in [
            ("same", "Same"),
            ("Modified", ""),
            ("updated", ""),
            ("", "date created"),
            ("", "Created"),
            ("updated", "created"),
        ] {
            assert!(Names::new(created, updated).is_err(), "{created} {updated}");
        }
    }

    #[test]
    fn chosen_names_come_first_and_the_usual_ones_stay_known() {
        let names = Names::new("Made", "Changed").unwrap();
        let both = format!("Made: {NOW}\nChanged: {NOW}\n");
        assert_eq!(
            stamp("x", at(NOW), New, &names),
            format!("---\n{both}---\nx")
        );
        // No second date next to one with another known name.
        for note in [
            "---\ncreated: 2020-01-01\nupdated: 2020-01-01\n---\n",
            "---\nMADE: 2020-01-01\nDate Modified: 2020-01-01\n---\n",
        ] {
            let fresh = note.replacen("d: 2020-01-01\n---", "d: 2026-12-28\n---", 1);
            assert_eq!(stamp(note, at(NOW), New, &names), fresh);
            let later = at("2026-12-28T00:00:00");
            assert_eq!(
                from_file(note, Some(later), later, &names),
                FromFile::Nothing
            );
        }
        let note = "---\nupdated: 2020-01-01\nchanged: 2020-01-02\ncreated: 2020-01-03\nmade: 2020-01-04\n---\n";
        let found = shown(note, None, None, &names);
        assert_eq!(found.created.unwrap().at, "2020-01-04");
        assert_eq!(found.edited.unwrap().at, "2020-01-02");
        assert_eq!(
            stamp(note, at(NOW), Edited, &names),
            note.replace("2020-01-02", "2026-12-28")
        );
        assert_eq!(date_lines(note, &names), [1, 2, 3, 4]);
        assert!(names.is_updated("CHANGED") && names.is_updated("updated"));
        assert!(!names.is_updated("made"));
        let json = serde_json::to_value(&names).unwrap();
        assert_eq!(
            json["knownCreated"],
            serde_json::json!(["made", "created", "date created", "creation date"])
        );
    }

    #[test]
    fn a_creation_time_after_an_edit_is_not_added() {
        let day = "2026-12-16T10:00:00";
        let created = |text: &str, made: &str| {
            let found = from_file(text, Some(at(made)), at(day), &Names::default());
            matches!(found, FromFile::Add(insert) if insert.created)
        };
        assert!(created("x", day) && created("", "2026-12-01T00:00:00"));
        assert!(!created("x", "2026-12-16T10:00:01"));
        let own = "---\nupdated: 2026-12-10\n---\n";
        assert!(created(own, "2026-12-10T12:00:00"));
        assert!(!created(own, "2026-12-11T00:00:00"));
        assert_eq!(
            from_file("---\nx", None, at(day), &Names::default()),
            FromFile::Unsure
        );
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
        assert_eq!(date_lines(text, &Names::default()), [2, 4]);
        assert!(date_lines("created: 2020-01-01", &Names::default()).is_empty());
    }

    fn dates(
        text: &str,
        made: Option<&str>,
        modified: &str,
    ) -> [Option<(String, Option<About>)>; 2] {
        let found = shown(text, made.map(at), Some(at(modified)), &Names::default());
        [found.created, found.edited].map(|date| date.map(|d| (d.at, d.about)))
    }

    fn own(at: &str) -> Option<(String, Option<About>)> {
        Some((at.into(), None))
    }

    fn file(at: &str, about: About) -> Option<(String, Option<About>)> {
        Some((at.into(), Some(about)))
    }

    #[test]
    fn shows_the_notes_own_dates() {
        let note = "---\ncreated: 2026-12-16T14:03:00\nupdated: 2026-12-16 18:41\n---\n";
        let both = [own("2026-12-16T14:03:00"), own("2026-12-16T18:41:00")];
        let found = dates(note, Some("2026-12-20T00:00:00"), "2026-12-16T18:42:00");
        assert_eq!(found, both);
        let other = "---\nDate Created: 2025-01-02\nModified: 2026-12-16\n---\n";
        assert_eq!(
            dates(other, None, "2026-12-16T23:59:59"),
            [own("2025-01-02"), own("2026-12-16")]
        );
        // A date in the future is given as it is; the editor words it.
        let later = "---\nupdated: 2030-01-01T10:00:00\n---\n";
        let found = dates(later, None, "2026-12-16T10:00:00");
        assert_eq!(found[1], own("2030-01-01T10:00:00"));
    }

    #[test]
    fn falls_back_to_the_files_times() {
        let made = Some("2026-12-01T08:00:00");
        let modified = "2026-12-16T10:00:00";
        let both = [
            file("2026-12-01T08:00:00", About::File),
            file(modified, About::File),
        ];
        for text in [
            "text",
            "---\ncreated: soon\nupdated: 2026-12-16T10:00:00Z\n---\n",
            "---\nupdated: 2020-01-01\nupdated: 2020-01-01\n---\n",
        ] {
            assert_eq!(dates(text, made, modified), both, "{text}");
        }
        assert_eq!(dates("text", None, modified)[0], None);
        assert_eq!(
            dates("text", Some("2026-12-17T00:00:00"), modified)[0],
            None
        );
    }

    #[test]
    fn a_file_changed_after_its_own_date_shows_the_files_time() {
        let note = |updated: &str| format!("---\nupdated: {updated}\n---\n");
        let modified = "2026-12-17T00:00:30";
        for updated in ["2026-12-16T23:59:29", "2026-12-16"] {
            let found = dates(&note(updated), None, modified);
            assert_eq!(found[1], file(modified, About::Changed), "{updated}");
        }
        for updated in ["2026-12-16T23:59:30", "2026-12-17"] {
            assert_eq!(dates(&note(updated), None, modified)[1], own(updated));
        }
        // Creation is judged against the date that is shown.
        let made = Some("2026-12-17T00:00:00");
        let found = dates(&note("2026-12-16"), made, modified);
        assert_eq!(found[0], file("2026-12-17T00:00:00", About::File));
        assert_eq!(
            dates(&note("2026-12-16"), made, "2026-12-16T12:00:00")[0],
            None
        );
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
                let out = stamp(&text, at(NOW), change, &Names::default());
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
                let later = stamp(&out, at("2027-01-02T03:04:05"), Edited, &Names::default());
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
