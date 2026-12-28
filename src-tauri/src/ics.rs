//! Reads iCalendar (`.ics`) files for the Calendar screen. It never writes one.
//!
//! The files come from outside, so nothing in them is trusted: a broken event is skipped and
//! counted, and rules that repeat without end stop at the limits below. The release build aborts
//! on a panic, so every date is worked out with checked sums, and only rules that the `rrule`
//! crate handles in a short time reach it (`rule`).
//!
//! Repeats are worked out on the clock of the event's own time zone, and each time becomes a
//! real moment afterwards. That way 09:30 stays 09:30 when the clocks change.

use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeDelta};
use chrono::{TimeZone, Weekday};
use rrule::{Frequency, NWeekday, RRule, RRuleSet, Tz, Unvalidated};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The longest range of days one request may ask for.
const MAX_DAYS: i64 = 62;
/// Repeats looked at for one rule before giving up on it.
const MAX_STEPS: usize = 100_000;
/// Repeats of one rule kept in one request.
const MAX_PER_RULE: usize = 2_000;
/// Events in one answer.
const MAX_EVENTS: usize = 5_000;
/// Time for all the rules of one request together.
const MAX_TIME: Duration = Duration::from_secs(3);
/// The longest an event may last, in days. Longer ones are shortened to this.
const MAX_LENGTH: i64 = 36_600;
const DAY: i64 = 86_400;
const YEAR: i64 = 366;

/// One event as the Calendar screen shows it, in the PC's local time.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub title: String,
    pub calendar: String,
    pub all_day: bool,
    /// `YYYY-MM-DD` for an all-day event, else `YYYY-MM-DDTHH:MM`.
    pub start: String,
    /// Where it ends, in the same form. For an all-day event this is the day after the last one.
    pub end: String,
    /// The `event` property of a meeting note for it, so that the note is found again.
    pub event_property: String,
}

#[derive(Debug, Default, serde::Serialize)]
pub struct Found {
    pub events: Vec<Shown>,
    /// Some were left out because of the limits.
    pub cut: bool,
}

/// One file, read.
#[derive(Debug, Default)]
pub struct Calendar {
    /// The name the file gives itself.
    pub name: Option<String>,
    /// Events that couldn't be read.
    pub skipped: usize,
    events: Vec<Event>,
    /// For each UID, the original times of the occurrences that were changed or cancelled.
    replaced: HashMap<String, Vec<Stamp>>,
}

#[derive(Debug)]
struct Event {
    uid: Option<String>,
    title: String,
    start: Stamp,
    length: Length,
    rule: Option<(RRule, Option<Until>)>,
    extra: Vec<Stamp>,
    left_out: Vec<Stamp>,
    /// This is one changed occurrence of a repeating event.
    is_change: bool,
}

/// A date or a time as the file writes it. Midnight when it is only a date.
#[derive(Debug, Clone)]
struct Stamp {
    wall: NaiveDateTime,
    zone: Zone,
    all_day: bool,
}

/// How long an event lasts: days on the calendar, then seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Length {
    days: i64,
    seconds: i64,
}

/// The last moment a rule may repeat at.
#[derive(Debug, Clone, Copy)]
enum Until {
    Day(NaiveDate),
    Wall(NaiveDateTime),
    Utc(NaiveDateTime),
}

#[derive(Debug, Clone)]
enum Zone {
    /// No time zone given: the PC's own.
    Local,
    Known(Tz),
    /// Described only by the file itself.
    Own(Arc<OwnZone>),
}

#[derive(Debug)]
struct OwnZone {
    /// Seconds ahead of UTC in winter.
    standard: i64,
    /// The changes to winter and to summer time, when the zone has them.
    changes: Option<[Change; 2]>,
}

/// A change of the clocks that comes back every year.
#[derive(Debug)]
struct Change {
    from: i64,
    to: i64,
    month: u32,
    /// 2 is the second such weekday of the month, -1 the last.
    nth: i16,
    weekday: Weekday,
    time: NaiveTime,
}

impl Change {
    /// The first clock time in `year` that counts with the new offset. A time the clocks skip
    /// still counts with the old one, as RFC 5545 wants.
    fn begins(&self, year: i32) -> Option<NaiveDateTime> {
        let day = |n| NaiveDate::from_weekday_of_month_opt(year, self.month, self.weekday, n);
        let date = match u8::try_from(self.nth) {
            Ok(n) => day(n)?,
            Err(_) => {
                let back = usize::try_from(-self.nth - 1).ok()?;
                (1..=5).rev().filter_map(day).nth(back)?
            }
        };
        let skipped = TimeDelta::seconds((self.to - self.from).max(0));
        date.and_time(self.time).checked_add_signed(skipped)
    }
}

impl OwnZone {
    fn offset(&self, wall: NaiveDateTime) -> i64 {
        let Some(changes) = &self.changes else {
            return self.standard;
        };
        [wall.year() - 1, wall.year()]
            .into_iter()
            .flat_map(|year| changes.iter().map(move |c| (c.begins(year), c.to)))
            .filter_map(|(begins, to)| Some((begins?, to)))
            .filter(|(begins, _)| *begins <= wall)
            .max_by_key(|(begins, _)| *begins)
            .map_or(self.standard, |(_, to)| to)
    }
}

impl Zone {
    /// The moment, in seconds since 1970, when a clock in this zone shows `wall`.
    fn moment(&self, wall: NaiveDateTime, home: Tz) -> Option<i64> {
        let tz = match self {
            Zone::Own(own) => return Some(wall.and_utc().timestamp() - own.offset(wall)),
            Zone::Known(tz) => *tz,
            Zone::Local => home,
        };
        // Of a time that comes twice, the first.
        if let Some(time) = tz.from_local_datetime(&wall).earliest() {
            return Some(time.timestamp());
        }
        // The clocks skip this time. It counts with the offset from before the change.
        let before = wall.checked_sub_signed(TimeDelta::days(1))?;
        let before = tz.from_local_datetime(&before).earliest()?;
        Some(wall.and_utc().timestamp() - i64::from(before.offset().fix().local_minus_utc()))
    }
}

/// The lines of the file with folded ones joined. Joined as bytes, because some programs fold in
/// the middle of a letter.
fn each_line(bytes: &[u8], mut each: impl FnMut(&str)) {
    let mut line: Vec<u8> = Vec::new();
    for piece in bytes.split(|b| *b == b'\n') {
        let piece = piece.strip_suffix(b"\r").unwrap_or(piece);
        if let Some(b' ' | b'\t') = piece.first() {
            line.extend_from_slice(&piece[1..]);
            continue;
        }
        if !line.is_empty() {
            each(&String::from_utf8_lossy(&line));
        }
        line.clear();
        line.extend_from_slice(piece);
    }
    if !line.is_empty() {
        each(&String::from_utf8_lossy(&line));
    }
}

/// One line of an event: `DTSTART;TZID="Europe/Vilnius":20261216T093000`.
#[derive(Debug)]
struct Property {
    name: String,
    tzid: Option<String>,
    value: String,
}

/// Everything read from an event. Who was invited, the description and links are never kept.
const WANTED: [&str; 10] = [
    "UID",
    "SUMMARY",
    "DTSTART",
    "DTEND",
    "DURATION",
    "STATUS",
    "RRULE",
    "RDATE",
    "EXDATE",
    "RECURRENCE-ID",
];

