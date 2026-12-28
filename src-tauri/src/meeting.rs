//! The note of a calendar event. It is linked to the event only by its properties `event` and
//! `start`, so it can be renamed and moved. Everything in an event comes from a file somebody else
//! made.

use crate::safe::{file_name, is_number, scalar};
use chrono::{NaiveDate, NaiveDateTime, TimeDelta};

/// The longest text kept from an event, in characters.
const LONGEST: usize = 500;

/// An event as the Calendar screen has it (see `ics::Shown`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub title: String,
    pub calendar: String,
    pub all_day: bool,
    pub start: String,
    pub end: String,
}

/// A checked meeting note, ready to be written.
#[derive(Debug)]
pub struct Note {
    /// The file's name without `.md`.
    pub name: String,
    pub text: String,
    /// What props.rs reads back from `text`.
    pub event: String,
    pub start: String,
}

impl Meeting {
    pub fn note(&self) -> Result<Note, String> {
        let (day, start, end) = self.times()?;
        let event = held(&self.title);
        let calendar = held(&self.calendar);
        let mut text = format!("---\nevent: {}\nstart: {start}\n", value(&event)?);
        if let Some(end) = end {
            text.push_str(&format!("end: {end}\n"));
        }
        if !calendar.is_empty() {
            text.push_str(&format!("calendar: {}\n", value(&calendar)?));
        }
        text.push_str("---\n");
        Ok(Note {
            name: format!("{} {day}", file_name(&self.title, "Event")),
            text,
            event,
            start,
        })
    }

    /// The first day, and the start and end as properties.
    fn times(&self) -> Result<(NaiveDate, String, Option<String>), String> {
        let early = || "This event ends before it starts.".to_owned();
        if self.all_day {
            let (first, end) = (day(&self.start)?, day(&self.end)?);
            if end < first {
                return Err(early());
            }
            // An event's end is the day after its last one.
            let last = end.pred_opt().filter(|last| *last > first);
            return Ok((first, first.to_string(), last.map(|last| last.to_string())));
        }
        let (start, end) = (moment(&self.start)?, moment(&self.end)?);
        // On the night the clocks go back, a short event can end "before" it starts.
        if start - end >= TimeDelta::hours(1) {
            return Err(early());
        }
        let shown = |time: NaiveDateTime| time.format("%Y-%m-%dT%H:%M:%S").to_string();
        Ok((start.date(), shown(start), Some(shown(end))))
    }
}

/// What a property keeps of a text: all of it, but in one line, not endless, and without what
/// YAML couldn't give back.
pub fn held(text: &str) -> String {
    let mut kept: String = text
        .replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some(' '),
            '\u{feff}' => None,
            c if c.is_control() && c != '\t' => None,
            c => Some(c),
        })
        .take(LONGEST)
        .collect();
    if scalar(&kept).is_none() {
        // It has both kinds of quotes and needs some around it.
        kept.retain(|c| !matches!(c, '"' | '\\'));
    }
    kept
}

fn value(held: &str) -> Result<String, String> {
    // As a number, Obsidian could save `3.10` as 3.1, and the note would lose its event.
    if is_number(held) {
        return Ok(format!("\"{held}\""));
    }
    scalar(held).ok_or_else(|| "This event's title can't be used.".to_owned())
}

/// A real date, written exactly as `YYYY-MM-DD`.
fn day(text: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .ok()
        .filter(|day| text.len() == 10 && day.to_string() == text)
        .ok_or_else(|| "This event has no real date.".to_owned())
}

