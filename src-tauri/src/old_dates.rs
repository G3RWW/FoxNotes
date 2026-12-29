//! "Add dates to old notes": gives notes the dates they miss, from the times of their files, and
//! takes them out again. dates.rs decides what is added. A note that can't be read, written or
//! understood is left as it is, and so is one that changed before its dates are taken out.
//!
//! Undo needs a record of what was put where. It is in the app's own data folder, never in the
//! vault, and holds no text of the notes, only hashes. Each line is saved before its note is
//! changed, so after a crash it still covers every note that has new dates.

use crate::commands::OpenVault;
use crate::dates::{self, FromFile, Insert, Names};
use crate::storage::{FileTimes, FsVault, VaultStorage};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Notes that were left as they are, with the paths of the first few.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Left {
    pub count: usize,
    pub paths: Vec<String>,
}

impl Left {
    fn push(&mut self, path: String) {
        self.count += 1;
        if self.paths.len() < 5 {
            self.paths.push(path);
        }
    }
}

/// How many notes get what.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Preview {
    pub both: usize,
    /// Only the date of the last edit, because the file's creation time isn't believable or the
    /// note has one.
    pub edited: usize,
    /// Only the creation date, because the note has one of the last edit.
    pub created: usize,
    /// Nothing is missing, or what is missing isn't known.
    pub have: usize,
    /// In a folder for templates.
    pub templates: usize,
    /// The top is unclear, or the file can't be read or written.
    pub left: Left,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Added {
    pub added: usize,
    pub failed: Left,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Removed {
    pub removed: usize,
    /// Changed, moved or deleted since.
    pub changed: usize,
    /// They stay in the record, so Undo can be tried again.
    pub failed: Left,
}

/// Whether a note is in a folder for templates. A note made from one gets a copy of its text, and
/// would get its dates too.
fn is_template(path: &str) -> bool {
    path.rsplit('/').skip(1).any(|folder| {
        let name = folder.trim_matches(|c: char| !c.is_alphabetic());
        ["template", "templates"].contains(&name.to_lowercase().as_str())
    })
}

/// A note as it is now, and what its file can give it.
struct Look {
    text: String,
    times: FileTimes,
    modified: u64,
    found: FromFile,
}

fn look(store: &dyn VaultStorage, path: &str, names: &Names) -> Result<Look, String> {
    let times = store.file_times(path)?;
    let known = |time: Option<SystemTime>| time.and_then(|time| Some((time, nanos(time)?)));
    let (time, modified) = known(times.modified).ok_or("the file has no date")?;
    let text = store.read_note(path)?;
    if store.file_times(path)?.modified != times.modified {
        return Err("another program is changing it".into());
    }
    let made = known(times.made).map(|(time, _)| dates::local(time));
    let found = dates::from_file(&text, made, dates::local(time), names);
    if matches!(found, FromFile::Add(_)) && store.is_read_only(path)? {
        return Err("it is read-only".into());
    }
    Ok(Look {
        text,
        times,
        modified,
        found,
    })
}

/// A file's time since 1970. Nothing for one that only says that the time isn't known.
fn nanos(time: SystemTime) -> Option<u64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_nanos()).ok().filter(|n| *n > 0)
}

fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

/// Count what `add` would do now. Only reads.
pub fn preview(root: &Path, names: &Names) -> Result<Preview, String> {
    let store = FsVault::new(root)?;
    let mut out = Preview::default();
    for note in store.list_notes()? {
        if is_template(&note.path) {
            out.templates += 1;
            continue;
        }
        match look(&store, &note.path, names).map(|look| look.found) {
            Ok(FromFile::Add(Insert {
                created, updated, ..
            })) => match (created, updated) {
                (true, true) => out.both += 1,
                (true, false) => out.created += 1,
                _ => out.edited += 1,
            },
            Ok(FromFile::Nothing) => out.have += 1,
            Ok(FromFile::Unsure) | Err(_) => out.left.push(note.path),
        }
    }
    Ok(out)
}