fn property(line: &str) -> Option<Property> {
    let mut quoted = false;
    let colon = line.find(|c| {
        quoted ^= c == '"';
        c == ':' && !quoted
    })?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut quoted = false;
    let mut parts = head.split(|c| {
        quoted ^= c == '"';
        c == ';' && !quoted
    });
    let name = parts.next()?.trim().to_ascii_uppercase();
    let tzid = parts.find_map(|part| {
        let (key, id) = part.split_once('=')?;
        key.trim()
            .eq_ignore_ascii_case("TZID")
            .then(|| id.trim().trim_matches('"').to_owned())
    });
    Some(Property {
        name,
        tzid,
        value: value.trim().to_owned(),
    })
}

/// Text from the file as one short line.
fn text(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    // A title of millions of letters would only slow the screen down.
    while let Some(c) = chars.next()
        && out.len() < 500
    {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n' | 'N') | None => ' ',
                Some(escaped) => escaped,
            },
            c if c.is_control() => ' ',
            c => c,
        });
    }
    out.trim().to_owned()
}

fn digits(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `20261216`, `20261216T093000` or `20261216T093000Z`: the time, whether it is only a date, and
/// whether it is in UTC.
fn date_time(value: &str) -> Option<(NaiveDateTime, bool, bool)> {
    let value = value.trim();
    if !value.is_ascii() {
        return None;
    }
    let (value, utc) = match value.strip_suffix(['Z', 'z']) {
        Some(rest) => (rest, true),
        None => (value, false),
    };
    let (date, time) = match value.split_once(['T', 't']) {
        Some((date, time)) => (date, Some(time)),
        None => (value, None),
    };
    if date.len() != 8 {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(
        i32::try_from(digits(&date[..4])?).ok()?,
        digits(&date[4..6])?,
        digits(&date[6..])?,
    )?;
    let Some(time) = time else {
        return Some((date.and_time(NaiveTime::MIN), true, false));
    };
    if time.len() != 6 {
        return None;
    }
    // A leap second counts as the one before it.
    let second = digits(&time[4..])?;
    let second = if second == 60 { 59 } else { second };
    let time = NaiveTime::from_hms_opt(digits(&time[..2])?, digits(&time[2..4])?, second)?;
    Some((date.and_time(time), false, utc))
}

/// `P1D`, `PT1H30M`, `P2W`.
fn duration(value: &str) -> Option<Length> {
    let value = value.trim().to_ascii_uppercase();
    let rest = value
        .strip_prefix('+')
        .unwrap_or(&value)
        .strip_prefix('P')?;
    let (mut length, mut number, mut in_time) = (Length::default(), String::new(), false);
    for c in rest.chars() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        if c == 'T' && number.is_empty() {
            in_time = true;
            continue;
        }
        let n = i64::from(digits(&number)?);
        number.clear();
        match (c, in_time) {
            ('W', false) => length.days += n * 7,
            ('D', false) => length.days += n,
            ('H', true) => length.seconds += n * 3600,
            ('M', true) => length.seconds += n * 60,
            ('S', true) => length.seconds += n,
            _ => return None,
        }
    }
    number.is_empty().then_some(length)
}

/// A rule for `rrule`, without its UNTIL, which `walk` checks itself. Refused when it means
/// nothing to a calendar or could keep the crate busy for minutes.
fn rule(value: &str) -> Option<(RRule<Unvalidated>, Option<Until>)> {
    let value = value.trim().to_ascii_uppercase();
    let known = |b: u8| b.is_ascii_alphanumeric() || b"=;,+-".contains(&b);
    if value.len() > 2_000 || !value.bytes().all(known) {
        return None;
    }
    let mut until = None;
    let mut parts = Vec::new();
    for part in value.split(';').filter(|p| !p.is_empty()) {
        match part.strip_prefix("UNTIL=") {
            Some(end) => {
                until = Some(match date_time(end)? {
                    (wall, true, _) => Until::Day(wall.date()),
                    (wall, _, true) => Until::Utc(wall),
                    (wall, ..) => Until::Wall(wall),
                });
            }
            None => parts.push(part),
        }
    }
    let rule: RRule<Unvalidated> = parts.join(";").parse().ok()?;
    let times = [
        rule.get_by_hour(),
        rule.get_by_minute(),
        rule.get_by_second(),
    ];
    let per_day: usize = times.iter().map(|t| t.len().max(1)).product();
    let freq = rule.get_freq();
    let often = matches!(freq, Frequency::Minutely | Frequency::Secondly);
    // "The second Tuesday" needs a month or a year to count in.
    let counts_days = |d: &NWeekday| matches!(d, NWeekday::Nth(..));
    let no_month = !matches!(freq, Frequency::Monthly | Frequency::Yearly);
    let refused = rule.get_interval() == 0
        || per_day > 100
        || (often && times.iter().any(|t| !t.is_empty()))
        || (no_month && rule.get_by_weekday().iter().any(counts_days));
    (!refused).then_some((rule, until))
}

/// A `VTIMEZONE` while it is read.
#[derive(Default)]
struct RawZone {
    id: String,
    /// Whether it is daylight time, and its lines.
    parts: Vec<(bool, Vec<Property>)>,
}

/// `+0200`, `-0330`, in seconds.
fn offset(value: &str) -> Option<i64> {
    let (sign, rest) = match value.trim().split_at_checked(1)? {
        ("+", rest) => (1, rest),
        ("-", rest) => (-1, rest),
        _ => return None,
    };
    let hours = i64::from(digits(rest.get(..2)?)?);
    let minutes = i64::from(digits(rest.get(2..4)?)?);
    (hours < 24 && minutes < 60).then_some(sign * (hours * 3600 + minutes * 60))
}

impl RawZone {
    /// The zone when it is simple: one offset all year, or one yearly change each way.
    fn read(&self) -> Option<OwnZone> {
        let get = |part: &[Property], name: &str| {
            let found = part.iter().find(|p| p.name == name)?;
            Some(found.value.clone())
        };
        let change = |part: &[Property]| {
            let (rule, until) = rule(&get(part, "RRULE")?)?;
            let ([month], [NWeekday::Nth(nth, weekday)]) =
                (rule.get_by_month(), rule.get_by_weekday())
            else {
                return None;
            };
            let yearly = rule.get_freq() == Frequency::Yearly
                && rule.get_interval() == 1
                && rule.get_count().is_none()
                && until.is_none()
                && rule.get_by_month_day().is_empty()
                && (1..=5).contains(&nth.unsigned_abs());
            yearly.then_some(Change {
                from: offset(&get(part, "TZOFFSETFROM")?)?,
                to: offset(&get(part, "TZOFFSETTO")?)?,
                month: u32::from(*month),
                nth: *nth,
                weekday: *weekday,
                time: date_time(&get(part, "DTSTART")?)?.0.time(),
            })
        };
        match self.parts.as_slice() {
            [(false, only)] => Some(OwnZone {
                standard: offset(&get(only, "TZOFFSETTO")?)?,
                changes: None,
            }),
            [(a, first), (b, second)] if a != b => {
                let changes = [change(first)?, change(second)?];
                let standard = if *a { changes[1].to } else { changes[0].to };
                Some(OwnZone {
                    standard,
                    changes: Some(changes),
                })
            }
            _ => None,
        }
    }
}

/// The IANA name of a time zone Windows calls `name`, such as "FLE Standard Time".
#[cfg(windows)]
fn windows_zone(name: &str) -> Option<String> {
    use windows_sys::Win32::Globalization::ucal_getTimeZoneIDForWindowsID;

    let wide: Vec<u16> = name.encode_utf16().collect();
    let mut id = [0u16; 128];
    let mut status = 0;
    // SAFETY: both buffers are passed with their own lengths and live through the call. No
    // region (null) means the zone's main place.
    let length = unsafe {
        ucal_getTimeZoneIDForWindowsID(
            wide.as_ptr(),
            i32::try_from(wide.len()).ok()?,
            std::ptr::null(),
            id.as_mut_ptr(),
            128,
            &mut status,
        )
    };
    let id = id.get(..usize::try_from(length).ok()?)?;
    (status <= 0 && !id.is_empty()).then(|| String::from_utf16_lossy(id))
}

#[cfg(not(windows))]
fn windows_zone(_name: &str) -> Option<String> {
    None
}

/// A time zone by its IANA name, also after a prefix ("/mozilla.org/20070129_1/Europe/Vilnius"),
/// or by its Windows name.
fn named_zone(id: &str) -> Option<Tz> {
    let iana = |name: &str| name.parse::<chrono_tz::Tz>().ok().map(Tz::from);
    if id.is_empty() || id.len() > 200 {
        return None;
    }
    let mut rest = Some(id);
    while let Some(name) = rest {
        if let Some(tz) = iana(name) {
            return Some(tz);
        }
        rest = name.split_once('/').map(|(_, tail)| tail);
    }
    iana(&windows_zone(id)?)
}

/// The time zones of one file, each looked up once.
struct Zones {
    own: Vec<RawZone>,
    found: HashMap<String, Zone>,
}

impl Zones {
    fn get(&mut self, id: &str) -> Zone {
        if let Some(zone) = self.found.get(id) {
            return zone.clone();
        }
        // No calendar uses this many; looking each one up would take too long.
        if self.found.len() >= 1_000 {
            return Zone::Local;
        }
        let own = || self.own.iter().find(|z| z.id == id)?.read();
        let zone = match named_zone(id) {
            Some(tz) => Zone::Known(tz),
            None => own().map_or(Zone::Local, |own| Zone::Own(Arc::new(own))),
        };
        self.found.insert(id.to_owned(), zone.clone());
        zone
    }

    /// Every date in a line; ones that can't be read are left out.
    fn stamps(&mut self, property: &Property) -> Vec<Stamp> {
        let named = match &property.tzid {
            Some(id) => self.get(id),
            None => Zone::Local,
        };
        let stamp = |value: &str| {
            // shortcut: of a period (`start/end`) only the start counts; no calendar app seen
            // writes them.
            let (wall, all_day, utc) = date_time(value.split('/').next()?)?;
            let zone = if utc {
                Zone::Known(Tz::UTC)
            } else {
                named.clone()
            };
            Some(Stamp {
                wall,
                zone,
                all_day,
            })
        };
        property.value.split(',').filter_map(stamp).collect()
    }
}

/// An event from its lines, or nothing when it can't be read.
fn event(lines: &[Property], zones: &mut Zones) -> Option<Event> {
    let get = |name: &str| lines.iter().find(|p| p.name == name);
    let start = zones.stamps(get("DTSTART")?).into_iter().next()?;

    let mut length = if let Some(end) = get("DTEND") {
        let end = zones.stamps(end).into_iter().next()?;
        let walls = end.wall - start.wall;
        if start.all_day {
            Length {
                days: walls.num_days(),
                seconds: 0,
            }
        } else {
            let known = !matches!(start.zone, Zone::Local) && !matches!(end.zone, Zone::Local);
            let seconds = if known {
                // Neither is in local time, so which zone stands for it doesn't matter.
                end.zone.moment(end.wall, Tz::UTC)? - start.zone.moment(start.wall, Tz::UTC)?
            } else {
                walls.num_seconds()
            };
            Length { days: 0, seconds }
        }
    } else if let Some(value) = get("DURATION") {
        duration(&value.value)?
    } else {
        Length::default()
    };
    if start.all_day {
        // An all-day event without an end, or with one on its own day, lasts that day.
        length = Length {
            days: (length.days + length.seconds / DAY).max(1),
            seconds: 0,
        };
    }
    length.days = length.days.clamp(0, MAX_LENGTH);
    length.seconds = length.seconds.clamp(0, MAX_LENGTH * DAY);

    let is_change = get("RECURRENCE-ID").is_some();
    let mut repeats = None;
    let (mut extra, mut left_out) = (Vec::new(), Vec::new());
    if !is_change {
        if let Some(line) = get("RRULE") {
            let (rule, until) = rule(&line.value)?;
            let wall = start.wall.and_utc().with_timezone(&Tz::UTC);
            repeats = Some((rule.validate(wall).ok()?, until));
        }
        for line in lines {
            match line.name.as_str() {
                "RDATE" => extra.extend(zones.stamps(line)),
                "EXDATE" => left_out.extend(zones.stamps(line)),
                _ => {}
            }
        }
    }
    Some(Event {
        uid: get("UID")
            .map(|p| p.value.clone())
            .filter(|u| !u.is_empty()),
        title: get("SUMMARY").map(|p| text(&p.value)).unwrap_or_default(),
        start,
        length,
        rule: repeats,
        extra,
        left_out,
        is_change,
    })
}

/// Read a calendar file. Fails only when it isn't one.
pub fn parse(bytes: &[u8]) -> Result<Calendar, String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut calendar = Calendar::default();
    let mut is_calendar = None;
    let mut raw_events: Vec<Vec<Property>> = Vec::new();
    let mut raw_event: Option<Vec<Property>> = None;
    let mut raw_zones: Vec<RawZone> = Vec::new();
    let mut in_zone = false;
    // How deep the line is in parts of an event that don't matter, such as an alarm.
    let mut inside = 0usize;

    each_line(bytes, |line| {
        let line = line.trim_start();
        let is_first = is_calendar.is_none();
        if is_first {
            is_calendar = Some(line.trim_end().eq_ignore_ascii_case("BEGIN:VCALENDAR"));
        }
        if is_first || is_calendar == Some(false) {
            return;
        }
        let name = line.split([':', ';']).next().unwrap_or("").trim();
        let begins = name.eq_ignore_ascii_case("BEGIN");
        if begins || name.eq_ignore_ascii_case("END") {
            let what = line[name.len()..].trim_matches([':', ' ']).trim();
            let what = what.to_ascii_uppercase();
            match (begins, what.as_str()) {
                (true, "VEVENT") => {
                    // The one before it never ended.
                    calendar.skipped += usize::from(raw_event.is_some());
                    (raw_event, inside) = (Some(Vec::new()), 0);
                }
                (false, "VEVENT") => raw_events.extend(raw_event.take()),
                (true, _) if raw_event.is_some() => inside += 1,
                (false, _) if raw_event.is_some() => inside = inside.saturating_sub(1),
                (_, "VTIMEZONE") => {
                    in_zone = begins;
                    if begins {
                        raw_zones.push(RawZone::default());
                    }
                }
                (true, "STANDARD" | "DAYLIGHT") if in_zone => {
                    if let Some(zone) = raw_zones.last_mut() {
                        zone.parts.push((what == "DAYLIGHT", Vec::new()));
                    }
                }
                _ => {}
            }
            return;
        }
        if let Some(event) = &mut raw_event {
            let wanted = WANTED.iter().any(|w| w.eq_ignore_ascii_case(name));
            if inside == 0 && wanted {
                event.extend(property(line));
            }
        } else if in_zone {
            if let (Some(zone), Some(property)) = (raw_zones.last_mut(), property(line)) {
                match zone.parts.last_mut() {
                    Some((_, lines)) => lines.push(property),
                    None if property.name == "TZID" => {
                        zone.id = property.value.trim_matches('"').to_owned();
                    }
                    None => {}
                }
            }
        } else if name.eq_ignore_ascii_case("X-WR-CALNAME") && calendar.name.is_none() {
            let name = property(line).map(|p| text(&p.value));
            calendar.name = name.filter(|n| !n.is_empty());
        }
    });
    if is_calendar != Some(true) {
        return Err("This isn't a calendar file.".to_owned());
    }
    // The file stops in the middle of an event.
    calendar.skipped += usize::from(raw_event.is_some());

    let mut zones = Zones {
        own: raw_zones,
        found: HashMap::new(),
    };
    for lines in raw_events {
        let get = |name: &str| lines.iter().find(|p| p.name == name);
        let cancelled =
            get("STATUS").is_some_and(|status| status.value.eq_ignore_ascii_case("CANCELLED"));
        let original = get("RECURRENCE-ID").map(|p| zones.stamps(p).into_iter().next());
        let event = event(&lines, &mut zones);
        // Which occurrence it changes can't be read, so it would only show up twice. A cancelled
        // one needs no date of its own.
        if matches!(original, Some(None)) || (event.is_none() && !cancelled) {
            calendar.skipped += 1;
            continue;
        }
        if let (Some(Some(original)), Some(uid)) = (original, get("UID")) {
            let replaced = calendar.replaced.entry(uid.value.clone()).or_default();
            replaced.push(original);
        }
        calendar.events.extend(event.filter(|_| !cancelled));
    }
    Ok(calendar)
}

