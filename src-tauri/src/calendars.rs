//! The calendar files the owner added: which ones, and what is in them. The list itself lives in
//! the app's settings on this PC (commands.rs), never in the vault. The files are only read.

use crate::ics::{self, Calendar, Found};
use chrono::NaiveDate;
use rrule::Tz;
use std::collections::HashMap;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

const MAX_SIZE: u64 = 20 * 1024 * 1024;

/// One added file, as the Calendar screen lists it.
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct CalendarFile {
    pub path: String,
    pub name: String,
    /// Why nothing from it is shown.
    pub problem: Option<String>,
    /// Events in it that couldn't be read.
    pub skipped: usize,
}

struct Parsed {
    size: u64,
    modified: Option<SystemTime>,
    calendar: Arc<Calendar>,
}

/// The files read so far, so each is read again only after it changed.
#[derive(Default)]
pub struct Calendars(Mutex<HashMap<String, Parsed>>);

impl Calendars {
    /// What is in the file at `path`. Holds the lock while reading, so two requests at once
    /// don't read the same file twice.
    pub fn load(&self, path: &str) -> Result<Arc<Calendar>, String> {
        let mut parsed = self.0.lock().map_err(|e| e.to_string())?;
        let unreadable = |e: std::io::Error| match e.kind() {
            ErrorKind::NotFound => "This file is missing. It may have been moved.".to_owned(),
            _ => format!("This file couldn't be read: {e}"),
        };
        let mut file = File::open(path).map_err(unreadable)?;
        let info = file.metadata().map_err(unreadable)?;
        let (size, modified) = (info.len(), info.modified().ok());
        if let Some(known) = parsed.get(path)
            && known.size == size
            && known.modified == modified
            && modified.is_some()
        {
            return Ok(known.calendar.clone());
        }
        let mut bytes = Vec::new();
        file.by_ref()
            .take(MAX_SIZE + 1)
            .read_to_end(&mut bytes)
            .map_err(unreadable)?;
        if bytes.len() as u64 > MAX_SIZE {
            return Err("This file is larger than 20 MB.".to_owned());
        }
        let calendar = Arc::new(ics::parse(&bytes)?);
        let known = Parsed {
            size,
            modified,
            calendar: calendar.clone(),
        };
        parsed.insert(path.to_owned(), known);
        Ok(calendar)
    }

    pub fn forget(&self, path: &str) {
        if let Ok(mut parsed) = self.0.lock() {
            parsed.remove(path);
        }
    }

    pub fn files(&self, paths: &[String]) -> Vec<CalendarFile> {
        let file = |path: &String| {
            let calendar = self.load(path);
            CalendarFile {
                path: path.clone(),
                name: name(path, calendar.as_deref().ok()),
                skipped: calendar.as_ref().map_or(0, |c| c.skipped),
                problem: calendar.err(),
            }
        };
        paths.iter().map(file).collect()
    }

    /// The events on the days `from` to `to` (`YYYY-MM-DD`, both included). A file that can't be
    /// read has none; `files` says why.
    pub fn events(
        &self,
        paths: &[String],
        from: &str,
        to: &str,
        home: Tz,
    ) -> Result<Found, String> {
        let day = |text: &str| {
            text.parse::<NaiveDate>()
                .map_err(|_| format!("{text} is not a date"))
        };
        let load = |path: &String| {
            let calendar = self.load(path).ok()?;
            Some((name(path, Some(&calendar)), calendar))
        };
        let calendars: Vec<_> = paths.iter().filter_map(load).collect();
        ics::events(&calendars, day(from)?, day(to)?, home)
    }
}

/// The calendar's own name, else the file's.
fn name(path: &str, calendar: Option<&Calendar>) -> String {
    let own = calendar.and_then(|c| c.name.clone());
    own.unwrap_or_else(|| {
        let stem = Path::new(path).file_stem().unwrap_or_default();
        stem.to_string_lossy().into_owned()
    })
}

/// Put `path` in the list, unless the same file is there already.
pub fn add(list: &mut Vec<String>, path: String) {
    let real = |path: &str| std::fs::canonicalize(path).ok();
    let new = real(&path);
    let same = |known: &String| *known == path || (new.is_some() && real(known) == new);
    if !list.iter().any(same) {
        list.push(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const VILNIUS: Tz = Tz::Europe__Vilnius;

    fn folder(name: &str) -> PathBuf {
        let folder = format!("foxnotes-test-{}-calendar-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn calendar(title: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261216\nSUMMARY:{title}\nEND:VEVENT\nEND:VCALENDAR\n"
        )
    }

    fn titles(calendars: &Calendars, paths: &[String]) -> Vec<String> {
        let found = calendars.events(paths, "2026-12-01", "2026-12-31", VILNIUS);
        found.unwrap().events.into_iter().map(|e| e.title).collect()
    }

    #[test]
    fn a_bad_file_says_so_and_the_others_still_show() {
        let base = folder("bad");
        let path = |name: &str| base.join(name).to_str().unwrap().to_owned();
        let paths = [path("work.ics"), path("gone.ics"), path("text.ics")];
        fs::write(&paths[0], calendar("Plan")).unwrap();
        fs::write(&paths[2], "hello").unwrap();

        let calendars = Calendars::default();
        assert_eq!(titles(&calendars, &paths), ["Plan"]);
        let files = calendars.files(&paths);
        assert_eq!(files[0].name, "work");
        assert_eq!(files[0].problem, None);
        assert!(files[1].problem.as_ref().unwrap().contains("missing"));
        assert!(
            files[2]
                .problem
                .as_ref()
                .unwrap()
                .contains("isn't a calendar")
        );

        // Over the size limit, without writing 20 MB.
        fs::File::create(&paths[2])
            .unwrap()
            .set_len(MAX_SIZE + 1)
            .unwrap();
        let files = calendars.files(&paths);
        assert!(files[2].problem.as_ref().unwrap().contains("20 MB"));
        assert!(
            calendars
                .events(&paths, "2026-12-01", "nonsense", VILNIUS)
                .is_err()
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_file_is_read_again_only_after_it_changed() {
        let base = folder("changed");
        let path = base.join("a.ics").to_str().unwrap().to_owned();
        let paths = [path.clone()];
        fs::write(&path, calendar("Old")).unwrap();
        let calendars = Calendars::default();
        assert_eq!(titles(&calendars, &paths), ["Old"]);
        let first = calendars.load(&path).unwrap();
        assert!(Arc::ptr_eq(&first, &calendars.load(&path).unwrap()));

        fs::write(&path, calendar("Changed")).unwrap();
        assert_eq!(titles(&calendars, &paths), ["Changed"]);
        // The file is only read.
        assert_eq!(fs::read_to_string(&path).unwrap(), calendar("Changed"));
        fs::remove_file(&path).unwrap();
        assert!(calendars.load(&path).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_same_file_is_added_once() {
        let base = folder("twice");
        let path = base.join("a.ics").to_str().unwrap().to_owned();
        fs::write(&path, calendar("Plan")).unwrap();
        let mut list = vec!["C:/gone.ics".to_owned()];
        add(&mut list, path.clone());
        add(&mut list, path.clone());
        // The same file, written another way.
        add(
            &mut list,
            base.join(".").join("a.ics").to_str().unwrap().to_owned(),
        );
        assert_eq!(list, ["C:/gone.ics".to_owned(), path]);
        fs::remove_dir_all(base).unwrap();
    }
}