/// Give the notes of the vault at `root` their missing dates, and keep the record in `dir`. The
/// vault is only held while one note is written, so typing can be saved in between.
pub fn add(open: &OpenVault, root: &Path, names: &Names, dir: &Path) -> Result<Added, String> {
    let store = FsVault::new(root)?;
    let mut out = Added::default();
    let mut record = None;
    for note in store.list_notes()? {
        let path = note.path;
        if is_template(&path) {
            continue;
        }
        match look(&store, &path, names).map(|look| look.found) {
            Ok(FromFile::Add(_)) => {}
            // The preview named the ones that are unclear.
            Ok(_) => continue,
            Err(_) => {
                out.failed.push(path);
                continue;
            }
        }
        // Without a record nothing is changed.
        let record = match &mut record {
            Some(record) => record,
            None => record.insert(Record::start(dir, root)?),
        };
        match open.hold(|| add_one(&store, &path, names, record)) {
            Ok(true) => written(open, &mut out.added),
            Ok(false) => {}
            Err(_) => out.failed.push(path),
        }
    }
    if let Some(record) = record {
        record.finish(out.added);
        open.catch_up();
    }
    Ok(out)
}

/// Read the note once more and give it what it misses now. False when that is nothing.
fn add_one(
    store: &dyn VaultStorage,
    path: &str,
    names: &Names,
    record: &mut Record,
) -> Result<bool, String> {
    let note = look(store, path, names)?;
    let FromFile::Add(insert) = note.found else {
        return Ok(false);
    };
    let text = insert.into_text(&note.text);
    record.push(&Line::Note(Entry {
        path: path.to_owned(),
        before: hash(&note.text),
        after: hash(&text),
        modified: note.modified,
        at: insert.at,
        lines: insert.lines,
    }))?;
    store.write_note_at(path, &text, &note.times)?;
    Ok(true)
}

/// Count a written note, and let what waits for the vault go first.
fn written(open: &OpenVault, count: &mut usize) {
    *count += 1;
    // Bit by bit: the list the window asks for afterwards would else read every note at once.
    if count.is_multiple_of(100) {
        open.catch_up();
    }
    std::thread::sleep(Duration::from_millis(1));
}

/// Take the dates that `add` put in out again, where the note is still exactly as it was written.
pub fn undo(open: &OpenVault, root: &Path, dir: &Path) -> Result<Removed, String> {
    let store = FsVault::new(root)?;
    let (entries, _) = load(dir, root)?.ok_or("There are no added dates to undo.")?;
    let there: HashSet<String> = store.list_notes()?.into_iter().map(|n| n.path).collect();
    let mut out = Removed::default();
    let mut again = Vec::new();
    for entry in entries {
        if !there.contains(&entry.path) {
            out.changed += 1;
            continue;
        }
        match open.hold(|| remove_one(&store, &entry)) {
            Ok(Took::Out) => written(open, &mut out.removed),
            Ok(Took::Nothing) => {}
            Ok(Took::Changed) => out.changed += 1,
            Err(_) => {
                out.failed.push(entry.path.clone());
                again.push(entry);
            }
        }
    }
    open.catch_up();
    let file = file(dir, root);
    if again.is_empty() {
        fs::remove_file(&file).map_err(|e| e.to_string())?;
    } else {
        // Failing to shorten the record does no harm: the others no longer match it.
        let _ = shorten(&file, root, again);
    }
    Ok(out)
}

enum Took {
    Out,
    /// The dates were never written, or are out already.
    Nothing,
    Changed,
}

fn remove_one(store: &dyn VaultStorage, entry: &Entry) -> Result<Took, String> {
    let times = store.file_times(&entry.path)?;
    let text = store.read_note(&entry.path)?;
    let now = hash(&text);
    if now == entry.before {
        return Ok(Took::Nothing);
    }
    let end = entry.at.saturating_add(entry.lines.len());
    if now != entry.after || text.get(entry.at..end) != Some(&entry.lines) {
        return Ok(Took::Changed);
    }
    let old = [&text[..entry.at], &text[end..]].concat();
    if hash(&old) != entry.before {
        return Ok(Took::Changed);
    }
    if store.is_read_only(&entry.path)? {
        return Err("it is read-only".into());
    }
    let times = FileTimes {
        modified: Some(UNIX_EPOCH + Duration::from_nanos(entry.modified)),
        ..times
    };
    store.write_note_at(&entry.path, &old, &times)?;
    Ok(Took::Out)
}