/// The days asked for, and what is left of the limits.
struct Search {
    from: NaiveDate,
    to: NaiveDate,
    /// The same with room for any time zone.
    low: NaiveDateTime,
    high: NaiveDateTime,
    home: Tz,
    ends: Instant,
    cut: bool,
}

/// The events on the days `from` to `to`, both included: all-day ones first, then by time, then
/// by title. `calendars` holds each calendar with its name.
pub fn events(
    calendars: &[(String, Arc<Calendar>)],
    from: NaiveDate,
    to: NaiveDate,
    home: Tz,
) -> Result<Found, String> {
    let days = (to - from).num_days() + 1;
    if !(1..=MAX_DAYS).contains(&days) || !(1900..3000).contains(&from.year()) {
        return Err("these days can't be shown".to_owned());
    }
    let mut search = Search {
        from,
        to,
        low: (from - Days::new(2)).and_time(NaiveTime::MIN),
        high: (to + Days::new(3)).and_time(NaiveTime::MIN),
        home,
        ends: Instant::now() + MAX_TIME,
        cut: false,
    };
    let mut events = Vec::new();
    for (name, calendar) in calendars {
        for event in &calendar.events {
            let uid = event.uid.as_ref().filter(|_| !event.is_change);
            let replaced = uid.and_then(|uid| calendar.replaced.get(uid));
            let replaced = replaced.map_or(&[][..], Vec::as_slice);
            search.add(event, replaced, name, &mut events);
        }
    }
    let too_many = events.len() > MAX_EVENTS;
    events.sort_by_cached_key(|e| (!e.all_day, e.start.clone(), e.title.to_lowercase()));
    events.truncate(MAX_EVENTS);
    Ok(Found {
        events,
        cut: search.cut || too_many,
    })
}