/// A real time, written exactly as `YYYY-MM-DDTHH:MM`.
fn moment(text: &str) -> Result<NaiveDateTime, String> {
    const SHAPE: &str = "%Y-%m-%dT%H:%M";
    NaiveDateTime::parse_from_str(text, SHAPE)
        .ok()
        .filter(|time| text.len() == 16 && time.format(SHAPE).to_string() == text)
        .ok_or_else(|| "This event has no real time.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::OpenVault;
    use crate::props::properties;
    use std::fs;

    fn meeting(title: &str, start: &str, end: &str) -> Meeting {
        Meeting {
            title: title.into(),
            calendar: "Work".into(),
            all_day: start.len() == 10,
            start: start.into(),
            end: end.into(),
        }
    }

    fn at_two(title: &str) -> Meeting {
        meeting(title, "2026-12-16T14:00", "2026-12-16T15:30")
    }

    #[test]
    fn a_note_has_the_event_as_properties() {
        let note = at_two("Plan").note().unwrap();
        assert_eq!(note.name, "Plan 2026-12-16");
        assert_eq!(
            note.text,
            "---\nevent: Plan\nstart: 2026-12-16T14:00:00\nend: 2026-12-16T15:30:00\ncalendar: Work\n---\n"
        );
        let text = |start, end| meeting("Trip", start, end).note().unwrap().text;
        assert_eq!(
            text("2026-12-31", "2027-01-01"),
            "---\nevent: Trip\nstart: 2026-12-31\ncalendar: Work\n---\n"
        );
        assert_eq!(
            text("2026-12-30", "2027-01-02"),
            "---\nevent: Trip\nstart: 2026-12-30\nend: 2027-01-01\ncalendar: Work\n---\n"
        );
        let nameless = Meeting {
            calendar: String::new(),
            ..meeting("", "2026-12-16", "2026-12-17")
        };
        let nameless = nameless.note().unwrap();
        assert_eq!(nameless.name, "Event 2026-12-16");
        assert_eq!(nameless.text, "---\nevent: \"\"\nstart: 2026-12-16\n---\n");
    }

    #[test]
    fn odd_titles_stay_one_property() {
        let long = "ž🦊".repeat(5_000);
        for title in [
            "\"Plan\"",
            "it's",
            "a \"b\" 'c'",
            "Plan: phase 2",
            "---",
            "#1",
            "a # b",
            "  two spaces",
            "🦊 party",
            "Susitikimas su Žygimantu ąčęėįšųūž",
            "",
            "- a",
            "[a, b]",
            "{a: b}",
            "| x",
            "true",
            "2026-12-16",
            "December 28, 2026",
            "12",
            "3.10",
            "C:\\dir\\",
            "a\tb",
        ] {
            let note = at_two(title).note().unwrap();
            assert_eq!(note.event, title);
            check(&note);
        }
        for (title, event) in [
            ("a\nb", "a b"),
            ("a\r\n---\r\nstart: x", "a --- start: x"),
            ("x\u{2028}---\u{85}y\rz", "x --- y z"),
            ("\"\ntags: [a]\n---\n", "\" tags: [a] --- "),
            ("\u{feff}a\u{0}b\u{7}", "ab"),
            ("Q: it's \"so\" \\ x", "Q: it's so  x"),
            ("'\"", "'"),
            (&long, &"ž🦊".repeat(250)),
        ] {
            let note = at_two(title).note().unwrap();
            assert_eq!(note.event, event);
            check(&note);
            assert_eq!(held(event), event);
        }
        // A calendar's name can be just as odd.
        let odd = Meeting {
            calendar: "x\n---\nevent: y".into(),
            ..at_two("Plan")
        };
        let note = odd.note().unwrap();
        check(&note);
        assert_eq!(properties(&note.text)["calendar"], "x --- event: y");
    }

    /// The properties read back, there are no others, and nothing is under them.
    fn check(note: &Note) {
        let read = properties(&note.text);
        assert_eq!(read["event"], note.event);
        assert_eq!(read["start"], note.start);
        let keys: Vec<_> = read.keys().map(String::as_str).collect();
        assert_eq!(keys, ["calendar", "end", "event", "start"]);
        let lines: Vec<_> = note.text.lines().collect();
        assert_eq!(lines.len(), 6, "{}", note.text);
        assert_eq!((lines[0], lines[5]), ("---", "---"));
        assert!(note.name.encode_utf16().count() < 215);
    }

    #[test]
    fn a_title_of_digits_stays_text() {
        let text = at_two("3.10").note().unwrap().text;
        assert!(text.contains("\nevent: \"3.10\"\n"), "{text}");
    }

    #[test]
    fn bad_times_are_refused() {
        for (start, end) in [
            ("2026-02-30", "2026-03-01"),
            ("2026-12-16", "2026-12-15"),
            ("2026-12-1", "2026-12-16"),
            ("+026-12-16", "2026-12-16"),
            ("2026-12-16", "2026-12-17T10:00"),
            ("2026-12-16", "x"),
            ("", ""),
            ("2026-12-16T14:00", "2026-12-16T13:00"),
            ("2026-12-16T14:00", "2026-12-16"),
            ("2026-12-16T25:00", "2026-12-17T10:00"),
            ("2026-12-16T9:00", "2026-12-16T10:00"),
            ("2026-12-16T14:00\n", "2026-12-16T15:00"),
            ("2026-12-16T14:00:00", "2026-12-16T15:00:00"),
            ("../../x/2026-12", "2026-12-16T15:00"),
        ] {
            assert!(meeting("a", start, end).note().is_err(), "{start} {end}");
        }
        let day_as_time = Meeting {
            all_day: false,
            ..meeting("a", "2026-12-16", "2026-12-17")
        };
        assert!(day_as_time.note().is_err());
        // The clocks went back during it.
        let night = meeting("a", "2026-10-25T03:30", "2026-10-25T03:15");
        assert!(night.note().is_ok());
    }

    #[test]
    fn an_event_gets_one_note_and_nothing_is_overwritten() {
        let base = std::env::temp_dir().join(format!("foxnotes-test-{}-meet", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(vault.join("Plan 2026-12-16 2.md")).unwrap();
        fs::create_dir_all(vault.join("Work")).unwrap();
        fs::write(vault.join("plan 2026-12-16.md"), "mine").unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();

        let path = open.meeting_note(&at_two("Plan"), None).unwrap();
        assert_eq!(path, "Plan 2026-12-16 3.md");
        assert_eq!(
            fs::read_to_string(vault.join("plan 2026-12-16.md")).unwrap(),
            "mine"
        );
        let text = fs::read_to_string(vault.join(&path)).unwrap();
        assert_eq!(text, at_two("Plan").note().unwrap().text);

        // Again, also with something written in it, renamed and moved.
        assert_eq!(open.meeting_note(&at_two("Plan"), None).unwrap(), path);
        fs::write(vault.join(&path), format!("{text}typed")).unwrap();
        fs::rename(vault.join(&path), vault.join("Work/Notes.md")).unwrap();
        assert_eq!(
            open.meeting_note(&at_two("Plan"), None).unwrap(),
            "Work/Notes.md"
        );
        assert!(
            fs::read_to_string(vault.join("Work/Notes.md"))
                .unwrap()
                .ends_with("---\ntyped")
        );

        // Another time of a repeating event has its own note.
        let next = meeting("Plan", "2026-12-23T14:00", "2026-12-23T15:30");
        assert_eq!(
            open.meeting_note(&next, None).unwrap(),
            "Plan 2026-12-23.md"
        );
        // Titles that lose something are found again too.
        for title in ["Q: it's \"so\"", "a/b\n<c>", "", "../../x", "CON"] {
            let path = open.meeting_note(&at_two(title), None).unwrap();
            assert!(!path.contains('/') && vault.join(&path).is_file(), "{path}");
            assert_eq!(open.meeting_note(&at_two(title), None).unwrap(), path);
        }

        // Many at the same moment.
        let paths: Vec<_> = std::thread::scope(|scope| {
            let ask = || scope.spawn(|| open.meeting_note(&at_two("Twice"), None).unwrap());
            let asked: Vec<_> = (0..8).map(|_| ask()).collect();
            asked.into_iter().map(|a| a.join().unwrap()).collect()
        });
        assert!(
            paths.iter().all(|p| p == "Twice 2026-12-16.md"),
            "{paths:?}"
        );
        assert!(!vault.join("Twice 2026-12-16 2.md").exists());

        let before = open.list().unwrap().len();
        assert!(open.meeting_note(&meeting("Bad", "x", "y"), None).is_err());
        assert_eq!(open.list().unwrap().len(), before);
        let _ = fs::remove_dir_all(&base);
    }
}