/// How many notes `undo` has a record of, or nothing when there is none that can be used.
pub fn added(root: &Path, dir: &Path) -> Option<usize> {
    let (_, count) = load(dir, root).ok()??;
    (count > 0).then_some(count)
}

/// What was done to one note.
#[derive(Serialize, Deserialize)]
struct Entry {
    path: String,
    /// The hashes of the note without and with its new dates.
    before: String,
    after: String,
    /// The file's modified time, in nanoseconds since 1970.
    modified: u64,
    /// What was put where, in bytes.
    at: usize,
    lines: String,
}

/// One line of the record: a short hash of the JSON after it, and that JSON.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Line {
    /// The first line: the vault's folder.
    Vault(String),
    Note(Entry),
    /// The last line, missing after a crash: how many notes were changed.
    Done(usize),
}

impl Line {
    fn to_text(&self) -> Result<String, String> {
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        Ok(format!("{} {json}\n", &hash(&json)[..16]))
    }

    fn read(line: &[u8]) -> Option<Self> {
        let (sum, json) = std::str::from_utf8(line).ok()?.split_once(' ')?;
        (hash(json)[..16] == *sum).then_some(())?;
        serde_json::from_str(json).ok()
    }
}

/// The record of the vault at `root`. The index names its file the same way.
fn file(dir: &Path, root: &Path) -> PathBuf {
    let id = hash(&root.to_string_lossy());
    dir.join(format!("added-dates-{}.txt", &id[..16]))
}

/// The record while dates are being added.
struct Record {
    file: fs::File,
    path: PathBuf,
    /// The record before this one, until this one is of use.
    old: PathBuf,
    len: u64,
}