impl Search {
    fn add(&mut self, event: &Event, replaced: &[Stamp], name: &str, events: &mut Vec<Shown>) {
        if events.len() > 10 * MAX_EVENTS || Instant::now() > self.ends {
            self.cut = true;
            return;
        }
        let lasts = TimeDelta::seconds(event.length.days * DAY + event.length.seconds);
        let low = self.low.checked_sub_signed(lasts);
        let low = low.unwrap_or(NaiveDateTime::MIN);

        let mut starts: Vec<(NaiveDateTime, &Zone)> = Vec::new();
        match &event.rule {
            Some((rule, until)) => self.walk(event, rule, *until, low, &mut starts),
            None => starts.push((event.start.wall, &event.start.zone)),
        }
        for extra in &event.extra {
            starts.push(match (event.start.all_day, extra.all_day) {
                (true, _) => (extra.wall.date().and_time(NaiveTime::MIN), &extra.zone),
                (false, false) => (extra.wall, &extra.zone),
                // Only a date: at the event's own time.
                (false, true) => {
                    let wall = extra.wall.date().and_time(event.start.wall.time());
                    (wall, &event.start.zone)
                }
            });
        }
        starts.retain(|(wall, _)| (low..=self.high).contains(wall));
        if starts.is_empty() {
            return;
        }

        // Occurrences to leave out, by day when either side has no time.
        let (mut days, mut moments) = (HashSet::new(), HashSet::new());
        let near = (low - TimeDelta::days(2))..=(self.high + TimeDelta::days(2));
        for out in event.left_out.iter().chain(replaced) {
            if event.start.all_day || out.all_day {
                days.insert(out.wall.date());
            } else if near.contains(&out.wall) {
                moments.extend(out.zone.moment(out.wall, self.home));
            }
        }

        let mut seen = HashSet::new();
        for (wall, zone) in starts {
            let moment = if event.start.all_day {
                Some(wall.and_utc().timestamp())
            } else {
                zone.moment(wall, self.home)
            };
            let Some(moment) = moment else { continue };
            if days.contains(&wall.date()) || moments.contains(&moment) || !seen.insert(moment) {
                continue;
            }
            let shown = if event.start.all_day {
                self.all_day(wall.date(), event.length.days)
            } else {
                self.timed(moment, wall, zone, event.length)
            };
            if let Some((start, end)) = shown {
                events.push(Shown {
                    title: event.title.clone(),
                    calendar: name.to_owned(),
                    all_day: event.start.all_day,
                    start,
                    end,
                    event_property: crate::meeting::held(&event.title),
                });
            }
        }
    }

    /// Add the times `rule` gives between `low` and the end of the range.
    fn walk<'a>(
        &mut self,
        event: &'a Event,
        rule: &RRule,
        until: Option<Until>,
        low: NaiveDateTime,
        starts: &mut Vec<(NaiveDateTime, &'a Zone)>,
    ) {
        let Stamp { wall, zone, .. } = &event.start;
        // A rule that goes by days or shorter steps can start close to the range: going forward
        // by whole steps changes nothing later on. With a COUNT every repeat has to be counted.
        let step = match rule.get_freq() {
            Frequency::Secondly => 1,
            Frequency::Minutely => 60,
            Frequency::Hourly => 3600,
            Frequency::Daily => DAY,
            Frequency::Weekly => 7 * DAY,
            Frequency::Monthly | Frequency::Yearly => 0,
        } * i64::from(rule.get_interval());
        let mut first = *wall;
        if step > 0 && rule.get_count().is_none() {
            let steps = (low - *wall).num_seconds() / step - 1;
            first += TimeDelta::seconds(steps.max(0) * step);
        }
        let first = first.and_utc().with_timezone(&Tz::UTC);
        let set = RRuleSet::new(first).rrule(rule.clone()).limit();
        let mut found = 0;
        for (steps, at) in set.into_iter().enumerate() {
            let at = at.naive_utc();
            let over = match until {
                None => false,
                Some(Until::Day(last)) => at.date() > last,
                Some(Until::Wall(last)) => at > last,
                Some(Until::Utc(last)) if event.start.all_day => at.date() > last.date(),
                Some(Until::Utc(last)) => {
                    let last = last.and_utc().timestamp();
                    // Far from the range a day more or less doesn't matter.
                    at >= low && zone.moment(at, self.home).is_none_or(|at| at > last)
                }
            };
            if over || at > self.high {
                return;
            }
            if steps >= MAX_STEPS || found >= MAX_PER_RULE || Instant::now() > self.ends {
                self.cut = true;
                return;
            }
            if at >= low {
                found += 1;
                starts.push((at, zone));
            }
        }
    }

    /// The start and end of an all-day event, when it touches the days asked for.
    fn all_day(&self, first: NaiveDate, days: i64) -> Option<(String, String)> {
        let end = first.checked_add_signed(TimeDelta::days(days))?;
        if first > self.to || end <= self.from {
            return None;
        }
        // Cut a year outside the range, so a year past 9999 can't get into the text.
        let first = first.max(self.low.date() - TimeDelta::days(YEAR));
        let end = end.min(self.high.date() + TimeDelta::days(YEAR));
        Some((first.to_string(), end.to_string()))
    }