impl Record {
    fn start(dir: &Path, root: &Path) -> Result<Self, String> {
        let failed = |e: std::io::Error| format!("the record for Undo can't be written: {e}");
        fs::create_dir_all(dir).map_err(failed)?;
        let path = file(dir, root);
        let old = path.with_extension("old");
        match fs::rename(&path, &old) {
            Ok(()) => {}
            // One that a crash left there is older still.
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let _ = fs::remove_file(&old);
            }
            Err(e) => return Err(failed(e)),
        }
        let file = match fs::File::create(&path) {
            Ok(file) => file,
            Err(e) => {
                let _ = fs::rename(&old, &path);
                return Err(failed(e));
            }
        };
        let mut record = Self {
            file,
            path,
            old,
            len: 0,
        };
        if let Err(e) = record.push(&Line::Vault(root.to_string_lossy().into_owned())) {
            record.finish(0);
            return Err(format!("the record for Undo can't be written: {e}"));
        }
        Ok(record)
    }

    /// Add a line and wait until it is on the disk. Half a line is taken away again.
    fn push(&mut self, line: &Line) -> Result<(), String> {
        let text = line.to_text()?;
        self.file
            .set_len(self.len)
            .and_then(|()| self.file.seek(SeekFrom::Start(self.len)))
            .and_then(|_| self.file.write_all(text.as_bytes()))
            .and_then(|()| self.file.sync_data())
            .map_err(|e| e.to_string())?;
        self.len += text.len() as u64;
        Ok(())
    }

    /// When no note was changed, the record before this one comes back.
    fn finish(mut self, added: usize) {
        if added > 0 {
            let _ = self.push(&Line::Done(added));
            let _ = fs::remove_file(&self.old);
            return;
        }
        drop(self.file);
        if fs::rename(&self.old, &self.path).is_err() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Replace the record by one with only `entries`.
fn shorten(file: &Path, root: &Path, entries: Vec<Entry>) -> Result<(), String> {
    let count = entries.len();
    let mut text = Line::Vault(root.to_string_lossy().into_owned()).to_text()?;
    for entry in entries {
        text += &Line::Note(entry).to_text()?;
    }
    text += &Line::Done(count).to_text()?;
    let tmp = file.with_extension("tmp");
    fs::write(&tmp, text)
        .and_then(|()| fs::rename(&tmp, file))
        .map_err(|e| e.to_string())
}

/// The record of the vault at `root` and how many notes it is about; nothing when there is none.
/// One that is damaged, or about another vault, is refused as a whole.
fn load(dir: &Path, root: &Path) -> Result<Option<(Vec<Entry>, usize)>, String> {
    const DAMAGED: &str = "The record of the added dates is damaged, so nothing was changed.";
    let bytes = match fs::read(file(dir, root)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    // A last line without its end is from a crash, before its note was changed.
    let whole = bytes.iter().rposition(|b| *b == b'\n').ok_or(DAMAGED)?;
    let mut lines = bytes[..whole].split(|b| *b == b'\n').map(Line::read);
    match lines.next().flatten() {
        Some(Line::Vault(vault)) if vault == root.to_string_lossy() => {}
        Some(Line::Vault(_)) => {
            return Err("The record of the added dates is about another vault.".into());
        }
        _ => return Err(DAMAGED.into()),
    }
    let (mut entries, mut done) = (Vec::new(), None);
    for line in lines {
        match line {
            Some(Line::Note(entry)) if done.is_none() => entries.push(entry),
            Some(Line::Done(count)) if done.is_none() => done = Some(count),
            _ => return Err(DAMAGED.into()),
        }
    }
    let count = done.unwrap_or(entries.len());
    Ok(Some((entries, count)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// 2024-05-06, some time in the day, with a part of a second.
    const MODIFIED: u64 = 1_715_000_000_123_456_700;
    const HOUR: u64 = 3_600_000_000_000;

    struct Case {
        base: PathBuf,
        vault: PathBuf,
        data: PathBuf,
        open: OpenVault,
        names: Names,
    }

    impl Case {
        fn new(name: &str, notes: &[(&str, &str)]) -> Self {
            let id = std::process::id();
            let base = std::env::temp_dir().join(format!("foxnotes-test-{id}-old-{name}"));
            let _ = fs::remove_dir_all(&base);
            let (vault, data) = (base.join("vault"), base.join("data"));
            fs::create_dir_all(&vault).unwrap();
            let open = OpenVault::default();
            let case = Self {
                base,
                vault,
                data,
                open,
                names: Names::default(),
            };
            for (path, text) in notes {
                case.put(path, text.as_bytes());
            }
            case.open.open(&case.vault, &case.data).unwrap();
            case
        }

        /// Write a file that was made an hour before it was last changed.
        fn put(&self, path: &str, bytes: &[u8]) {
            let full = self.vault.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, bytes).unwrap();
            self.set_times(path, MODIFIED - HOUR, MODIFIED);
        }

        fn set_times(&self, path: &str, made: u64, modified: u64) {
            let time = |nanos| UNIX_EPOCH + Duration::from_nanos(nanos);
            let times = fs::FileTimes::new().set_modified(time(modified));
            #[cfg(windows)]
            let times = std::os::windows::fs::FileTimesExt::set_created(times, time(made));
            #[cfg(not(windows))]
            let _ = made;
            let file = fs::File::options()
                .write(true)
                .open(self.vault.join(path))
                .unwrap();
            file.set_times(times).unwrap();
        }

        fn lock(&self, path: &str, on: bool) {
            let full = self.vault.join(path);
            let mut rights = fs::metadata(&full).unwrap().permissions();
            rights.set_readonly(on);
            fs::set_permissions(full, rights).unwrap();
        }

        fn text(&self, path: &str) -> String {
            fs::read_to_string(self.vault.join(path)).unwrap()
        }

        /// Every file with its bytes and times.
        fn files(&self) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime, Option<SystemTime>)> {
            let mut out = BTreeMap::new();
            let mut folders = vec![self.vault.clone()];
            while let Some(folder) = folders.pop() {
                for entry in fs::read_dir(folder).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        folders.push(path);
                        continue;
                    }
                    let meta = fs::metadata(&path).unwrap();
                    let made = cfg!(windows).then(|| meta.created().unwrap());
                    let bytes = fs::read(&path).unwrap();
                    out.insert(path, (bytes, meta.modified().unwrap(), made));
                }
            }
            out
        }

        fn preview(&self) -> Preview {
            preview(&self.vault, &self.names).unwrap()
        }

        fn add(&self) -> Added {
            add(&self.open, &self.vault, &self.names, &self.data).unwrap()
        }

        fn undo(&self) -> Result<Removed, String> {
            undo(&self.open, &self.vault, &self.data)
        }

        fn added(&self) -> Option<usize> {
            added(&self.vault, &self.data)
        }

        fn record(&self) -> PathBuf {
            file(&self.data, &self.vault)
        }

        fn end(self) {
            fs::remove_dir_all(self.base).unwrap();
        }
    }

    fn shown(nanos: u64) -> String {
        let time = dates::local(UNIX_EPOCH + Duration::from_nanos(nanos));
        time.format("%Y-%m-%dT%H:%M:%S").to_string()
    }

    fn left(paths: &[&str]) -> Left {
        Left {
            count: paths.len(),
            paths: paths.iter().map(|p| (*p).to_owned()).collect(),
        }
    }

    fn removed(removed: usize, changed: usize, failed: &[&str]) -> Removed {
        Removed {
            removed,
            changed,
            failed: left(failed),
        }
    }

    /// The date of the last edit, and the creation date where the system can be told one.
    fn both() -> String {
        let created = format!("created: {}\n", shown(MODIFIED - HOUR));
        let created = if cfg!(windows) { &created } else { "" };
        format!("{created}updated: {}\n", shown(MODIFIED))
    }

    #[cfg(windows)]
    #[test]
    fn adds_what_the_preview_said_and_undo_gives_every_byte_and_time_back() {
        let case = Case::new(
            "all",
            &[
                ("Plain.md", "text"),
                ("empty.md", ""),
                ("in/ąč 🦊.MD", "\u{feff}---\r\na: 1 🦊\r\n---\r\nb\nc\r\n"),
                ("windows.md", "\u{feff}a\r\nb"),
                ("only edited.md", "---\nCreated: soon\n---\n"),
                ("only created.md", "---\nModified: 2024-05-06\n---\n"),
                ("copied.md", "x"),
                ("old copy.md", "---\nupdated: 2020-01-01\n---\n"),
                (
                    "has.md",
                    "---\ndate created: 2020-01-01\nedited: 2020-01-02\n---\n",
                ),
                ("line.md", "---\ntext that isn't a property\n---\n"),
                ("open.md", "---\na: 1\n"),
                ("Templates/Meeting.md", "about"),
                ("Books.base", "views: []\n"),
                ("Board.canvas", "{}"),
                (".obsidian/x.md", "x"),
                (".trash/y.md", "y"),
                ("in/.hidden.md", "z"),
            ],
        );
        case.put("latin.md", b"caf\xe9");
        case.put("fixed.md", b"read-only");
        case.lock("fixed.md", true);
        case.set_times("copied.md", MODIFIED + HOUR, MODIFIED);
        case.put("undated.md", b"x");
        case.set_times("undated.md", MODIFIED, 0);
        case.open.list().unwrap();
        let before = case.files();

        let expected = Preview {
            both: 4,
            edited: 2,
            created: 1,
            have: 2,
            templates: 1,
            left: left(&["fixed.md", "latin.md", "line.md", "open.md", "undated.md"]),
        };
        assert_eq!(case.preview(), expected);
        assert_eq!(case.files(), before, "counting changes nothing");
        assert_eq!(case.added(), None);
        let failed = left(&["fixed.md", "latin.md", "undated.md"]);
        assert_eq!(case.add(), Added { added: 7, failed });

        let both = both();
        assert_eq!(case.text("Plain.md"), format!("---\n{both}---\ntext"));
        assert_eq!(case.text("empty.md"), format!("---\n{both}---\n"));
        let windows = both.replace('\n', "\r\n");
        assert_eq!(
            case.text("in/ąč 🦊.MD"),
            format!("\u{feff}---\r\na: 1 🦊\r\n{windows}---\r\nb\nc\r\n")
        );
        assert_eq!(
            case.text("windows.md"),
            format!("\u{feff}---\r\n{windows}---\r\na\r\nb")
        );
        let updated = format!("updated: {}\n", shown(MODIFIED));
        assert_eq!(
            case.text("only edited.md"),
            format!("---\nCreated: soon\n{updated}---\n")
        );
        assert_eq!(
            case.text("only created.md"),
            format!(
                "---\nModified: 2024-05-06\ncreated: {}\n---\n",
                shown(MODIFIED - HOUR)
            )
        );
        assert_eq!(case.text("copied.md"), format!("---\n{updated}---\nx"));
        // Only the bytes of the changed notes are others: no time, no other file.
        let after = case.files();
        assert_eq!(after.len(), before.len());
        let mut changed = 0;
        for (path, (bytes, modified, made)) in &before {
            let now = &after[path];
            assert_eq!((&now.1, &now.2), (modified, made), "{path:?}");
            changed += usize::from(now.0 != *bytes);
        }
        assert_eq!(changed, 7);
        // The index knows the new properties, although the times say that nothing changed.
        let all: BTreeMap<_, _> = case.open.properties().unwrap().into_iter().collect();
        assert_eq!(all["Plain.md"]["updated"], shown(MODIFIED));

        // Nothing is left to add, and trying keeps the way back.
        let again = case.preview();
        assert_eq!((again.both, again.edited, again.created), (0, 0, 0));
        assert_eq!((again.have, again.left.count), (9, 5));
        assert_eq!(case.add().added, 0);
        assert_eq!(case.added(), Some(7));
        let record = fs::read_to_string(case.record()).unwrap();
        assert!(!record.contains("🦊\\r") && !record.contains("text"));

        // Undo works for an app that was started again.
        let fresh = OpenVault::default();
        fresh.open(&case.vault, &case.data).unwrap();
        assert_eq!(
            undo(&fresh, &case.vault, &case.data),
            Ok(removed(7, 0, &[]))
        );
        assert_eq!(case.files(), before);
        assert_eq!(case.added(), None);
        assert!(case.undo().is_err(), "only once");
        assert_eq!(case.preview(), expected);
        case.lock("fixed.md", false);
        case.end();
    }

    #[test]
    fn the_note_as_it_is_when_it_is_written_counts() {
        let case = Case::new("late", &[("a.md", "a"), ("b.md", "b"), ("c.md", "c")]);
        let preview = case.preview();
        assert_eq!(preview.both + preview.edited, 3);
        case.put(
            "a.md",
            b"---\ncreated: 2020-01-01\nmodified: 2020-01-01\n---\n",
        );
        case.put("b.md", b"---\nk: 1\n---\nnew");
        case.put("c.md", b"---\nnot sure");
        assert_eq!(case.add().added, 1);
        assert_eq!(
            case.text("a.md"),
            "---\ncreated: 2020-01-01\nmodified: 2020-01-01\n---\n"
        );
        assert_eq!(case.text("b.md"), format!("---\nk: 1\n{}---\nnew", both()));
        assert_eq!(case.text("c.md"), "---\nnot sure");
        case.end();
    }

    #[test]
    fn chosen_names_are_added_and_undo_needs_no_names() {
        let mut case = Case::new(
            "names",
            &[("a.md", "a"), ("b.md", "---\nChanged: soon\n---\n")],
        );
        case.names = Names::new("Made on", "changed").unwrap();
        let before = case.files();
        case.add();
        let updated = shown(MODIFIED);
        assert!(
            case.text("a.md")
                .contains(&format!("changed: {updated}\n---\na"))
        );
        assert_eq!(case.text("b.md").matches("hanged:").count(), 1);
        case.names = Names::default();
        case.undo().unwrap();
        assert_eq!(case.files(), before);
        case.end();
    }

    #[test]
    fn undo_leaves_what_changed_moved_or_went_away() {
        let names = ["a", "b", "c", "d", "e"].map(|name| format!("{name}.md"));
        let notes: Vec<_> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
        let case = Case::new("since", &notes);
        assert_eq!(case.add().added, 5);
        let typed = case.text("a.md") + "!";
        fs::write(case.vault.join("a.md"), &typed).unwrap();
        fs::rename(case.vault.join("b.md"), case.vault.join("z.md")).unwrap();
        fs::remove_file(case.vault.join("c.md")).unwrap();
        // Saved again with the same text: still as FoxNotes wrote it.
        let same = case.text("d.md");
        fs::write(case.vault.join("d.md"), same).unwrap();
        let moved = case.text("z.md");

        assert_eq!(case.undo(), Ok(removed(2, 3, &[])));
        assert_eq!(case.text("a.md"), typed);
        assert_eq!(case.text("z.md"), moved);
        assert!(!case.vault.join("c.md").exists() && !case.vault.join("b.md").exists());
        assert_eq!(
            (case.text("d.md"), case.text("e.md")),
            ("d.md".into(), "e.md".into())
        );
        let modified = fs::metadata(case.vault.join("d.md")).unwrap().modified();
        assert_eq!(nanos(modified.unwrap()), Some(MODIFIED));
        case.end();
    }

    #[test]
    fn a_note_that_cannot_be_written_can_be_tried_again() {
        let case = Case::new("again", &[("a.md", "a"), ("b.md", "b")]);
        let before = case.files();
        case.add();
        case.lock("a.md", true);
        assert_eq!(case.undo(), Ok(removed(1, 0, &["a.md"])));
        assert_eq!(case.added(), Some(1));
        case.lock("a.md", false);
        assert_eq!(case.undo(), Ok(removed(1, 0, &[])));
        assert_eq!(case.files(), before);
        assert_eq!(case.added(), None);
        case.end();
    }

    #[test]
    fn undo_works_after_a_crash_halfway() {
        let notes = [("a.md", "a"), ("b.md", "b"), ("c.md", "c")];
        let case = Case::new("crash", &notes);
        let before = case.files();
        case.add();
        // As if FoxNotes stopped before `b.md` was written and before `c.md` was recorded.
        case.put("b.md", b"b");
        case.put("c.md", b"c");
        let record = fs::read(case.record()).unwrap();
        let ends: Vec<_> = (0..record.len()).filter(|i| record[*i] == b'\n').collect();
        for cut in [ends[2] + 1, ends[2] + 40] {
            fs::write(case.record(), &record[..cut]).unwrap();
            assert_eq!(case.added(), Some(2));
        }
        assert_eq!(case.undo(), Ok(removed(1, 0, &[])));
        assert_eq!(case.files(), before);
        case.end();
    }

    #[test]
    fn a_damaged_record_or_one_of_another_vault_is_never_used() {
        let case = Case::new("damaged", &[("a.md", "a"), ("b.md", "b")]);
        assert!(case.undo().is_err(), "there is none");
        case.add();
        let after = case.files();
        let good = fs::read(case.record()).unwrap();
        // Any changed byte, but for the last line's end, which a crash can take too.
        for at in 0..good.len() - 1 {
            let mut bad = good.clone();
            bad[at] ^= 1;
            fs::write(case.record(), &bad).unwrap();
            assert_eq!(case.added(), None, "{at}");
            assert!(case.undo().is_err(), "{at}");
        }
        for bad in [&b""[..], b"\n", b"x", &good[1..]] {
            fs::write(case.record(), bad).unwrap();
            assert!(case.undo().is_err());
        }
        fs::write(case.record(), &good).unwrap();
        let other = Case::new("other", &[("a.md", "a"), ("b.md", "b")]);
        fs::create_dir_all(&other.data).unwrap();
        fs::copy(case.record(), other.record()).unwrap();
        assert!(other.undo().unwrap_err().contains("another vault"));
        assert_eq!(other.added(), None);
        other.end();
        assert_eq!(case.files(), after);
        assert_eq!(case.undo(), Ok(removed(2, 0, &[])));
        case.end();
    }

    #[test]
    fn nothing_is_changed_without_a_record() {
        let case = Case::new("no-record", &[("a.md", "a")]);
        let before = case.files();
        fs::write(case.base.join("file"), "").unwrap();
        let blocked = case.base.join("file");
        assert!(add(&case.open, &case.vault, &case.names, &blocked).is_err());
        assert_eq!(case.files(), before);
        case.end();
    }

    /// Add dates to `count` notes while typing is saved all the time. Returns how many saves that
    /// were, how long the slowest took, and how long it all took.
    fn type_while_adding(name: &str, count: usize) -> (usize, Duration, Duration) {
        let names: Vec<_> = (0..count).map(|i| format!("{i}.md")).collect();
        let notes: Vec<_> = names.iter().map(|n| (n.as_str(), "x")).collect();
        let case = Case::new(name, &notes);
        let (mut saves, mut slowest) = (0, Duration::ZERO);
        let begin = std::time::Instant::now();
        std::thread::scope(|scope| {
            let adding = scope.spawn(|| case.add());
            while !adding.is_finished() {
                let start = std::time::Instant::now();
                let text = format!("typed {saves}");
                case.open.save("mine.md", text, None, None).unwrap();
                slowest = slowest.max(start.elapsed());
                saves += 1;
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(adding.join().unwrap().added >= count);
        });
        let took = begin.elapsed();
        let last = format!("typed {}", saves - 1);
        assert!(case.text("mine.md").ends_with(&last));
        case.end();
        (saves, slowest, took)
    }

    #[test]
    fn typing_can_be_saved_while_dates_are_added() {
        let (saves, slowest, _) = type_while_adding("typing", 150);
        assert!(saves > 5, "{saves} saves, the slowest took {slowest:?}");
    }

    /// `cargo test --release -- --ignored --nocapture dates_for_5000`
    #[test]
    #[ignore = "a measurement"]
    fn dates_for_5000_notes() {
        let (saves, slowest, took) = type_while_adding("5000", 5000);
        println!("{took:?} in all, {saves} saves, the slowest took {slowest:?}");
    }

    /// Made-up notes, added and undone on the disk.
    #[test]
    fn many_notes_come_back_exactly() {
        const PIECES: [&str; 16] = [
            "---",
            "---",
            "---",
            "a: 1",
            "created: 2020-01-01",
            "Updated: x",
            "- x",
            "  - y",
            "# c",
            "",
            "text",
            "🦊 ąč",
            "\u{feff}",
            "modified:",
            "--- ",
            "a\rb",
        ];
        let mut seed = 11u32;
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % below
        };
        let case = Case::new("many", &[]);
        for i in 0..250 {
            let mut text = String::from(["", "\u{feff}", "---\n", "---\r\n"][random(4)]);
            for _ in 0..random(8) {
                text.push_str(PIECES[random(PIECES.len())]);
                text.push_str(["\n", "\n", "\r\n", ""][random(4)]);
            }
            let path = format!("{}/{i}.md", i % 7);
            case.put(&path, text.as_bytes());
            let made = MODIFIED - HOUR + random(3) as u64 * HOUR;
            case.set_times(&path, made, MODIFIED + random(1000) as u64 * 100);
        }
        let before = case.files();
        let found = case.preview();
        let all = found.both + found.edited + found.created;
        assert!(
            all > 50 && found.have > 0 && found.left.count > 20,
            "{found:?}"
        );
        assert_eq!(case.add().added, all);
        let rest = case.preview();
        assert_eq!(rest.both + rest.edited + rest.created, 0);
        assert_eq!(rest.have, found.have + all);
        assert_eq!(case.undo(), Ok(removed(all, 0, &[])));
        assert_eq!(case.files(), before);
        case.end();
    }

    #[test]
    fn templates_are_known_by_their_folder() {
        for path in [
            "templates/Day.md",
            "Work/Template/a.md",
            "_Templates/x/a.md",
            "99 Templates/a.md",
        ] {
            assert!(is_template(path), "{path}");
        }
        for path in [
            "Templates.md",
            "Work/template.md",
            "My templates list/a.md",
            "a.md",
        ] {
            assert!(!is_template(path), "{path}");
        }
    }
}