    /// The start and end of an event in the PC's time, when it touches the days asked for.
    fn timed(
        &self,
        start: i64,
        wall: NaiveDateTime,
        zone: &Zone,
        length: Length,
    ) -> Option<(String, String)> {
        let end = match length.days {
            0 => start,
            days => zone.moment(wall.checked_add_signed(TimeDelta::days(days))?, self.home)?,
        } + length.seconds;
        let year = TimeDelta::days(YEAR);
        let (low, high) = (self.low.and_utc() - year, self.high.and_utc() + year);
        let local = |moment: i64| {
            let near = moment.clamp(low.timestamp(), high.timestamp());
            let utc = DateTime::from_timestamp(near, 0)?;
            Some(utc.with_timezone(&self.home).naive_local())
        };
        let (from, to) = (local(start)?, local(end)?);
        // An event that ends at midnight isn't on the next day.
        let last = local(end - 1)?.date().max(from.date());
        if from.date() > self.to || last < self.from {
            return None;
        }
        let show = |time: NaiveDateTime| time.format("%Y-%m-%dT%H:%M").to_string();
        Some((show(from), show(to)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VILNIUS: Tz = Tz::Europe__Vilnius;

    fn file(body: &str) -> String {
        let body = body.trim().replace("\n        ", "\n");
        format!("BEGIN:VCALENDAR\nVERSION:2.0\n{body}\nEND:VCALENDAR\n")
    }

    fn found_in(text: &str, from: &str, to: &str, home: Tz) -> Found {
        let calendar = Arc::new(parse(text.as_bytes()).unwrap());
        let day = |text: &str| text.parse().unwrap();
        events(&[("Work".to_owned(), calendar)], day(from), day(to), home).unwrap()
    }

    /// `start end title` of every event on those days, for a PC in Vilnius.
    fn list(body: &str, from: &str, to: &str) -> Vec<String> {
        let found = found_in(&file(body), from, to, VILNIUS);
        assert!(!found.cut);
        let line = |e: Shown| format!("{} {} {}", e.start, e.end, e.title);
        found.events.into_iter().map(line).collect()
    }

    fn skipped(body: &str) -> usize {
        parse(file(body).as_bytes()).unwrap().skipped
    }

    #[test]
    fn reads_names_text_and_folded_lines() {
        let text = "\u{feff}BEGIN:VCALENDAR\r\nX-WR-CALNAME:Work\\, home\r\nBEGIN:VEVENT\r\n\
            uid:1\r\nDTSTART;X-NOTE=\"a:b;c\";TZID=\"Europe/Vilnius\":20261216T093000\r\n\
            DTEND:20261216T083000Z\r\nSUMMARY;LANGUAGE=en:Team\\, plan\\; \\\\ a\\nb <b>x</b>\r\n  \
            and more\r\nBEGIN:VALARM\r\nSUMMARY:Alarm\r\nDTSTART:20200101\r\nEND:VALARM\r\n\
            END:VEVENT\r\nBEGIN:VTODO\r\nUID:2\r\nDTSTART:20261216\r\nSUMMARY:Todo\r\nEND:VTODO\r\n\
            END:VCALENDAR";
        let calendar = parse(text.as_bytes()).unwrap();
        assert_eq!(calendar.name.as_deref(), Some("Work, home"));
        assert_eq!((calendar.events.len(), calendar.skipped), (1, 0));
        let found = found_in(text, "2026-12-16", "2026-12-16", VILNIUS);
        let expected = Shown {
            title: "Team, plan; \\ a b <b>x</b> and more".to_owned(),
            calendar: "Work".to_owned(),
            all_day: false,
            start: "2026-12-16T09:30".to_owned(),
            end: "2026-12-16T10:30".to_owned(),
            event_property: "Team, plan; \\ a b <b>x</b> and more".to_owned(),
        };
        assert_eq!(found.events, [expected]);

        // Folded in the middle of the two bytes of "ė", with LF only.
        let mut bytes =
            b"BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261216\nSUMMARY:\xC4\n ".to_vec();
        bytes.extend(b"\x97\nEND:VEVENT\nEND:VCALENDAR\n");
        assert_eq!(parse(&bytes).unwrap().events[0].title, "ė");
    }

    #[test]
    fn all_day_events_end_before_their_end_day() {
        let body = "
        BEGIN:VEVENT
        DTSTART;VALUE=DATE:20261230
        DTEND;VALUE=DATE:20270103
        SUMMARY:Trip
        END:VEVENT
        BEGIN:VEVENT
        DTSTART;VALUE=DATE:20261230
        SUMMARY:Day
        END:VEVENT
        BEGIN:VEVENT
        DTSTART;VALUE=DATE:20261230
        DURATION:P2D
        SUMMARY:Two
        END:VEVENT
        BEGIN:VEVENT
        DTSTART:20261230T220000
        DTEND:20261231T000000
        SUMMARY:Late
        END:VEVENT
        BEGIN:VEVENT
        DTSTART:20261230T080000
        DURATION:PT1H30M
        SUMMARY:early
        END:VEVENT";
        assert_eq!(
            list(body, "2026-12-30", "2026-12-30"),
            [
                "2026-12-30 2026-12-31 Day",
                "2026-12-30 2027-01-03 Trip",
                "2026-12-30 2027-01-01 Two",
                "2026-12-30T08:00 2026-12-30T09:30 early",
                "2026-12-30T22:00 2026-12-31T00:00 Late",
            ]
        );
        assert_eq!(list(body, "2026-12-31", "2026-12-31").len(), 2);
        // Over the edge of the month and the year.
        let trip = ["2026-12-30 2027-01-03 Trip"];
        assert_eq!(list(body, "2027-01-01", "2027-01-31"), trip);
        assert_eq!(list(body, "2027-01-02", "2027-01-02"), trip);
        assert!(list(body, "2027-01-03", "2027-01-31").is_empty());
        assert!(list(body, "2026-12-01", "2026-12-29").is_empty());
    }

    fn weekly(zone: &str) -> String {
        format!(
            "BEGIN:VEVENT\nUID:w\nDTSTART{zone}:20260105T093000\nDTEND{zone}:20260105T103000\n\
             RRULE:FREQ=WEEKLY;BYDAY=MO\nSUMMARY:Plan\nEND:VEVENT"
        )
    }

    #[test]
    fn a_weekly_event_keeps_its_time_all_year() {
        // The clocks change in Vilnius on 2026-03-29 and 2026-10-25.
        for zone in ["", ";TZID=Europe/Vilnius", ";TZID=\"FLE Standard Time\""] {
            for (from, to) in [("2026-03-23", "2026-04-05"), ("2026-10-19", "2026-11-01")] {
                let found = list(&weekly(zone), from, to);
                assert_eq!(found.len(), 2, "{zone}");
                assert!(
                    found
                        .iter()
                        .all(|e| e.contains("T09:30 ") && e.contains("T10:30 "))
                );
            }
        }
        // New York changes on 2026-03-08 and 2026-11-01, so in between the hour differs here.
        let body = weekly(";TZID=America/New_York");
        for (monday, time) in [
            ("2026-03-02", "16:30"),
            ("2026-03-09", "15:30"),
            ("2026-03-30", "16:30"),
            ("2026-10-26", "15:30"),
            ("2026-11-02", "16:30"),
        ] {
            assert!(list(&body, monday, monday)[0].starts_with(&format!("{monday}T{time}")));
        }
        // In UTC it moves with the clocks, as the file says.
        let utc = weekly("")
            .replace("T093000", "T073000Z")
            .replace("T103000", "T083000Z");
        assert!(list(&utc, "2026-03-23", "2026-03-23")[0].contains("T09:30 "));
        assert!(list(&utc, "2026-03-30", "2026-03-30")[0].contains("T10:30 "));
    }

    #[test]
    fn times_the_clocks_skip_or_repeat() {
        let daily = |start: &str| {
            format!(
                "BEGIN:VEVENT\nDTSTART;TZID=Europe/Vilnius:{start}\nDURATION:PT30M\nRRULE:FREQ=DAILY\nEND:VEVENT"
            )
        };
        let body = daily("20260101T033000");
        // 03:30 doesn't exist on 2026-03-29; an hour later is the same distance from midnight.
        let spring = list(&body, "2026-03-28", "2026-03-30");
        assert_eq!(
            spring,
            [
                "2026-03-28T03:30 2026-03-28T04:00 ",
                "2026-03-29T04:30 2026-03-29T05:00 ",
                "2026-03-30T03:30 2026-03-30T04:00 ",
            ]
        );
        // 03:30 comes twice on 2026-10-25; the first one counts: 00:30 UTC.
        let found = found_in(&file(&body), "2026-10-25", "2026-10-25", Tz::UTC);
        assert_eq!(found.events[0].start, "2026-10-25T00:30");
    }

    #[test]
    fn an_unknown_zone_uses_the_files_own_description() {
        let zone = "BEGIN:VTIMEZONE\nTZID:Customized\nBEGIN:STANDARD\nDTSTART:16010101T040000\n\
            TZOFFSETFROM:+0300\nTZOFFSETTO:+0200\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10\n\
            END:STANDARD\nBEGIN:DAYLIGHT\nDTSTART:16010101T030000\nTZOFFSETFROM:+0200\n\
            TZOFFSETTO:+0300\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3\nEND:DAYLIGHT\n\
            END:VTIMEZONE\n";
        let own = format!("{zone}{}", weekly(";TZID=Customized"));
        let known = weekly(";TZID=Europe/Vilnius");
        let at_night = |body: &str| {
            body.replace("T093000", "T033000")
                .replace("T103000", "T043000")
        };
        for (from, to) in [
            ("2026-01-05", "2026-02-28"),
            ("2026-03-01", "2026-04-30"),
            ("2026-10-01", "2026-11-30"),
        ] {
            let same = list(&known, from, to);
            assert!(!same.is_empty());
            assert_eq!(list(&own, from, to), same);
        }
        // Also at the hour that is skipped or comes twice.
        let sunday = |body: &str| {
            at_night(body)
                .replace("0105T", "0104T")
                .replace("BYDAY=MO", "BYDAY=SU")
        };
        for day in ["2026-03-29", "2026-10-25"] {
            assert_eq!(
                list(&sunday(&own), day, day),
                list(&sunday(&known), day, day)
            );
        }
        let fixed = "BEGIN:VTIMEZONE\nTZID:Mine\nBEGIN:STANDARD\nDTSTART:16010101T000000\n\
            TZOFFSETFROM:+0530\nTZOFFSETTO:+0530\nEND:STANDARD\nEND:VTIMEZONE\n";
        let body = format!("{fixed}{}", weekly(";TZID=Mine"));
        assert!(list(&body, "2026-01-05", "2026-01-05")[0].starts_with("2026-01-05T06:00"));
        // Nothing known about it: local time.
        let body = weekly(";TZID=Nowhere");
        assert!(list(&body, "2026-07-06", "2026-07-06")[0].starts_with("2026-07-06T09:30"));
        // A prefix before the IANA name.
        let body = weekly(";TZID=/mozilla.org/20070129_1/Asia/Tokyo");
        assert!(list(&body, "2026-07-06", "2026-07-06")[0].starts_with("2026-07-06T03:30"));
    }

    #[test]
    fn a_moved_and_a_cancelled_occurrence() {
        let body = "
        BEGIN:VEVENT
        UID:w
        DTSTART;TZID=Europe/Vilnius:20260309T093000
        DTEND;TZID=Europe/Vilnius:20260309T100000
        RRULE:FREQ=WEEKLY
        EXDATE;TZID=Europe/Vilnius:20260316T093000,20260323T093000
        SUMMARY:Plan
        END:VEVENT
        BEGIN:VEVENT
        UID:w
        RECURRENCE-ID:20260330T063000Z
        DTSTART;TZID=Europe/Vilnius:20260402T140000
        DTEND;TZID=Europe/Vilnius:20260402T150000
        SUMMARY:Plan moved
        END:VEVENT
        BEGIN:VEVENT
        UID:w
        RECURRENCE-ID;TZID=Europe/Vilnius:20260406T093000
        STATUS:CANCELLED
        END:VEVENT
        BEGIN:VEVENT
        UID:w
        RECURRENCE-ID;TZID=Europe/Vilnius:20260413T093000
        DTSTART;TZID=Europe/Vilnius:20260413T093000
        SUMMARY:Plan renamed
        END:VEVENT
        BEGIN:VEVENT
        UID:other
        STATUS:CANCELLED
        DTSTART:20260401T100000
        SUMMARY:Gone
        END:VEVENT";
        assert_eq!(skipped(body), 0);
        assert_eq!(
            list(body, "2026-03-09", "2026-04-20"),
            [
                "2026-03-09T09:30 2026-03-09T10:00 Plan",
                "2026-04-02T14:00 2026-04-02T15:00 Plan moved",
                "2026-04-13T09:30 2026-04-13T09:30 Plan renamed",
                "2026-04-20T09:30 2026-04-20T10:00 Plan",
            ]
        );
        // The day it was moved from has nothing, also when the new day isn't asked for.
        assert!(list(body, "2026-03-30", "2026-03-30").is_empty());
        assert_eq!(list(body, "2026-04-02", "2026-04-02").len(), 1);
    }

    #[test]
    fn repeats_of_all_day_events() {
        let body = "
        BEGIN:VEVENT
        UID:b
        DTSTART;VALUE=DATE:16040229
        RRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1
        SUMMARY:Birthday
        END:VEVENT
        BEGIN:VEVENT
        UID:c
        DTSTART;VALUE=DATE:20270201
        DTEND;VALUE=DATE:20270203
        RRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20270301
        EXDATE;VALUE=DATE:20270215
        RDATE;VALUE=DATE:20270210
        SUMMARY:Shift
        END:VEVENT";
        assert_eq!(
            list(body, "2027-02-01", "2027-03-31"),
            [
                "2027-02-01 2027-02-03 Shift",
                "2027-02-10 2027-02-12 Shift",
                "2027-02-28 2027-03-01 Birthday",
                "2027-03-01 2027-03-03 Shift",
            ]
        );
    }

    #[test]
    fn rules_as_calendars_write_them() {
        let starts = |rule: &str, from: &str, to: &str| -> Vec<String> {
            let body = format!(
                "BEGIN:VEVENT\nDTSTART;TZID=Europe/Vilnius:20260105T093000\nRRULE:{rule}\nEND:VEVENT"
            );
            let days = list(&body, from, to);
            days.iter().map(|e| e[5..10].to_owned()).collect()
        };
        let year = |rule: &str| starts(rule, "2026-01-01", "2026-03-01");
        assert_eq!(year("FREQ=MONTHLY;BYDAY=2TU"), ["01-13", "02-10"]);
        assert_eq!(
            year("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1"),
            ["01-30", "02-27"]
        );
        assert_eq!(
            year("FREQ=WEEKLY;COUNT=3;BYDAY=MO,WE;WKST=SU"),
            ["01-05", "01-07", "01-12"]
        );
        // The end counts, in UTC (07:30 is 09:30 in Vilnius), as a date and in local time.
        for until in ["20260107T073000Z", "20260107", "20260107T093000"] {
            let rule = format!("FREQ=DAILY;UNTIL={until}");
            assert_eq!(year(&rule), ["01-05", "01-06", "01-07"]);
        }
        assert_eq!(
            year("FREQ=DAILY;UNTIL=20260107T072959Z"),
            ["01-05", "01-06"]
        );
        assert!(year("FREQ=DAILY;UNTIL=20250101").is_empty());
        // Every other week stays in step far from the start.
        let far = starts(
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,FR",
            "2036-12-01",
            "2036-12-31",
        );
        assert_eq!(far, ["12-08", "12-12", "12-22", "12-26"]);
    }

    #[test]
    fn a_file_like_outlooks() {
        let body = "
        METHOD:PUBLISH
        BEGIN:VTIMEZONE
        TZID:FLE Standard Time
        BEGIN:STANDARD
        DTSTART:16010101T040000
        TZOFFSETFROM:+0300
        TZOFFSETTO:+0200
        RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10
        END:STANDARD
        BEGIN:DAYLIGHT
        DTSTART:16010101T030000
        TZOFFSETFROM:+0200
        TZOFFSETTO:+0300
        RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3
        END:DAYLIGHT
        END:VTIMEZONE
        BEGIN:VEVENT
        CLASS:PUBLIC
        DESCRIPTION:Secret\\n
        DTEND;TZID=\"FLE Standard Time\":20260601T110000
        DTSTART;TZID=\"FLE Standard Time\":20260601T100000
        RRULE:FREQ=MONTHLY;COUNT=12;BYDAY=MO;BYSETPOS=1
        SUMMARY;LANGUAGE=lt:Susirinkimas
        UID:040000008200E00074C5B7101A82E008
        X-MICROSOFT-CDO-BUSYSTATUS:BUSY
        BEGIN:VALARM
        TRIGGER:-PT15M
        ACTION:DISPLAY
        DESCRIPTION:Reminder
        END:VALARM
        END:VEVENT";
        assert_eq!(skipped(body), 0);
        let found = list(body, "2026-12-01", "2027-01-31");
        assert_eq!(
            found,
            [
                "2026-12-07T10:00 2026-12-07T11:00 Susirinkimas",
                "2027-01-04T10:00 2027-01-04T11:00 Susirinkimas",
            ]
        );
    }

    #[test]
    fn a_file_like_googles() {
        let text = "BEGIN:VCALENDAR\r\nPRODID:-//Google Inc//Google Calendar 70.9054//EN\r\n\
            X-WR-CALNAME:Ana\r\nX-WR-TIMEZONE:Europe/Vilnius\r\nBEGIN:VEVENT\r\n\
            DTSTART;TZID=Europe/Vilnius:20260907T180000\r\nDTEND;TZID=Europe/Vilnius:20260907T190000\r\n\
            RRULE:FREQ=WEEKLY;WKST=MO;UNTIL=20261214T215959Z;BYDAY=MO\r\n\
            EXDATE;TZID=Europe/Vilnius:20261026T180000\r\nDTSTAMP:20261201T000000Z\r\n\
            UID:abc@google.com\r\nATTENDEE;CN=x:mailto:x@example.com\r\nSEQUENCE:1\r\n\
            STATUS:CONFIRMED\r\nSUMMARY:Yoga\r\nTRANSP:OPAQUE\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\n\
            DTSTART:20261209T170000Z\r\nDTEND:20261209T180000Z\r\nUID:abc@google.com\r\n\
            RECURRENCE-ID;TZID=Europe/Vilnius:20261207T180000\r\nSUMMARY:Yoga (Wed)\r\n\
            END:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(parse(text.as_bytes()).unwrap().name.as_deref(), Some("Ana"));
        let titles = |from, to| -> Vec<String> {
            let found = found_in(text, from, to, VILNIUS).events;
            found
                .into_iter()
                .map(|e| format!("{} {}", e.start, e.title))
                .collect()
        };
        assert_eq!(
            titles("2026-10-19", "2026-11-02"),
            ["2026-10-19T18:00 Yoga", "2026-11-02T18:00 Yoga"]
        );
        assert_eq!(
            titles("2026-12-07", "2026-12-31"),
            ["2026-12-09T19:00 Yoga (Wed)", "2026-12-14T18:00 Yoga"]
        );
    }

    #[test]
    fn broken_events_are_counted_and_the_others_stay() {
        let body = "
        BEGIN:VEVENT
        SUMMARY:No start
        END:VEVENT
        BEGIN:VEVENT
        DTSTART:20261399
        END:VEVENT
        BEGIN:VEVENT
        DTSTART:20261216T100000
        DTEND:soon
        END:VEVENT
        BEGIN:VEVENT
        DTSTART:20261216T100000
        RRULE:FREQ=SOMETIMES
        END:VEVENT
        BEGIN:VEVENT
        DTSTART:20261216T100000
        SUMMARY:Never ended
        BEGIN:VEVENT
        DTSTART:20261216T110000
        DTEND:20261216T100000
        SUMMARY:Good
        END:VEVENT
        BEGIN:VEVENT
        DTSTART:20261216T120000";
        assert_eq!(skipped(body), 6);
        let good = ["2026-12-16T11:00 2026-12-16T11:00 Good"];
        assert_eq!(list(body, "2026-12-01", "2026-12-31"), good);
    }

    #[test]
    fn refuses_what_is_not_a_calendar_and_bad_ranges() {
        for text in [
            "",
            "hello",
            "BEGIN:VCARD\nEND:VCARD",
            "<html>BEGIN:VCALENDAR",
            "PK\u{3}",
        ] {
            assert!(parse(text.as_bytes()).is_err());
        }
        let ask = |from: &str, to: &str| {
            events(&[], from.parse().unwrap(), to.parse().unwrap(), VILNIUS).is_ok()
        };
        assert!(ask("2026-01-01", "2026-03-03"));
        assert!(!ask("2026-01-01", "2026-03-04"));
        assert!(!ask("2026-01-02", "2026-01-01"));
        assert!(!ask("0001-01-01", "0001-01-02"));
    }

    #[test]
    fn endless_rules_stop() {
        let began = Instant::now();
        for rule in [
            "FREQ=SECONDLY",
            "FREQ=SECONDLY;COUNT=4000000000",
            "FREQ=MINUTELY",
            "FREQ=DAILY;BYHOUR=0,1,2,3,4,5,6,7,8,9;BYMINUTE=1,2,3,4,5,6,7,8,9,10",
        ] {
            let body = format!("BEGIN:VEVENT\nDTSTART:19700101T000000Z\nRRULE:{rule}\nEND:VEVENT");
            let found = found_in(&file(&body), "2026-12-01", "2027-01-11", VILNIUS);
            assert!(found.cut, "{rule}");
            assert!(found.events.len() <= MAX_PER_RULE);
        }
        // Rules that never come true, or could make the crate loop for minutes.
        for rule in [
            "FREQ=DAILY;BYMONTH=2;BYMONTHDAY=30",
            "FREQ=SECONDLY;BYMONTH=2;BYMONTHDAY=30",
            "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=31",
            "FREQ=MONTHLY;INTERVAL=65535",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=SECONDLY;INTERVAL=7;BYSECOND=5;BYMINUTE=3;BYHOUR=2;BYMONTH=2;BYMONTHDAY=30",
        ] {
            let body = format!("BEGIN:VEVENT\nDTSTART:19700101T000000Z\nRRULE:{rule}\nEND:VEVENT");
            let found = found_in(&file(&body), "2026-12-01", "2027-01-11", VILNIUS);
            assert!(found.events.is_empty(), "{rule}");
        }
        assert!(began.elapsed() < Duration::from_secs(20));
    }

    /// Files put together from pieces at random, always the same ones. The point is that nothing
    /// panics: overflow checks are on in this build, and a panic would end the real app.
    #[test]
    fn hostile_files_do_no_harm() {
        const NAMES: &str = "DTSTART DTEND DURATION RRULE RDATE EXDATE RECURRENCE-ID UID STATUS \
            SUMMARY BEGIN END TZID TZOFFSETTO";
        const STARTS: &str = "00000101 99991231 99991231T235960Z 20260329T033000 20261216 0001 \
            20261216T093000Z";
        const RULES: &str = "FREQ=YEARLY;BYDAY=-53MO,53SU;BYSETPOS=366,-366 FREQ= \
            FREQ=YEARLY;BYWEEKNO=53,-53,1;WKST=SU FREQ=MONTHLY;BYDAY=5FR,-5FR;INTERVAL=65535 \
            FREQ=WEEKLY;INTERVAL=65535;COUNT=4294967295 FREQ=HOURLY;INTERVAL=65535;BYHOUR=3 \
            FREQ=YEARLY;BYDAY=-1SU;BYMONTH=3 FREQ=YEARLY;BYDAY=0SU;BYMONTH=10 \
            FREQ=DAILY;UNTIL=99991231T235959Z FREQ=YEARLY;BYYEARDAY=366,-366;INTERVAL=9999";
        const OTHERS: &str = "20261216/P1D P99999999999D P999999999W P999999999D -P1D PT P P1 ė \" : ; \
            , \\ VEVENT VTIMEZONE STANDARD DAYLIGHT VALARM CANCELLED +0200 -2359 +9999 \
            20260101T000000,99991231T000000,00000101T000000";
        let words = |text: &'static str| text.split_whitespace().collect::<Vec<_>>();
        let (names, starts, rules) = (words(NAMES), words(STARTS), words(RULES));
        let values = [starts.clone(), rules.clone(), words(OTHERS)].concat();
        const ZONES: [&str; 6] = [
            "",
            ";TZID=Europe/Vilnius",
            ";TZID=X",
            ";TZID=\"FLE Standard Time\"",
            ";TZID=",
            ";VALUE=DATE",
        ];
        // A small linear generator; any numbers will do.
        let mut seed = 20_261_228u64;
        let mut pick = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963);
            usize::try_from(seed >> 33).unwrap() % n
        };
        let rounds = std::env::var("FOXNOTES_FUZZ").map_or(15, |n| n.parse().unwrap());
        for _ in 0..rounds {
            let mut text = "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:X\nBEGIN:STANDARD\n".to_owned();
            for _ in 0..pick(5) {
                text += &format!(
                    "{}:{}\n",
                    names[pick(names.len())],
                    values[pick(values.len())]
                );
            }
            text += "END:STANDARD\nEND:VTIMEZONE\n";
            for _ in 0..3 {
                // Most of them start well, so that more of the code is reached.
                let start = starts[pick(starts.len())];
                text += &format!("BEGIN:VEVENT\nUID:1\nDTSTART{}:{start}\n", ZONES[pick(6)]);
                text += &format!("RRULE:{}\n", rules[pick(rules.len())]);
                for _ in 0..pick(6) {
                    let (name, zone) = (names[pick(names.len())], ZONES[pick(6)]);
                    text += &format!("{name}{zone}:{}\n", values[pick(values.len())]);
                }
                text += "END:VEVENT\n";
            }
            let calendar = Arc::new(parse(text.as_bytes()).unwrap());
            for home in [VILNIUS, Tz::LOCAL] {
                for (from, to) in [(2026, 3), (2026, 10), (1900, 1), (2999, 11)]
                    .map(|(y, m)| (NaiveDate::from_ymd_opt(y, m, 1).unwrap(), 41))
                {
                    let to = from + Days::new(to);
                    let shown =
                        events(&[(String::new(), calendar.clone())], from, to, home).unwrap();
                    for event in shown.events {
                        assert!(event.start.len() == if event.all_day { 10 } else { 16 });
                    }
                }
            }
        }
    }
}
