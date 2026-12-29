//! The commands the front end calls. Thin wrappers over `OpenVault`, which holds the open
//! vault and its cached index, so the logic is testable without a running app.

use crate::dates::{self, Change, Dating, Names, NoteDates, dated};
use crate::index::NoteIndex;
use crate::old_dates;
use crate::picture;
use crate::storage::{FsVault, NoteStat, VaultStorage};
use crate::vault::NoteEntry;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};
use tauri::image::Image;
use tauri::{Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_store::StoreExt;

/// FoxNotes' own settings file, in the app data folder (never the vault).
const SETTINGS: &str = "settings.json";
const LAST_VAULT: &str = "lastVault";
/// "Record dates in notes". On until it is switched off.
const RECORD_DATES: &str = "recordDates";
const DATE_NAMES: &str = "dateNames";
#[cfg(desktop)]
const CALENDAR_FILES: &str = "calendarFiles";

/// What a rename did: the note's new path and how many links and board cards now point to it.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Renamed {
    pub path: String,
    pub links_updated: usize,
    /// Each rewritten note's or board's path before the rename and its text before, for Undo.
    pub originals: Vec<(String, String)>,
}

struct Session {
    root: PathBuf,
    store: Box<dyn VaultStorage>,
    index: NoteIndex,
    /// Where the index is cached, in the app's own data folder.
    cache: PathBuf,
}

#[derive(Default)]
pub struct OpenVault(Mutex<Option<Session>>);

/// The orders of the note list that go by a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Edited,
    Created,
}

/// The open vault's file watcher; replacing it stops the old one.
#[cfg(desktop)]
#[derive(Default)]
pub struct Watching(Mutex<Option<crate::watcher::VaultWatcher>>);

/// The calendar files as last read, and a lock for changing the list of them.
#[cfg(desktop)]
#[derive(Default)]
pub struct CalendarList {
    files: crate::calendars::Calendars,
    changing: Mutex<()>,
}

/// Whether Win+Alt+N opens quick capture from any program. False on Android, and when another
/// program already has the key.
#[derive(Default)]
pub struct CaptureShortcut(AtomicBool);

impl CaptureShortcut {
    pub fn set(&self, registered: bool) {
        self.0.store(registered, Ordering::Relaxed);
    }
}

/// Every board's path and text; one that can't be read is skipped, so it never blocks a rename.
fn boards(store: &dyn VaultStorage) -> Result<Vec<(String, String)>, String> {
    Ok(store
        .list_canvases()?
        .into_iter()
        .filter_map(|b| store.read_note(&b.path).ok().map(|text| (b.path, text)))
        .collect())
}

/// Whether `file` says the same as `text` from the editor, which has only `\n` line endings.
fn same_text(file: &str, text: &str) -> bool {
    file == text || file.contains('\r') && file.replace("\r\n", "\n").replace('\r', "\n") == text
}

/// `text` from the editor with the line endings that most lines of `file` have.
fn endings_of(file: &str, text: String) -> String {
    let windows = file.matches("\r\n").count();
    if windows * 2 > file.matches('\n').count() {
        text.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        text
    }
}

/// Where a `dating` is asked for, it is what the note's dates get, and `None` when they are off.
impl OpenVault {
    /// Open the folder at `root` as the vault, using the index cached under `cache_dir`.
    pub fn open(&self, root: &Path, cache_dir: &Path) -> Result<Vec<NoteEntry>, String> {
        let id = blake3::hash(root.to_string_lossy().as_bytes()).to_hex();
        let cache = cache_dir.join(format!("index-{}.json", &id[..16]));
        let session = Session {
            root: root.to_path_buf(),
            store: Box::new(FsVault::new(root)?),
            index: NoteIndex::load(&cache),
            cache,
        };
        *self.0.lock().map_err(|e| e.to_string())? = Some(session);
        self.list()
    }

    /// Bring the index up to date (cheap when nothing changed) and return every note.
    pub fn list(&self) -> Result<Vec<NoteEntry>, String> {
        self.with(|s| {
            s.index.refresh(s.store.as_ref())?;
            // The cache only saves time on the next launch; failing to write it is not an error.
            let _ = s.index.save(&s.cache);
            Ok(s.index
                .notes
                .iter()
                .map(|(path, n)| NoteEntry {
                    path: path.clone(),
                    name: n.name.clone(),
                    size: n.size,
                    modified_ms: n.modified_ms,
                    made_ms: n.made_ms,
                })
                .collect())
        })
    }

    pub fn read(&self, path: &str) -> Result<String, String> {
        self.with(|s| s.store.read_note(path))
    }

    /// The dates to show for a note; only reads.
    pub fn note_dates(&self, path: &str, names: &Names) -> Result<NoteDates, String> {
        self.with(|s| {
            let text = s.store.read_note(path)?;
            let times = s.store.file_times(path)?;
            Ok(dates::shown(
                &text,
                times.made.map(dates::local),
                times.modified.map(dates::local),
                names,
            ))
        })
    }

    /// Every note's path with the date the line under its title would show for `order`, or none.
    /// Takes the notes as of the last listing and asks the disk nothing.
    pub fn note_order(
        &self,
        order: Order,
        names: &Names,
    ) -> Result<Vec<(String, Option<String>)>, String> {
        let time = |ms: u64| (ms > 0).then(|| dates::local(UNIX_EPOCH + Duration::from_millis(ms)));
        self.with(|s| {
            let notes = s.index.notes.iter().map(|(path, n)| {
                let shown =
                    dates::shown_from(&n.dates, time(n.made_ms), time(n.modified_ms), names);
                let date = match order {
                    Order::Created => shown.created,
                    Order::Edited => shown.edited,
                };
                (path.clone(), date.map(|date| date.at))
            });
            Ok(notes.collect())
        })
    }

    /// Write a file exactly as it is given.
    pub fn write(&self, path: &str, content: &str) -> Result<(), String> {
        self.with(|s| s.store.write_note(path, content))
    }

    /// Save typed text, with the note's dates when `change` says what they are for. Returns the
    /// text as written. Writes nothing when the note already says the same.
    pub fn save(
        &self,
        path: &str,
        text: String,
        change: Option<Change>,
        dating: Option<&Dating>,
    ) -> Result<String, String> {
        self.with(|s| {
            // A note that can't be read is left to `write_note`, which says what is wrong.
            let file = s.store.read_note(path).ok();
            if file.as_ref().is_some_and(|file| same_text(file, &text)) {
                return Ok(text);
            }
            // Typed and taken back in a day that has no note yet.
            if change == Some(Change::New) && text.is_empty() && s.store.stat(path).is_err() {
                return Ok(text);
            }
            let is_note = path.to_lowercase().ends_with(".md");
            let text = match change.filter(|_| is_note) {
                Some(change) => dated(text, dating, change),
                None => text,
            };
            let text = match file {
                Some(file) => endings_of(&file, text),
                None => text,
            };
            s.store.write_note(path, &text)?;
            Ok(text)
        })
    }

    /// Rename a note to `name` in its folder, first pointing every link and board card to it at the
    /// new name (links first, file last, as Obsidian does).
    /// shortcut: two notes with the same name in different folders share their links; resolve
    /// by folder when folders get their own screen.
    pub fn rename(&self, from: &str, name: &str) -> Result<Renamed, String> {
        let to = crate::vault::renamed_path(from, name)?;
        self.with(|s| {
            s.index.refresh(s.store.as_ref())?;
            let old = s
                .index
                .notes
                .get(from)
                .map(|n| n.name.clone())
                .ok_or(format!("{from} no longer exists"))?;
            if s.store.is_taken(from, &to) {
                return Err(format!("{to} already exists"));
            }
            // Read and rewrite everything before the first write, so a linking note that can't
            // be read refuses the rename while nothing has changed yet.
            let (mut links_updated, mut originals, mut writes) = (0, Vec::new(), Vec::new());
            for path in s.index.backlinks(&old) {
                let before = s.store.read_note(&path).map_err(|e| {
                    if e.starts_with(&path) {
                        e
                    } else {
                        format!("couldn't read {path}: {e}")
                    }
                })?;
                let (text, n) = crate::links::rewrite(&before, &old, name.trim());
                if n > 0 {
                    links_updated += n;
                    writes.push(text);
                    originals.push((path, before));
                }
            }
            for (path, before) in boards(s.store.as_ref())? {
                let (text, n) = crate::canvas::repoint(&before, from, &to);
                if n > 0 {
                    links_updated += n;
                    writes.push(text);
                    originals.push((path, before));
                }
            }
            for ((path, _), text) in originals.iter().zip(&writes) {
                s.store.write_note(path, text)?;
            }
            s.store.rename_note(from, &to)?;
            Ok(Renamed {
                path: to.clone(),
                links_updated,
                originals,
            })
        })
    }

    /// The notes, then boards, that a rename of `from` would change, with how many links or cards
    /// in each.
    pub fn rename_preview(&self, from: &str) -> Result<Vec<(String, usize)>, String> {
        self.with(|s| {
            s.index.refresh(s.store.as_ref())?;
            let old = s
                .index
                .notes
                .get(from)
                .map(|n| n.name.clone())
                .ok_or(format!("{from} no longer exists"))?;
            let mut out = Vec::new();
            for path in s.index.backlinks(&old) {
                let n = crate::links::rewrite(&s.store.read_note(&path)?, &old, &old).1;
                if n > 0 {
                    out.push((path, n));
                }
            }
            for (path, text) in boards(s.store.as_ref())? {
                let n = crate::canvas::repoint(&text, from, from).1;
                if n > 0 {
                    out.push((path, n));
                }
            }
            Ok(out)
        })
    }

    /// Undo a rename: move the note at `path` back to `from` (refused if `from` is taken),
    /// then write back every rewritten note's and board's old text.
    pub fn undo_rename(
        &self,
        path: &str,
        from: &str,
        originals: &[(String, String)],
    ) -> Result<(), String> {
        self.with(|s| {
            s.store.rename_note(path, from)?;
            for (p, text) in originals {
                s.store.write_note(p, text)?;
            }
            Ok(())
        })
    }

    /// Delete a note and return its text (for Undo).
    pub fn delete(&self, path: &str) -> Result<String, String> {
        self.with(|s| s.store.delete_note(path))
    }

    /// Every open task across the vault, read fresh (cheap when nothing changed) so a task just
    /// ticked is gone.
    pub fn open_tasks(&self) -> Result<Vec<(String, crate::tasks::Task)>, String> {
        self.with(|s| {
            s.index.refresh(s.store.as_ref())?;
            Ok(s.index.open_tasks())
        })
    }

    /// Links between existing notes, read fresh, for the graph view.
    pub fn graph(&self) -> Result<Vec<(String, String)>, String> {
        self.with(|s| {
            s.index.refresh(s.store.as_ref())?;
            Ok(s.index.graph())
        })
    }

    /// Every note's frontmatter properties, read fresh, for table views.
    pub fn properties(&self) -> Result<Vec<(String, Properties)>, String> {
        self.with(|s| {
            s.index.refresh(s.store.as_ref())?;
            Ok(s.index.properties())
        })
    }

    /// Tick the open task on `line` of `path` (`- [ ]` becomes `- [x]`). Refused when that line no
    /// longer holds the same open task, so an edit made elsewhere never gets the wrong line ticked.
    pub fn complete_task(
        &self,
        path: &str,
        line: usize,
        text: &str,
        dating: Option<&Dating>,
    ) -> Result<(), String> {
        self.with(|s| {
            let note = s.store.read_note(path)?;
            if !crate::tasks::open_tasks(&note)
                .iter()
                .any(|t| t.line == line && t.text == text)
            {
                return Err(
                    "This task changed since the list was made. Refresh and try again.".into(),
                );
            }
            let mut out = String::with_capacity(note.len());
            for (i, l) in note.split_inclusive('\n').enumerate() {
                if i + 1 == line {
                    out.push_str(&l.replacen("[ ]", "[x]", 1));
                } else {
                    out.push_str(l);
                }
            }
            s.store
                .write_note(path, &dated(out, dating, Change::Edited))
        })
    }

    /// Set one frontmatter property of `path` (a board card moved to another column). Refused when
    /// the note's value is no longer `from`, so a change made elsewhere is never overwritten.
    /// The date of the last edit is left alone when it is the property that was set.
    pub fn set_property(
        &self,
        path: &str,
        key: &str,
        from: &str,
        to: &str,
        dating: Option<&Dating>,
    ) -> Result<(), String> {
        self.with(|s| {
            let note = s.store.read_note(path)?;
            let value = crate::props::properties(&note)
                .remove(key)
                .unwrap_or_default();
            if value != from {
                return Err(
                    "This note changed since the view was made. Refresh and try again.".into(),
                );
            }
            let changed = crate::props::set(&note, key, to)?;
            if changed == note {
                return Ok(());
            }
            let dating = dating.filter(|dating| !dating.names.is_updated(key));
            s.store
                .write_note(path, &dated(changed, dating, Change::Edited))
        })
    }

    /// Every tag with its note count.
    pub fn tags(&self) -> Result<Vec<(String, usize)>, String> {
        self.with(|s| Ok(s.index.tags().into_iter().collect()))
    }

    /// Notes with a tag or a tag under it, by path.
    pub fn tagged(&self, tag: &str) -> Result<Vec<String>, String> {
        self.with(|s| Ok(s.index.tagged(tag)))
    }

    /// Search note contents; see `search::search`. Uses the notes as of the last listing.
    pub fn search(&self, query: &str, names: &Names) -> Result<Vec<crate::search::Hit>, String> {
        self.with(|s| {
            let paths: Vec<String> = s.index.notes.keys().cloned().collect();
            Ok(crate::search::search(
                s.store.as_ref(),
                &paths,
                query,
                200,
                names,
            ))
        })
    }

    /// Notes that link to the note at `path`, by path. Uses the index as of the last listing.
    pub fn backlinks(&self, path: &str) -> Result<Vec<String>, String> {
        self.with(|s| {
            let name = s
                .index
                .notes
                .get(path)
                .map(|n| n.name.clone())
                .ok_or_else(|| format!("{path} is not in the index"))?;
            Ok(s.index.backlinks(&name))
        })
    }

    /// Create an empty note, but for its dates, at the vault root as `Untitled.md`, `Untitled 1.md`, ... (like
    /// Obsidian) and return its path. Never overwrites: the first name not in use wins.
    pub fn create(&self, dating: Option<&Dating>) -> Result<String, String> {
        self.with(|s| {
            let path = (0..)
                .map(|i| {
                    if i == 0 {
                        "Untitled.md".to_owned()
                    } else {
                        format!("Untitled {i}.md")
                    }
                })
                .find(|p| s.store.stat(p).is_err())
                .ok_or("no free name")?;
            s.store
                .write_note(&path, &dated(String::new(), dating, Change::New))?;
            Ok(path)
        })
    }

    /// The note of a calendar event: the one that has the event's `event` and `start` properties,
    /// or else a new one at the vault root. Never overwrites. Returns its path.
    #[cfg(desktop)]
    pub fn meeting_note(
        &self,
        meeting: &crate::meeting::Meeting,
        dating: Option<&Dating>,
    ) -> Result<String, String> {
        let note = meeting.note()?;
        let text = dated(note.text, dating, Change::New);
        self.with(|s| {
            // A second request finds the note of the first here, because each holds the vault.
            s.index.refresh(s.store.as_ref())?;
            let existing = s.index.notes.iter().find(|(_, n)| {
                n.properties.get("event") == Some(&note.event)
                    && n.properties.get("start") == Some(&note.start)
            });
            if let Some((path, _)) = existing {
                return Ok(path.clone());
            }
            for n in 1..1000 {
                let path = match n {
                    1 => format!("{}.md", note.name),
                    n => format!("{} {n}.md", note.name),
                };
                if s.store.create_note(&path, &text)? {
                    return Ok(path);
                }
            }
            Err("There are too many notes with this name.".into())
        })
    }

    /// An image in the vault, for gallery covers.
    pub fn image(&self, path: &str) -> Result<Vec<u8>, String> {
        self.with(|s| s.store.read_image(path))
    }

    /// Save a drawing or a moodboard picture as `{name}.{kind}` at the vault root. `kind` is `png`
    /// (a flattened drawing, or a picture), `psd` (a layered working file), or a picture's `jpg`,
    /// `jpeg`, `gif` or `webp`; each is checked by its file signature. The name is plain ASCII (letters, digits,
    /// space, `-`, `_`) because it travels in a request header. Never overwrites.
    /// shortcut: always the vault root; Obsidian's attachment-folder setting lives in `.obsidian`
    /// (FEATURES.md open question), so it is not read.
    pub fn save_drawing(&self, name: &str, kind: &str, bytes: &[u8]) -> Result<String, String> {
        let ok = !name.trim().is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'));
        let signed = match kind {
            "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "psd" => bytes.starts_with(b"8BPS"),
            "jpg" | "jpeg" => bytes.starts_with(b"\xFF\xD8\xFF"),
            "gif" => bytes.starts_with(b"GIF8"),
            "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
            _ => false,
        };
        if !ok || !signed {
            return Err("invalid drawing".into());
        }
        let path = format!("{}.{kind}", name.trim());
        self.with(|s| s.store.create_drawing(&path, bytes))?;
        Ok(path)
    }

    /// Every `.psd` in the vault, the last changed first.
    pub fn drawings(&self) -> Result<Vec<NoteEntry>, String> {
        let mut found = self.with(|s| s.store.list_drawings())?;
        found.sort_by_key(|d| std::cmp::Reverse(d.modified_ms));
        Ok(found)
    }

    pub fn drawing(&self, path: &str) -> Result<Vec<u8>, String> {
        self.with(|s| s.store.read_drawing(path))
    }

    pub fn drawing_stat(&self, path: &str) -> Result<NoteStat, String> {
        self.with(|s| s.store.drawing_stat(path))
    }

    pub fn replace_drawing(
        &self,
        path: &str,
        kind: &str,
        bytes: &[u8],
        opened: NoteStat,
    ) -> Result<NoteStat, String> {
        self.with(|s| s.store.replace_drawing(path, kind, bytes, opened))
    }

    /// Save a clipboard picture as `{prefix} {stamp}.png`, adding " 2", " 3" and so on when that
    /// name is taken. `stamp` is the front end's local time, `YYYY-MM-DD HHMMSS`.
    pub fn save_picture(&self, prefix: &str, stamp: &str, png: &[u8]) -> Result<String, String> {
        if !picture::is_stamp(stamp) {
            return Err(format!("{stamp} is not a date and time"));
        }
        for n in 1..10 {
            let name = match n {
                1 => format!("{prefix} {stamp}"),
                n => format!("{prefix} {stamp} {n}"),
            };
            let saved = self.save_drawing(&name, "png", png);
            // The message `vault::create_drawing` gives for a name in use.
            if saved != Err(format!("{name}.png already exists")) {
                return saved;
            }
        }
        Err("too many pictures with this name".into())
    }

    /// Every `.base` view file in the vault.
    pub fn bases(&self) -> Result<Vec<NoteEntry>, String> {
        self.with(|s| s.store.list_bases())
    }

    pub fn canvases(&self) -> Result<Vec<NoteEntry>, String> {
        self.with(|s| s.store.list_canvases())
    }

    /// Save a view as `{name}.base` at the vault root (an Obsidian Bases file). Never overwrites.
    pub fn save_base(&self, name: &str, text: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) {
            return Err("invalid view name".into());
        }
        let path = format!("{name}.base");
        self.with(|s| {
            if s.store.stat(&path).is_ok() {
                return Err(format!("{path} already exists"));
            }
            s.store.write_note(&path, text)?;
            Ok(path)
        })
    }

    /// The path of the daily note for `date` (`YYYY-MM-DD`, the front end's local date).
    /// shortcut: Obsidian's defaults (vault root, `YYYY-MM-DD.md`, no template) until the vault's
    /// daily-note settings are decided (FEATURES.md open question on reading `.obsidian`).
    pub fn daily(&self, date: &str) -> Result<String, String> {
        let b = date.as_bytes();
        let shape_ok = b.len() == 10
            && b.iter().enumerate().all(|(i, c)| {
                if i == 4 || i == 7 {
                    *c == b'-'
                } else {
                    c.is_ascii_digit()
                }
            });
        if !shape_ok {
            return Err(format!("{date} is not a YYYY-MM-DD date"));
        }
        // Not created here: the first save creates it, so opening a day leaves no empty notes.
        Ok(format!("{date}.md"))
    }

    /// Add one line to the end of the daily note for `date`, creating the note if missing.
    /// Line breaks in `line` become spaces, so it stays one line. Returns the note's path.
    pub fn append_daily(
        &self,
        date: &str,
        line: &str,
        dating: Option<&Dating>,
    ) -> Result<String, String> {
        let path = self.daily(date)?;
        let line = line.replace(['\r', '\n'], " ");
        self.with(|s| {
            // Only a missing note starts empty; any other read error stops, so nothing is overwritten.
            let (mut text, change) = if s.store.stat(&path).is_ok() {
                (s.store.read_note(&path)?, Change::Edited)
            } else {
                (String::new(), Change::New)
            };
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(line.trim_end());
            text.push('\n');
            s.store.write_note(&path, &dated(text, dating, change))?;
            Ok(path.clone())
        })
    }

    /// Add `text` to `inbox/{date} capture.md`, creating the folder and note if missing. An
    /// existing note keeps its bytes and gets a blank line first, in its own line endings.
    /// Returns the note's path.
    pub fn capture_note(
        &self,
        date: &str,
        text: &str,
        dating: Option<&Dating>,
    ) -> Result<String, String> {
        self.daily(date)?; // Only for its date check.
        let added = text.trim_end().replace("\r\n", "\n");
        if added.is_empty() {
            return Err("nothing to capture".into());
        }
        self.with(|s| {
            let folder = s.store.ensure_folder("inbox")?;
            let path = format!("{folder}/{date} capture.md");
            let (mut note, change) = if s.store.stat(&path).is_ok() {
                (s.store.read_note(&path)?, Change::Edited)
            } else {
                (String::new(), Change::New)
            };
            let eol = if note.contains("\r\n") { "\r\n" } else { "\n" };
            if !note.is_empty() {
                if !note.ends_with('\n') {
                    note.push_str(eol);
                }
                note.push_str(eol);
            }
            note.push_str(&added.replace('\n', eol));
            note.push_str(eol);
            s.store.write_note(&path, &dated(note, dating, change))?;
            Ok(path)
        })
    }

    /// The open vault's folder, for work that must not hold the vault while it runs.
    pub fn root(&self) -> Result<PathBuf, String> {
        self.with(|s| Ok(s.root.clone()))
    }

    /// Run `work` while nothing else in FoxNotes reads or writes notes: typing is saved before or
    /// after it, never in between.
    pub fn hold<T>(&self, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let _vault = self.0.lock().map_err(|e| e.to_string())?;
        work()
    }

    /// Read the notes that changed, so that the next listing has little left to do.
    pub fn catch_up(&self) {
        let _ = self.with(|s| s.index.refresh(s.store.as_ref()));
    }

    fn with<T>(&self, f: impl FnOnce(&mut Session) -> Result<T, String>) -> Result<T, String> {
        let mut guard = self.0.lock().map_err(|e| e.to_string())?;
        f(guard.as_mut().ok_or("no vault is open")?)
    }
}

/// What a note's dates get, or nothing when they are off or that can't be read.
fn dating(app: &tauri::AppHandle) -> Option<Dating> {
    record_dates(app.clone())
        .is_ok_and(|on| on)
        .then(|| Dating {
            now: dates::now(),
            names: names(app),
        })
}

/// The chosen names of the two dates. The usual ones when none are, or when the settings file was
/// changed into something that can't be used.
fn names(app: &tauri::AppHandle) -> Names {
    let saved = app.store(SETTINGS).ok().and_then(|s| s.get(DATE_NAMES));
    let name = |which: &str| Some(saved.as_ref()?.get(which)?.as_str()?.to_owned());
    let [created, updated] = ["created", "updated"].map(|which| name(which).unwrap_or_default());
    Names::new(&created, &updated).unwrap_or_default()
}

/// Whether FoxNotes writes `created` and `updated` in notes ("Record dates in notes").
#[tauri::command]
pub fn record_dates(app: tauri::AppHandle) -> Result<bool, String> {
    let store = app.store(SETTINGS).map_err(|e| e.to_string())?;
    Ok(store.get(RECORD_DATES) != Some(false.into()))
}

#[tauri::command]
pub fn set_record_dates(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    let store = app.store(SETTINGS).map_err(|e| e.to_string())?;
    store.set(RECORD_DATES, on);
    store.save().map_err(|e| e.to_string())
}

/// The names of the two dates, as FoxNotes adds and knows them.
#[tauri::command]
pub fn date_names(app: tauri::AppHandle) -> Names {
    names(&app)
}

/// Change the name of one date; an empty one is the usual one. Refused, with the reason, when it
/// can't be used, and then the old name stays.
#[tauri::command]
pub fn set_date_name(app: tauri::AppHandle, which: Which, name: String) -> Result<Names, String> {
    let old = names(&app);
    let names = match which {
        Which::Created => Names::new(&name, old.updated()),
        Which::Updated => Names::new(old.created(), &name),
    }?;
    let store = app.store(SETTINGS).map_err(|e| e.to_string())?;
    let value = serde_json::json!({ "created": names.created(), "updated": names.updated() });
    store.set(DATE_NAMES, value);
    store.save().map_err(|e| e.to_string())?;
    Ok(names)
}

/// Held while old notes are read or changed for their dates, so that happens one at a time.
#[derive(Default)]
pub struct OldDates(Mutex<()>);

/// Run `work` with the folder of the open vault, which must still be the one at `vault`, and the
/// folder for the record. It reads or writes every note, so never on the main thread.
async fn with_old_dates<T: Send + 'static>(
    app: tauri::AppHandle,
    vault: String,
    work: impl FnOnce(&tauri::AppHandle, &Path, &Path) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let old_dates = app.state::<OldDates>();
        let _running = old_dates
            .0
            .try_lock()
            .map_err(|_| "FoxNotes is still busy with the dates.")?;
        let root = app.state::<OpenVault>().root()?;
        if root != Path::new(&vault) {
            return Err("Another vault is open now.".into());
        }
        let data = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
        work(&app, &root, &data)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Count what "Add dates to old notes" would do. Changes nothing.
#[tauri::command]
pub async fn preview_old_dates(
    app: tauri::AppHandle,
    vault: String,
) -> Result<old_dates::Preview, String> {
    with_old_dates(app, vault, |app, root, _| {
        old_dates::preview(root, &names(app))
    })
    .await
}

/// Give old notes their missing dates from their files.
#[tauri::command]
pub async fn add_old_dates(
    app: tauri::AppHandle,
    vault: String,
) -> Result<old_dates::Added, String> {
    with_old_dates(app, vault, |app, root, data| {
        old_dates::add(&app.state::<OpenVault>(), root, &names(app), data)
    })
    .await
}

/// Take the added dates out of the notes that didn't change since.
#[tauri::command]
pub async fn undo_old_dates(
    app: tauri::AppHandle,
    vault: String,
) -> Result<old_dates::Removed, String> {
    with_old_dates(app, vault, |app, root, data| {
        old_dates::undo(&app.state::<OpenVault>(), root, data)
    })
    .await
}

/// How many notes of the vault `undo_old_dates` can take the added dates out of, if any.
#[tauri::command]
pub async fn old_dates_added(
    app: tauri::AppHandle,
    vault: String,
) -> Result<Option<usize>, String> {
    let data = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || old_dates::added(Path::new(&vault), &data))
        .await
        .map_err(|e| e.to_string())
}

/// One of the two dates of a note.
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    Created,
    Updated,
}

/// A note's frontmatter properties as display text.
pub type Properties = std::collections::BTreeMap<String, String>;

#[tauri::command]
pub fn open_vault(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    path: String,
) -> Result<Vec<NoteEntry>, String> {
    let cache_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let notes = state.open(Path::new(&path), &cache_dir)?;
    // Desktop: tell the front end which notes changed outside FoxNotes; it then calls list_notes.
    // Android has no watcher and re-checks on resume instead.
    #[cfg(desktop)]
    {
        use tauri::Emitter;
        let emitter = app.clone();
        let watcher = crate::watcher::watch_vault(&path, move |paths| {
            let _ = emitter.emit("notes-changed", paths);
        })?;
        *app.state::<Watching>()
            .0
            .lock()
            .map_err(|e| e.to_string())? = Some(watcher);
    }
    // Remembering the vault is a convenience; failing to save it must not fail the open.
    if let Ok(store) = app.store(SETTINGS) {
        store.set(LAST_VAULT, path);
    }
    Ok(notes)
}

/// The vault opened last time, if any, so the app can reopen it at start.
#[tauri::command]
pub fn last_vault(app: tauri::AppHandle) -> Option<String> {
    let value = app.store(SETTINGS).ok()?.get(LAST_VAULT)?;
    value.as_str().map(str::to_owned)
}

#[tauri::command]
pub fn list_notes(state: State<OpenVault>) -> Result<Vec<NoteEntry>, String> {
    state.list()
}

#[tauri::command]
pub fn read_note(state: State<OpenVault>, path: String) -> Result<String, String> {
    state.read(&path)
}

#[tauri::command]
pub fn note_dates(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    path: String,
) -> Result<NoteDates, String> {
    state.note_dates(&path, &names(&app))
}

/// The dates the note list is sorted by; see `OpenVault::note_order`. Not on the main thread.
#[tauri::command]
pub async fn note_order(
    app: tauri::AppHandle,
    order: Order,
) -> Result<Vec<(String, Option<String>)>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<OpenVault>().note_order(order, &names(&app))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn delete_note(state: State<OpenVault>, path: String) -> Result<String, String> {
    state.delete(&path)
}

#[tauri::command]
pub fn open_tasks(state: State<OpenVault>) -> Result<Vec<(String, crate::tasks::Task)>, String> {
    state.open_tasks()
}

#[tauri::command]
pub fn link_graph(state: State<OpenVault>) -> Result<Vec<(String, String)>, String> {
    state.graph()
}

#[tauri::command]
pub fn note_properties(state: State<OpenVault>) -> Result<Vec<(String, Properties)>, String> {
    state.properties()
}

#[tauri::command]
pub fn set_property(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    path: String,
    key: String,
    from: String,
    to: String,
) -> Result<(), String> {
    state.set_property(&path, &key, &from, &to, dating(&app).as_ref())
}

#[tauri::command]
pub fn complete_task(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    path: String,
    line: usize,
    text: String,
) -> Result<(), String> {
    state.complete_task(&path, line, &text, dating(&app).as_ref())
}

#[tauri::command]
pub fn list_tags(state: State<OpenVault>) -> Result<Vec<(String, usize)>, String> {
    state.tags()
}

#[tauri::command]
pub fn tagged_notes(state: State<OpenVault>, tag: String) -> Result<Vec<String>, String> {
    state.tagged(&tag)
}

#[tauri::command]
pub fn rename_preview(
    state: State<OpenVault>,
    path: String,
) -> Result<Vec<(String, usize)>, String> {
    state.rename_preview(&path)
}

#[tauri::command]
pub fn undo_rename(
    state: State<OpenVault>,
    path: String,
    from: String,
    originals: Vec<(String, String)>,
) -> Result<(), String> {
    state.undo_rename(&path, &from, &originals)
}

#[tauri::command]
pub fn rename_note(state: State<OpenVault>, path: String, name: String) -> Result<Renamed, String> {
    state.rename(&path, &name)
}

#[tauri::command]
pub fn search_notes(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    query: String,
) -> Result<Vec<crate::search::Hit>, String> {
    state.search(&query, &names(&app))
}

#[tauri::command]
pub fn backlinks(state: State<OpenVault>, path: String) -> Result<Vec<String>, String> {
    state.backlinks(&path)
}

#[tauri::command]
pub fn create_note(app: tauri::AppHandle, state: State<OpenVault>) -> Result<String, String> {
    state.create(dating(&app).as_ref())
}

/// Raw bytes, not JSON, so images cross IPC cheaply (TECH.md).
#[tauri::command]
pub fn read_image(state: State<OpenVault>, path: String) -> Result<tauri::ipc::Response, String> {
    state.image(&path).map(tauri::ipc::Response::new)
}

/// The file arrives as the raw request body (no JSON); its name and kind (`png` / `psd`) in the
/// `x-name` and `x-kind` headers.
#[tauri::command]
pub fn save_drawing(
    state: State<OpenVault>,
    request: tauri::ipc::Request,
) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the image bytes".into());
    };
    let name = request
        .headers()
        .get("x-name")
        .and_then(|v| v.to_str().ok())
        .ok_or("missing name")?;
    let kind = request
        .headers()
        .get("x-kind")
        .and_then(|v| v.to_str().ok())
        .ok_or("missing kind")?;
    state.save_drawing(name, kind, bytes)
}

#[tauri::command]
pub fn list_drawings(state: State<OpenVault>) -> Result<Vec<NoteEntry>, String> {
    state.drawings()
}

/// Raw bytes, like `read_image`.
#[tauri::command]
pub fn read_drawing(state: State<OpenVault>, path: String) -> Result<tauri::ipc::Response, String> {
    state.drawing(&path).map(tauri::ipc::Response::new)
}

/// A PSD's size and time, which `replace_drawing` wants back.
#[tauri::command]
pub fn drawing_stat(state: State<OpenVault>, path: String) -> Result<NoteStat, String> {
    state.drawing_stat(&path)
}

/// The file as the raw request body. Headers: `x-path` (the PSD's path, percent-encoded because it
/// can hold any letter), `x-kind` (`psd` or `png`), and `x-size` and `x-modified` from
/// `drawing_stat` or the last `replace_drawing`.
#[tauri::command]
pub fn replace_drawing(
    state: State<OpenVault>,
    request: tauri::ipc::Request,
) -> Result<NoteStat, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the image bytes".into());
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .ok_or(format!("missing {name}"))
    };
    let number = |name: &str| header(name)?.parse::<u64>().map_err(|e| e.to_string());
    let opened = NoteStat {
        size: number("x-size")?,
        modified_ms: number("x-modified")?,
    };
    let path = crate::safe::decode(header("x-path")?);
    state.replace_drawing(&path, header("x-kind")?, bytes, opened)
}

#[tauri::command]
pub fn list_bases(state: State<OpenVault>) -> Result<Vec<NoteEntry>, String> {
    state.bases()
}

#[tauri::command]
pub fn list_canvases(state: State<OpenVault>) -> Result<Vec<NoteEntry>, String> {
    state.canvases()
}

#[tauri::command]
pub fn save_base(state: State<OpenVault>, name: String, text: String) -> Result<String, String> {
    state.save_base(&name, &text)
}

#[tauri::command]
pub fn daily_note(state: State<OpenVault>, date: String) -> Result<String, String> {
    state.daily(&date)
}

#[tauri::command]
pub fn append_daily(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    date: String,
    line: String,
) -> Result<String, String> {
    state.append_daily(&date, &line, dating(&app).as_ref())
}

#[tauri::command]
pub fn capture_note(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    date: String,
    text: String,
) -> Result<String, String> {
    state.capture_note(&date, &text, dating(&app).as_ref())
}

#[tauri::command]
pub fn capture_shortcut(state: State<CaptureShortcut>) -> bool {
    state.0.load(Ordering::Relaxed)
}

/// The page the web clipper sent, once; nothing when none is waiting.
#[cfg(desktop)]
#[tauri::command]
pub fn take_clip(state: State<crate::clip::PendingClip>) -> Option<crate::clip::Clip> {
    state.take()
}

/// Whether `foxnotes://` links open this copy of FoxNotes.
#[cfg(desktop)]
#[tauri::command]
pub fn clip_link_on(app: tauri::AppHandle) -> Result<bool, String> {
    // A half-written registration reads as an error; "Turn on" writes it again.
    Ok(deep_link(&app)?
        .is_registered(crate::clip::SCHEME)
        .unwrap_or(false))
}

/// Make `foxnotes://` links open this copy of FoxNotes. Called only by the Turn on button.
#[cfg(desktop)]
#[tauri::command]
pub fn turn_on_clip_link(app: tauri::AppHandle) -> Result<(), String> {
    deep_link(&app)?
        .register(crate::clip::SCHEME)
        .map_err(|e| e.to_string())
}

/// Missing when the plugin failed at start (lib.rs, `listen_for_clips`).
#[cfg(desktop)]
fn deep_link(
    app: &tauri::AppHandle,
) -> Result<State<'_, tauri_plugin_deep_link::DeepLink<tauri::Wry>>, String> {
    app.try_state()
        .ok_or_else(|| "links are not available".to_string())
}

/// The clipboard's text, empty when it holds none. Called only by the Paste clipboard button.
#[tauri::command]
pub async fn read_clipboard(app: tauri::AppHandle) -> Result<String, String> {
    // Reading can wait on the program that owns the clipboard, so never on the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        text_or_empty(app.clipboard().read_text().map_err(|e| e.to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "The clipboard holds no text" is not an error. The plugin passes on only the message, so
/// that is what tells the cases apart: Windows first, then Android's two.
fn text_or_empty(read: Result<String, String>) -> Result<String, String> {
    const NO_TEXT: [&str; 3] = [
        "not available in the requested format",
        "Clipboard is empty",
        "Clipboard content reader not implemented",
    ];
    match read {
        Err(e) if NO_TEXT.iter().any(|m| e.contains(m)) => Ok(String::new()),
        other => other,
    }
}

/// Save the clipboard's picture into the vault; returns its path, or nothing when the clipboard
/// holds no picture. Called only by the Paste clipboard button.
#[tauri::command]
pub async fn paste_picture(app: tauri::AppHandle, stamp: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let image = picture_or_none(app.clipboard().read_image().map_err(|e| e.to_string()))?;
        save_image(&app, "Pasted image", &stamp, image)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Let the user take a snip and save it into the vault; returns its path, or nothing when they
/// cancelled.
#[cfg(windows)]
#[tauri::command]
pub async fn take_screenshot(
    app: tauri::AppHandle,
    stamp: String,
) -> Result<Option<String>, String> {
    if !picture::is_stamp(&stamp) {
        return Err(format!("{stamp} is not a date and time"));
    }
    // This waits for the user, so never on the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let window = app
            .get_webview_window("main")
            .ok_or("the window is missing")?;
        let image = crate::snip::take(&window, || {
            picture_or_none(app.clipboard().read_image().map_err(|e| e.to_string()))
        })?;
        save_image(&app, "Screenshot", &stamp, image)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn save_image(
    app: &tauri::AppHandle,
    prefix: &str,
    stamp: &str,
    image: Option<Image>,
) -> Result<Option<String>, String> {
    let Some(image) = image else {
        return Ok(None);
    };
    let png = picture::encode_png(image.rgba(), image.width(), image.height())?;
    app.state::<OpenVault>()
        .save_picture(prefix, stamp, &png)
        .map(Some)
}

/// "The clipboard holds no picture" is not an error, told apart by its message as in
/// `text_or_empty`: Windows first, then Android, where the plugin can't read pictures.
fn picture_or_none<T>(read: Result<T, String>) -> Result<Option<T>, String> {
    const NO_PICTURE: [&str; 2] = [
        "not available in the requested format",
        "Unsupported on this platform",
    ];
    match read {
        Err(e) if NO_PICTURE.iter().any(|m| e.contains(m)) => Ok(None),
        other => other.map(Some),
    }
}

/// Every visible folder in the vault, for the export window.
#[tauri::command]
pub fn list_folders(state: State<OpenVault>) -> Result<Vec<String>, String> {
    crate::vault::list_folders(&state.root()?)
}

/// Ask where to save, then write a zip of the vault, or of `folder` when it isn't empty, with the
/// notes as they are (`markdown`) or as web pages (`html`). Returns
/// nothing when the save dialog is cancelled. The front end never supplies the zip's path.
#[cfg(desktop)]
#[tauri::command]
pub async fn export_zip(
    app: tauri::AppHandle,
    folder: String,
    format: crate::export::Format,
) -> Result<Option<crate::export::Exported>, String> {
    use crate::export;
    use tauri_plugin_dialog::DialogExt;

    // This waits for the user and then reads the whole vault, so never on the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let transfer = app.state::<export::Transfer>();
        let _running = transfer.start()?;
        let root = app.state::<OpenVault>().root()?;
        if !folder.is_empty() {
            crate::vault::resolve_folder(&root, &folder)?;
        }
        let window = app
            .get_webview_window("main")
            .ok_or("the window is missing")?;
        let picked = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Export")
            .set_file_name(export::suggested_name(&root, &folder, format))
            .add_filter("Zip", &["zip"])
            .blocking_save_file();
        let Some(picked) = picked else {
            return Ok(None);
        };
        let target = picked.into_path().map_err(|e| e.to_string())?;
        export::write_zip(&root, &folder, format, &target).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ask where to save, then print the note at `path` as a PDF. Returns nothing when the save
/// dialog is cancelled. The front end never supplies the PDF's path.
#[cfg(windows)]
#[tauri::command]
pub async fn export_pdf(
    app: tauri::AppHandle,
    path: String,
) -> Result<Option<crate::pdf::Saved>, String> {
    use crate::pdf;
    use tauri_plugin_dialog::DialogExt;

    // This waits for the user and then for the print window, so never on the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let transfer = app.state::<crate::export::Transfer>();
        let _running = transfer.start()?;
        let root = app.state::<OpenVault>().root()?;
        // A note that can't be read says so before the user picks a place.
        crate::vault::read_note(&root, &path)?;
        let window = app
            .get_webview_window("main")
            .ok_or("the window is missing")?;
        let picked = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Export")
            .set_file_name(pdf::suggested_name(&path))
            .add_filter("PDF", &["pdf"])
            .blocking_save_file();
        let Some(picked) = picked else {
            return Ok(None);
        };
        let target = picked.into_path().map_err(|e| e.to_string())?;
        pdf::export(&app, &root, &path, &target).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ask for a folder and copy it into the vault as a new folder. Returns nothing when the dialog
/// is cancelled.
#[cfg(desktop)]
#[tauri::command]
pub async fn import_folder(
    app: tauri::AppHandle,
) -> Result<Option<crate::import::Imported>, String> {
    import(app, |dialog, vault| {
        let picked = dialog.set_title("Import a folder").blocking_pick_folder();
        let Some(source) = picked else {
            return Ok(None);
        };
        let source = source.into_path().map_err(|e| e.to_string())?;
        crate::import::import_folder(vault, &source).map(Some)
    })
    .await
}

/// Ask for text files and save them as notes in the inbox. Returns nothing when the dialog is
/// cancelled.
#[cfg(desktop)]
#[tauri::command]
pub async fn import_texts(
    app: tauri::AppHandle,
) -> Result<Option<crate::import::Imported>, String> {
    let settings = app.clone();
    import(app, move |dialog, vault| {
        let picked = dialog
            .set_title("Import text files")
            .add_filter("Text files", &["txt"])
            .blocking_pick_files();
        let Some(files) = picked else {
            return Ok(None);
        };
        let files = files
            .into_iter()
            .map(|file| file.into_path().map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        crate::import::import_texts(vault, &files, dating(&settings).as_ref()).map(Some)
    })
    .await
}

/// Ask for the zip of a Notion export and unpack it into a new folder. Returns nothing when the
/// dialog is cancelled.
#[cfg(desktop)]
#[tauri::command]
pub async fn import_notion(
    app: tauri::AppHandle,
) -> Result<Option<crate::import::Imported>, String> {
    import(app, |dialog, vault| {
        let picked = dialog
            .set_title("Import a Notion export")
            .add_filter("Zip", &["zip"])
            .blocking_pick_file();
        let Some(zip) = picked else {
            return Ok(None);
        };
        let zip = zip.into_path().map_err(|e| e.to_string())?;
        crate::notion::import_notion(vault, &zip).map(Some)
    })
    .await
}

/// Run `work` with a dialog over the main window and the open vault's folder. It waits for the
/// user and copies files, so it never runs on the main thread or holds the vault. The front end
/// lists the notes again afterwards, which brings the index up to date.
#[cfg(desktop)]
async fn import<T: Send + 'static>(
    app: tauri::AppHandle,
    work: impl FnOnce(tauri_plugin_dialog::FileDialogBuilder<tauri::Wry>, &Path) -> Result<T, String>
    + Send
    + 'static,
) -> Result<T, String> {
    use tauri_plugin_dialog::DialogExt;

    tauri::async_runtime::spawn_blocking(move || {
        let transfer = app.state::<crate::export::Transfer>();
        let _running = transfer.start()?;
        let root = app.state::<OpenVault>().root()?;
        let window = app
            .get_webview_window("main")
            .ok_or("the window is missing")?;
        work(app.dialog().file().set_parent(&window), &root)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The paths of the added calendar files.
#[cfg(desktop)]
fn calendar_paths(app: &tauri::AppHandle) -> Result<Vec<String>, String> {
    let store = app.store(SETTINGS).map_err(|e| e.to_string())?;
    let saved = store.get(CALENDAR_FILES);
    Ok(saved
        .and_then(|list| serde_json::from_value(list).ok())
        .unwrap_or_default())
}

#[cfg(desktop)]
fn change_calendar_paths(
    app: &tauri::AppHandle,
    change: impl FnOnce(&mut Vec<String>),
) -> Result<(), String> {
    let list = app.state::<CalendarList>();
    let _changing = list.changing.lock().map_err(|e| e.to_string())?;
    let mut paths = calendar_paths(app)?;
    change(&mut paths);
    let store = app.store(SETTINGS).map_err(|e| e.to_string())?;
    store.set(CALENDAR_FILES, paths);
    store.save().map_err(|e| e.to_string())
}

/// Run `work` off the main thread: it reads files or waits for the user. The vault stays free.
#[cfg(desktop)]
async fn with_calendars<T: Send + 'static>(
    app: tauri::AppHandle,
    work: impl FnOnce(&tauri::AppHandle, &crate::calendars::Calendars) -> Result<T, String>
    + Send
    + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || work(&app, &app.state::<CalendarList>().files))
        .await
        .map_err(|e| e.to_string())?
}

/// Ask for a calendar file and add it to the list. Returns false when the dialog is cancelled.
/// The file is only read, never copied or changed.
#[cfg(desktop)]
#[tauri::command]
pub async fn add_calendar_file(app: tauri::AppHandle) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;

    with_calendars(app, |app, files| {
        let window = app
            .get_webview_window("main")
            .ok_or("the window is missing")?;
        let picked = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Add a calendar file")
            .add_filter("Calendar files", &["ics"])
            .blocking_pick_file();
        let Some(picked) = picked else {
            return Ok(false);
        };
        let path = picked.into_path().map_err(|e| e.to_string())?;
        let path = path.to_str().ok_or("This file's name can't be used.")?;
        files.load(path)?;
        change_calendar_paths(app, |paths| {
            crate::calendars::add(paths, path.to_owned());
        })?;
        Ok(true)
    })
    .await
}

/// The added calendar files, each with what is wrong with it, if anything.
#[cfg(desktop)]
#[tauri::command]
pub async fn calendar_files(
    app: tauri::AppHandle,
) -> Result<Vec<crate::calendars::CalendarFile>, String> {
    with_calendars(app, |app, files| Ok(files.files(&calendar_paths(app)?))).await
}

/// Take a calendar file off the list. The file itself stays.
#[cfg(desktop)]
#[tauri::command]
pub async fn remove_calendar_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    with_calendars(app, move |app, files| {
        change_calendar_paths(app, |paths| paths.retain(|p| *p != path))?;
        files.forget(&path);
        Ok(())
    })
    .await
}

/// The events of all added files on the days `from` to `to` (`YYYY-MM-DD`, both included).
#[cfg(desktop)]
#[tauri::command]
pub async fn calendar_events(
    app: tauri::AppHandle,
    from: String,
    to: String,
) -> Result<crate::ics::Found, String> {
    with_calendars(app, move |app, files| {
        files.events(&calendar_paths(app)?, &from, &to, rrule::Tz::LOCAL)
    })
    .await
}

/// Create the note of a calendar event, or find the one it has. Returns its path.
#[cfg(desktop)]
#[tauri::command]
pub fn meeting_note(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    event: crate::meeting::Meeting,
) -> Result<String, String> {
    state.meeting_note(&event, dating(&app).as_ref())
}

/// Write a file exactly as it is given: a deleted note brought back, or a moodboard. Typed text
/// goes through `save_note`.
#[tauri::command]
pub fn write_note(state: State<OpenVault>, path: String, content: String) -> Result<(), String> {
    state.write(&path, &content)
}

/// Save typed text; see `OpenVault::save`. `date` is what its dates are for, or nothing when they
/// must stay as they are.
#[tauri::command]
pub fn save_note(
    app: tauri::AppHandle,
    state: State<OpenVault>,
    path: String,
    text: String,
    date: Option<Change>,
) -> Result<String, String> {
    state.save(&path, text, date, dating(&app).as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn daily_note_path_is_checked_and_never_overwrites() {
        let base = std::env::temp_dir().join(format!("foxnotes-test-{}-daily", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();
        assert_eq!(open.daily("2026-12-18").unwrap(), "2026-12-18.md");
        assert_eq!(
            open.save_base("Books", "views: []\n").unwrap(),
            "Books.base"
        );
        assert!(open.save_base("Books", "x").is_err(), "never overwrites");
        fs::write(vault.join("b.md"), "---\nstatus: draft\n---\n").unwrap();
        assert!(
            open.set_property("b.md", "status", "done", "x", None)
                .is_err(),
            "stale value"
        );
        open.set_property("b.md", "status", "draft", "done", None)
            .unwrap();
        assert_eq!(
            fs::read_to_string(vault.join("b.md")).unwrap(),
            "---\nstatus: done\n---\n"
        );
        let png = b"\x89PNG\r\n\x1a\nrest";
        assert_eq!(
            open.save_drawing("Drawing 1", "png", png).unwrap(),
            "Drawing 1.png"
        );
        assert!(
            open.save_drawing("Drawing 1", "png", png).is_err(),
            "never overwrites"
        );
        assert!(open.save_drawing("../x", "png", png).is_err());
        assert!(open.save_drawing("x", "png", b"not png").is_err());
        assert_eq!(
            open.save_drawing("Drawing 1", "psd", b"8BPSrest").unwrap(),
            "Drawing 1.psd"
        );
        assert!(
            open.save_drawing("x", "psd", png).is_err()
                && open.save_drawing("x", "md", png).is_err()
        );
        assert!(
            open.save_drawing("photo", "jpg", b"\xFF\xD8\xFFrest")
                .is_ok()
        );
        assert!(
            open.save_drawing("anim", "webp", b"RIFF\0\0\0\0WEBPrest")
                .is_ok()
        );
        assert!(open.save_drawing("fake", "gif", png).is_err());
        fs::write(vault.join("Old.psd"), "8BPS").unwrap();
        fs::File::options()
            .write(true)
            .open(vault.join("Old.psd"))
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(9))
            .unwrap();
        let drawings = open.drawings().unwrap();
        assert_eq!(
            drawings.iter().map(|d| &d.path).collect::<Vec<_>>(),
            ["Drawing 1.psd", "Old.psd"],
            "the newest first"
        );
        fs::write(vault.join("c.md"), "[[B]] [[b]] [[c]] [[missing]]").unwrap();
        assert_eq!(
            open.graph().unwrap(),
            [("c.md".to_string(), "b.md".to_string())]
        );
        open.write("Board.canvas", "{\"nodes\":[],\"edges\":[]}")
            .unwrap();
        assert_eq!(
            open.read("Board.canvas").unwrap(),
            "{\"nodes\":[],\"edges\":[]}"
        );
        assert_eq!(open.canvases().unwrap()[0].path, "Board.canvas");
        let bases: Vec<_> = open.bases().unwrap().into_iter().map(|b| b.path).collect();
        assert_eq!(bases, ["Books.base"]);
        assert!(open.save_base("../x", "x").is_err() && open.save_base(".hidden", "x").is_err());
        assert_eq!(
            fs::read_to_string(vault.join("Books.base")).unwrap(),
            "views: []\n"
        );
        assert!(
            !vault.join("2026-12-18.md").exists(),
            "created on first save, not on open"
        );
        fs::write(vault.join("2026-12-18.md"), "today's text").unwrap();
        assert_eq!(open.daily("2026-12-18").unwrap(), "2026-12-18.md");
        assert_eq!(
            fs::read_to_string(vault.join("2026-12-18.md")).unwrap(),
            "today's text"
        );
        open.append_daily("2026-12-19", "- 09:00 first", None)
            .unwrap();
        open.append_daily("2026-12-19", "- 09:05 two\nlines", None)
            .unwrap();
        assert_eq!(
            fs::read_to_string(vault.join("2026-12-19.md")).unwrap(),
            "- 09:00 first\n- 09:05 two lines\n"
        );
        fs::write(vault.join("2026-12-20.md"), "no newline").unwrap();
        open.append_daily("2026-12-20", "- 10:00 x", None).unwrap();
        assert_eq!(
            fs::read_to_string(vault.join("2026-12-20.md")).unwrap(),
            "no newline\n- 10:00 x\n"
        );
        assert!(open.append_daily("../x", "no", None).is_err());
        for bad in ["2026-1-18", "../x/2026-1", "2026/12/18", "abcd-ef-gh"] {
            assert!(open.daily(bad).is_err(), "{bad}");
        }
        let _ = fs::remove_dir_all(&base);
    }

    /// A vault in the temp folder with `files` in it, and its place, to delete at the end.
    fn vault_with(name: &str, files: &[(&str, &str)]) -> (OpenVault, PathBuf) {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        for (path, text) in files {
            fs::write(vault.join(path), text).unwrap();
        }
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();
        (open, base)
    }

    #[test]
    fn note_dates_reads_a_note_of_the_vault() {
        let note = "---\ncreated: 2020-01-02T03:04:05\n---\ntext";
        let (open, base) = vault_with("note-dates", &[("a.md", note)]);
        let found = open.note_dates("a.md", &Names::default()).unwrap();
        assert_eq!(found.created.unwrap().at, "2020-01-02T03:04:05");
        assert!(found.edited.unwrap().about.is_some());
        fs::create_dir_all(base.join("vault/.obsidian")).unwrap();
        fs::write(base.join("vault/.obsidian/a.md"), "x").unwrap();
        fs::write(base.join("out.md"), "x").unwrap();
        for bad in ["Missing.md", "../out.md", ".obsidian/a.md"] {
            assert!(open.note_dates(bad, &Names::default()).is_err(), "{bad}");
        }
        assert_eq!(fs::read_to_string(base.join("vault/a.md")).unwrap(), note);
        let _ = fs::remove_dir_all(&base);
    }

    /// Give a file of the vault these creation and change times, in seconds since 1970.
    fn set_times(path: &Path, made: u64, modified: u64) {
        let time = |secs| UNIX_EPOCH + Duration::from_secs(secs);
        let file = fs::File::options().write(true).open(path).unwrap();
        let times = fs::FileTimes::new().set_modified(time(modified));
        #[cfg(windows)]
        let times = std::os::windows::fs::FileTimesExt::set_created(times, time(made));
        #[cfg(not(windows))]
        let _ = made;
        file.set_times(times).unwrap();
    }

    /// 2024-03-10 12:00:00 UTC.
    const THEN: u64 = 1_710_072_000;
    const DAY_LONG: u64 = 86_400;

    #[test]
    fn the_note_list_has_the_dates_the_line_under_the_title_shows() {
        let keys = [
            "created",
            "Created",
            "\"created\"",
            "'Date Created'",
            "creation date",
            "updated",
            "Modified",
            "last modified",
            "edited",
            "Made on",
            "Changed on",
            "other",
        ];
        let values = [
            " 2020-01-02T03:04:05",
            " 2020-01-02 03:04",
            " 2024-03-10",
            " 2030-05-06",
            "\t2025-01-01T00:00:00  ",
            " \"2020-01-02\"",
            " '2020-01-02T03:04:05'",
            " [2020-01-02]",
            "\n  - 2020-01-02",
            " 2020-1-2",
            " soon",
            "",
        ];
        let mut tops = Vec::new();
        for (i, key) in keys.iter().enumerate() {
            for (j, value) in values.iter().enumerate() {
                let line = format!("{key}:{value}\n");
                let other = keys[(i + 5) % keys.len()];
                let second = format!("{other}: {}\n", values[(j + 2) % 5].trim());
                tops.push(format!("---\n{line}---\ntext"));
                tops.push(format!("---\n{line}{second}---\n"));
            }
            // The same name twice, also in another letter case.
            let upper = key.to_uppercase();
            tops.push(format!(
                "---\n{key}: 2020-01-02\n{upper}: 2021-01-02\n---\n"
            ));
        }
        let date = "created: 2020-01-02\nupdated: 2021-01-02\n";
        for unclear in [
            format!("---\n{date}"),
            format!("--- x\n{date}---\n"),
            format!("----\n{date}---\n"),
            format!("---\n{date}just words\n---\n"),
            format!("---\n  - a\n{date}---\n"),
            "---\ncreated:2020-01-02\nupdated:2021-01-02\n---\n".to_owned(),
            "---\n# a heading\n---\n".to_owned(),
            format!("\n---\n{date}---\n"),
            format!("---\n# c\n{date}\n---\n"),
            format!("---\n{date}---"),
            date.to_owned(),
            String::new(),
        ] {
            tops.push(unclear);
        }
        let times = [
            (THEN, THEN),
            (THEN - 40 * DAY_LONG, THEN),
            // A copy: made after it was last changed.
            (THEN + DAY_LONG, THEN),
            (THEN, THEN - 3000 * DAY_LONG),
        ];
        let files: Vec<(String, String)> = tops
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let text = match i % 4 {
                    0 => text.clone(),
                    1 => format!("\u{feff}{text}"),
                    2 => text.replace('\n', "\r\n"),
                    _ => format!("\u{feff}{}", text.replace('\n', "\r\n")),
                };
                (format!("n{i:04}.md"), text)
            })
            .collect();
        let as_refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (&**p, &**t)).collect();
        let (open, base) = vault_with("note-order", &as_refs);
        for (i, (path, _)) in files.iter().enumerate() {
            // Not in step with the four forms of the text, so that all of them meet.
            let (made, modified) = times[(i / 4) % times.len()];
            set_times(&base.join("vault").join(path), made, modified);
        }
        open.list().unwrap();
        let custom = Names::new("Made on", "Changed on").unwrap();
        for names in [Names::default(), custom] {
            for order in [Order::Edited, Order::Created] {
                let listed = open.note_order(order, &names).unwrap();
                assert_eq!(listed.len(), files.len());
                for ((path, date), (_, text)) in listed.into_iter().zip(&files) {
                    let line = open.note_dates(&path, &names).unwrap();
                    let line = match order {
                        Order::Created => line.created,
                        Order::Edited => line.edited,
                    };
                    assert_eq!(date, line.map(|d| d.at), "{order:?} {text:?}");
                }
            }
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn the_note_list_falls_back_to_the_files_times() {
        let files = [
            (
                "own.md",
                "---\ncreated: 2020-01-02\nupdated: 2030-05-06\n---\n",
            ),
            ("plain.md", "text"),
            ("copied.md", "text"),
            ("changed.md", "---\nupdated: 2020-01-02\n---\n"),
        ];
        let (open, base) = vault_with("note-order-fallbacks", &files);
        for (path, _) in files {
            let made = match path {
                "copied.md" => THEN + DAY_LONG,
                "changed.md" => THEN - 2 * DAY_LONG * 2000,
                _ => THEN - 40 * DAY_LONG,
            };
            set_times(&base.join("vault").join(path), made, THEN);
        }
        open.list().unwrap();
        let local = |secs| {
            let time = dates::local(UNIX_EPOCH + Duration::from_secs(secs));
            Some(time.format("%Y-%m-%dT%H:%M:%S").to_string())
        };
        let get = |order, path: &str| {
            let listed = open.note_order(order, &Names::default()).unwrap();
            listed.into_iter().find(|n| n.0 == path).unwrap().1
        };
        let day = |day: &str| Some(day.to_owned());
        assert_eq!(get(Order::Created, "own.md"), day("2020-01-02"));
        assert_eq!(get(Order::Edited, "own.md"), day("2030-05-06"));
        assert_eq!(get(Order::Edited, "plain.md"), local(THEN));
        assert_eq!(get(Order::Edited, "changed.md"), local(THEN));
        #[cfg(windows)]
        {
            assert_eq!(get(Order::Created, "plain.md"), local(THEN - 40 * DAY_LONG));
            // Made after its last change, so not believed.
            assert_eq!(get(Order::Created, "copied.md"), None);
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    #[ignore = "a measurement: cargo test note_order_time -- --ignored --nocapture"]
    fn note_order_time() {
        let paths: Vec<String> = (0..5000).map(|i| format!("Note {i}.md")).collect();
        let files: Vec<(&str, &str)> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let text = if i % 2 == 0 {
                    "---\ncreated: 2020-01-02T03:04:05\nupdated: 2021-01-02T03:04:05\n---\ntext"
                } else {
                    "text"
                };
                (&**p, text)
            })
            .collect();
        let (open, base) = vault_with("note-order-time", &files);
        for order in [Order::Edited, Order::Created] {
            let start = std::time::Instant::now();
            open.note_order(order, &Names::default()).unwrap();
            println!("{order:?}: {:?}", start.elapsed());
        }
        let _ = fs::remove_dir_all(&base);
    }

    fn a_time() -> Option<Dating> {
        Some(Dating {
            now: chrono::NaiveDate::from_ymd_opt(2026, 12, 28)?.and_hms_opt(14, 3, 0)?,
            names: Names::default(),
        })
    }

    const NEW: &str = "created: 2026-12-28T14:03:00\nupdated: 2026-12-28T14:03:00\n";
    const EDITED: &str = "updated: 2026-12-28T14:03:00\n";

    #[test]
    fn every_way_to_make_or_change_a_note_dates_it() {
        let dating = a_time();
        let now = dating.as_ref();
        let (open, base) = vault_with(
            "dated",
            &[
                ("a.md", "- [ ] milk\r\n- [ ] bread\r\n"),
                ("b.md", "---\nstatus: draft\nupdated: 2020-01-01\n---\ntext"),
                ("2026-12-20.md", "old"),
            ],
        );
        let read = |path: &str| open.read(path).unwrap();

        let path = open.create(now).unwrap();
        assert_eq!(read(&path), format!("---\n{NEW}---\n"));

        open.append_daily("2026-12-28", "- 14:03 one", now).unwrap();
        let day = format!("---\n{NEW}---\n- 14:03 one\n");
        assert_eq!(read("2026-12-28.md"), day);
        open.append_daily("2026-12-28", "- 14:04 two", now).unwrap();
        assert_eq!(read("2026-12-28.md"), format!("{day}- 14:04 two\n"));
        open.append_daily("2026-12-20", "- x", now).unwrap();
        assert_eq!(
            read("2026-12-20.md"),
            format!("---\n{EDITED}---\nold\n- x\n")
        );

        let path = open.capture_note("2026-12-28", "one", now).unwrap();
        assert_eq!(read(&path), format!("---\n{NEW}---\none\n"));
        open.capture_note("2026-12-28", "two", now).unwrap();
        assert_eq!(read(&path), format!("---\n{NEW}---\none\n\ntwo\n"));

        open.complete_task("a.md", 2, "bread", now).unwrap();
        let dates = format!("---\n{EDITED}---\n").replace('\n', "\r\n");
        assert_eq!(
            read("a.md"),
            format!("{dates}- [ ] milk\r\n- [x] bread\r\n")
        );
        // The dates moved the lines; the list is read again after each tick.
        let tasks = open.open_tasks().unwrap();
        open.complete_task("a.md", tasks[0].1.line, "milk", now)
            .unwrap();
        assert_eq!(
            read("a.md"),
            format!("{dates}- [x] milk\r\n- [x] bread\r\n")
        );

        open.set_property("b.md", "status", "draft", "draft", now)
            .unwrap();
        assert!(read("b.md").contains("2020-01-01"), "nothing changed");
        open.set_property("b.md", "status", "draft", "done", now)
            .unwrap();
        assert_eq!(
            read("b.md"),
            "---\nstatus: done\nupdated: 2026-12-28\n---\ntext"
        );
        open.set_property("b.md", "updated", "2026-12-28", "2019-01-01", now)
            .unwrap();
        assert!(
            read("b.md").contains("updated: 2019-01-01\n"),
            "as it was set"
        );

        #[cfg(desktop)]
        {
            let meeting: crate::meeting::Meeting = serde_json::from_str(
                r#"{"title":"Plan","calendar":"","allDay":true,"start":"2026-12-16","end":"2026-12-17"}"#,
            )
            .unwrap();
            let path = open.meeting_note(&meeting, now).unwrap();
            assert_eq!(
                read(&path),
                format!("---\nevent: Plan\nstart: 2026-12-16\n{NEW}---\n")
            );
            assert_eq!(open.meeting_note(&meeting, now).unwrap(), path);
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn typing_keeps_the_line_endings_of_the_note() {
        let files = [
            ("windows.md", "one\r\ntwo\r\n"),
            ("plain.md", "one\ntwo\n"),
            ("mostly.md", "one\r\ntwo\r\nthree\n"),
            ("half.md", "one\r\ntwo\n"),
            ("line.md", "one"),
        ];
        let (open, base) = vault_with("endings", &files);
        let typed = "one\ntwo 🦊\n\nnew\n";
        let crlf = |text: &str| text.replace('\n', "\r\n");
        for (path, windows) in [
            ("windows.md", true),
            ("mostly.md", true),
            ("plain.md", false),
            ("half.md", false),
            ("line.md", false),
            ("new.md", false),
        ] {
            let expect = |text: String| if windows { crlf(&text) } else { text };
            let save = |text: &str, change| {
                let written = open
                    .save(path, text.to_owned(), change, a_time().as_ref())
                    .unwrap();
                assert_eq!(written, open.read(path).unwrap(), "{path}");
                written
            };
            assert_eq!(save(typed, None), expect(typed.into()), "{path}");
            let more = format!("{typed}more");
            assert_eq!(
                save(&more, Some(Change::Edited)),
                expect(format!("---\n{EDITED}---\n{more}")),
                "{path}"
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn typed_text_is_dated_only_when_asked_and_only_when_it_changed() {
        let dating = a_time();
        let now = dating.as_ref();
        let (open, base) = vault_with("save", &[("a.md", "one\r\ntwo"), ("b.md", "x")]);
        let vault = base.join("vault");
        let read = |path: &str| open.read(path).unwrap();
        let save = |path: &str, text: &str, change| {
            let written = open.save(path, text.to_owned(), change, now).unwrap();
            assert!(read(path) == written || read(path).replace("\r\n", "\n") == written);
            written
        };
        let (new, edited) = (Some(Change::New), Some(Change::Edited));

        assert_eq!(save("b.md", "xy", None), "xy");
        assert_eq!(
            save("b.md", "xyz", edited),
            format!("---\n{EDITED}---\nxyz")
        );
        // The editor has only \n: typed and undone is still the same note.
        let time = || {
            fs::metadata(vault.join("a.md"))
                .unwrap()
                .modified()
                .unwrap()
        };
        let before = time();
        assert_eq!(save("a.md", "one\ntwo", edited), "one\ntwo");
        assert_eq!((read("a.md").as_str(), time()), ("one\r\ntwo", before));

        // A day without a note gets one with the first text.
        assert_eq!(open.save("day.md", String::new(), new, now).unwrap(), "");
        assert!(!vault.join("day.md").exists());
        assert_eq!(save("day.md", "🦊", new), format!("---\n{NEW}---\n🦊"));
        // Emptied by its writer.
        assert_eq!(save("day.md", "", None), "");
        assert_eq!(save("day.md", "", edited), "", "already empty");

        // Dates are off.
        assert_eq!(
            open.save("b.md", "off".into(), edited, None).unwrap(),
            "off"
        );
        assert_eq!(read("b.md"), "off");

        // Not a note, not readable, not in the vault.
        assert_eq!(save("c.canvas", "{}", edited), "{}");
        fs::write(vault.join("b.md"), b"\xfe").unwrap();
        assert!(open.save("b.md", "x".into(), edited, now).is_err());
        assert_eq!(fs::read(vault.join("b.md")).unwrap(), b"\xfe");
        assert!(open.save("../x.md", "x".into(), new, now).is_err());
        assert!(open.save(".obsidian/x.md", "x".into(), new, now).is_err());

        let big = "ąč 🦊\n".repeat(120_000);
        assert_eq!(save("big.md", &big, new), format!("---\n{NEW}---\n{big}"));
        let _ = fs::remove_dir_all(&base);
    }

    /// A rename, and every Undo, put back exactly what was there. They never get a time.
    #[test]
    fn renames_and_undo_write_no_dates() {
        let note = "---\nupdated: 2020-01-01\n---\n[[b]]\r\n";
        let (open, base) = vault_with("exact", &[("a.md", note), ("b.md", "")]);
        let done = open.rename("b.md", "Bee").unwrap();
        assert_eq!(open.read("a.md").unwrap(), note.replace("[[b]]", "[[Bee]]"));
        assert_eq!(open.read("Bee.md").unwrap(), "");
        open.undo_rename(&done.path, "b.md", &done.originals)
            .unwrap();
        assert_eq!(open.read("a.md").unwrap(), note);
        let text = open.delete("a.md").unwrap();
        open.write("a.md", &text).unwrap();
        assert_eq!(open.read("a.md").unwrap(), note);
        assert_eq!(open.save_base("V", "views: []\n").unwrap(), "V.base");
        assert_eq!(open.read("V.base").unwrap(), "views: []\n");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_clipboard_without_text_is_empty_but_other_errors_stay() {
        assert_eq!(text_or_empty(Ok("a".into())), Ok("a".into()));
        #[cfg(desktop)]
        assert_eq!(
            text_or_empty(Err(arboard::Error::ContentNotAvailable.to_string())),
            Ok(String::new())
        );
        assert_eq!(
            text_or_empty(Err("Clipboard is empty".into())),
            Ok(String::new())
        );
        assert!(text_or_empty(Err("the clipboard is in use".into())).is_err());
    }

    #[test]
    fn a_clipboard_without_a_picture_is_none_but_other_errors_stay() {
        assert_eq!(picture_or_none(Ok(1)), Ok(Some(1)));
        #[cfg(desktop)]
        assert_eq!(
            picture_or_none::<()>(Err(arboard::Error::ContentNotAvailable.to_string())),
            Ok(None)
        );
        assert_eq!(
            picture_or_none::<()>(Err("Unsupported on this platform".into())),
            Ok(None)
        );
        assert!(picture_or_none::<()>(Err("the clipboard is in use".into())).is_err());
    }

    #[test]
    fn a_picture_whose_name_is_taken_gets_a_number() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-picture", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();

        let stamp = "2026-12-28 153045";
        let png = picture::encode_png(&[1, 2, 3, 255], 1, 1).unwrap();
        let save = || open.save_picture("Screenshot", stamp, &png);
        assert_eq!(save().unwrap(), "Screenshot 2026-12-28 153045.png");
        assert_eq!(save().unwrap(), "Screenshot 2026-12-28 153045 2.png");
        assert_eq!(save().unwrap(), "Screenshot 2026-12-28 153045 3.png");
        for _ in 4..10 {
            save().unwrap();
        }
        assert!(save().is_err(), "gives up after a few");
        assert_eq!(
            fs::read(vault.join("Screenshot 2026-12-28 153045 2.png")).unwrap(),
            png
        );
        assert!(open.save_picture("Screenshot", "../x", &png).is_err());
        assert!(open.save_picture("Screenshot", stamp, b"no png").is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn capture_note_adds_to_the_inbox_without_changing_what_is_there() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-capture", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();

        assert!(open.capture_note("2026-12-28", " \n\t", None).is_err());
        assert!(open.capture_note("../x", "text", None).is_err());
        assert!(
            !vault.join("inbox").exists(),
            "a refused capture makes nothing"
        );

        let path = open
            .capture_note("2026-12-28", "  first\nline  \n\n", None)
            .unwrap();
        assert_eq!(path, "inbox/2026-12-28 capture.md");
        assert_eq!(
            fs::read_to_string(vault.join(&path)).unwrap(),
            "  first\nline\n"
        );

        for (before, after) in [
            ("a\n", "a\n\nb\nc\n"),
            ("a", "a\n\nb\nc\n"),
            ("x\r\na\r\n", "x\r\na\r\n\r\nb\r\nc\r\n"),
            ("x\r\na", "x\r\na\r\n\r\nb\r\nc\r\n"),
        ] {
            fs::write(vault.join(&path), before).unwrap();
            open.capture_note("2026-12-28", "b\nc", None).unwrap();
            assert_eq!(fs::read_to_string(vault.join(&path)).unwrap(), after);
        }

        fs::rename(vault.join("inbox"), vault.join("Inbox")).unwrap();
        assert_eq!(
            open.capture_note("2026-12-29", "x", None).unwrap(),
            "Inbox/2026-12-29 capture.md"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn complete_task_ticks_only_the_same_task() {
        let base = std::env::temp_dir().join(format!("foxnotes-test-{}-tasks", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        fs::write(
            vault.join("a.md"),
            "intro\r\n- [ ] milk [ ] x\r\n- [ ] bread\r\n",
        )
        .unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();
        assert!(
            open.complete_task("a.md", 3, "milk [ ] x", None).is_err(),
            "wrong line"
        );
        open.complete_task("a.md", 2, "milk [ ] x", None).unwrap();
        assert_eq!(
            fs::read_to_string(vault.join("a.md")).unwrap(),
            "intro\r\n- [x] milk [ ] x\r\n- [ ] bread\r\n"
        );
        assert!(
            open.complete_task("a.md", 2, "milk [ ] x", None).is_err(),
            "already done"
        );
        let left: Vec<_> = open
            .open_tasks()
            .unwrap()
            .into_iter()
            .map(|(_, t)| t.text)
            .collect();
        assert_eq!(left, ["bread"]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rename_updates_links_then_the_file() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-rename-links", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        fs::write(vault.join("a.md"), "[[b]] [[B|x]] ![[b#h]]").unwrap();
        fs::write(vault.join("b.md"), "self [[b]]").unwrap();
        fs::write(vault.join("c.md"), "[[bb]]").unwrap();
        fs::write(vault.join("d.md"), "taken").unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();
        assert!(
            open.rename("b.md", "d").is_err(),
            "never replaces another note"
        );
        assert_eq!(
            fs::read_to_string(vault.join("a.md")).unwrap(),
            "[[b]] [[B|x]] ![[b#h]]",
            "nothing touched"
        );
        assert_eq!(
            open.rename_preview("b.md").unwrap(),
            [("a.md".to_owned(), 3), ("b.md".to_owned(), 1)]
        );
        let done = open.rename("b.md", "Bee").unwrap();
        assert_eq!((done.path.as_str(), done.links_updated), ("Bee.md", 4));
        assert_eq!(
            fs::read_to_string(vault.join("a.md")).unwrap(),
            "[[Bee]] [[Bee|x]] ![[Bee#h]]"
        );
        assert_eq!(
            fs::read_to_string(vault.join("Bee.md")).unwrap(),
            "self [[Bee]]"
        );
        assert_eq!(fs::read_to_string(vault.join("c.md")).unwrap(), "[[bb]]");
        open.undo_rename(&done.path, "b.md", &done.originals)
            .unwrap();
        assert!(!vault.join("Bee.md").exists());
        assert_eq!(
            fs::read_to_string(vault.join("b.md")).unwrap(),
            "self [[b]]"
        );
        assert_eq!(
            fs::read_to_string(vault.join("a.md")).unwrap(),
            "[[b]] [[B|x]] ![[b#h]]"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rename_updates_board_cards_and_undo_restores_them() {
        let base = std::env::temp_dir().join(format!(
            "foxnotes-test-{}-rename-boards",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(vault.join("Work")).unwrap();
        fs::write(vault.join("Work/Plan.md"), "plan").unwrap();
        fs::write(vault.join("Plan.md"), "another plan").unwrap();
        fs::write(vault.join("a.md"), "[[Plan]]").unwrap();
        let board = concat!(
            "{ \"nodes\":[\r\n\t{\"id\":\"1\",\"type\":\"file\",\"file\":\"Work/Plan.md\",\"x\":1.50},",
            "{\"id\":\"2\",\"type\":\"file\",\"file\":\"work\\/plan.md\"},",
            "{\"id\":\"3\",\"type\":\"file\",\"file\":\"Plan.md\"}], \"edges\":[] }\n"
        );
        let other = "{\"nodes\":[{\"type\":\"file\",\"file\":\"Plan.md\"}]}";
        fs::write(vault.join("Work/Board.canvas"), board).unwrap();
        fs::write(vault.join("Other.canvas"), other).unwrap();
        fs::write(vault.join("Empty.canvas"), "").unwrap();
        fs::write(vault.join("Broken.canvas"), "{\"nodes\":[").unwrap();
        fs::write(vault.join("Binary.canvas"), [0xff, 0xfe, 0x00]).unwrap();
        let read = |p: &str| fs::read_to_string(vault.join(p)).unwrap();
        let untouched = || {
            assert_eq!(read("Other.canvas"), other);
            assert_eq!(read("Empty.canvas"), "");
            assert_eq!(read("Broken.canvas"), "{\"nodes\":[");
            assert_eq!(
                fs::read(vault.join("Binary.canvas")).unwrap(),
                [0xff, 0xfe, 0x00]
            );
        };
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();

        let preview = open.rename_preview("Work/Plan.md").unwrap();
        assert_eq!(
            preview,
            [("a.md".to_owned(), 1), ("Work/Board.canvas".to_owned(), 2)]
        );
        assert_eq!(read("Work/Board.canvas"), board, "a preview writes nothing");

        let done = open.rename("Work/Plan.md", "Žemėlapis").unwrap();
        assert_eq!(done.path, "Work/Žemėlapis.md");
        assert_eq!(
            done.links_updated,
            preview.iter().map(|(_, n)| n).sum::<usize>()
        );
        assert!(
            done.originals
                .iter()
                .map(|(p, _)| p)
                .eq(preview.iter().map(|(p, _)| p)),
            "the preview lists exactly the files the rename changes"
        );
        assert_eq!(
            read("Work/Board.canvas"),
            board
                .replace("Work/Plan.md", "Work/Žemėlapis.md")
                .replace("work\\/plan.md", "Work/Žemėlapis.md")
        );
        untouched();

        open.undo_rename(&done.path, "Work/Plan.md", &done.originals)
            .unwrap();
        assert_eq!(read("Work/Board.canvas"), board);
        assert_eq!(read("Work/Plan.md"), "plan");
        untouched();

        // Only the letter case changes.
        let done = open.rename("Work/Plan.md", "PLAN").unwrap();
        assert_eq!(
            (done.path.as_str(), done.links_updated),
            ("Work/PLAN.md", 3)
        );
        assert!(read("Work/Board.canvas").contains("\"Work/PLAN.md\",\"x\":1.50"));
        open.undo_rename(&done.path, "Work/Plan.md", &done.originals)
            .unwrap();
        assert_eq!(read("Work/Board.canvas"), board);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rename_ignores_case_in_every_alphabet() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-rename-case", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        fs::write(vault.join("šuo.md"), "dog").unwrap();
        fs::write(vault.join("a.md"), "[[šuo]] and [[Šuo|the dog]]").unwrap();
        fs::write(vault.join("Ėglė.md"), "taken").unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();

        // Links count whatever their case.
        assert_eq!(
            open.rename_preview("šuo.md").unwrap(),
            [("a.md".to_owned(), 2)]
        );
        // Only the case changes, and the file on disk really gets the new name.
        let done = open.rename("šuo.md", "Šuo").unwrap();
        assert_eq!((done.path.as_str(), done.links_updated), ("Šuo.md", 2));
        let names: Vec<_> = open.list().unwrap().into_iter().map(|n| n.path).collect();
        assert!(names.contains(&"Šuo.md".to_owned()) && !names.contains(&"šuo.md".to_owned()));
        assert_eq!(open.read("a.md").unwrap(), "[[Šuo]] and [[Šuo|the dog]]");
        // Another note is still never replaced.
        for taken in ["Ėglė", "A"] {
            assert!(open.rename("Šuo.md", taken).is_err(), "{taken}");
        }
        assert_eq!(open.read("Ėglė.md").unwrap(), "taken");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_note_that_is_not_utf8_is_never_written() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-not-utf8", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(vault.join("inbox")).unwrap();
        fs::write(vault.join("b.md"), "target").unwrap();
        // Sorts before the bad notes, so a rename would reach it first.
        fs::write(vault.join("a.md"), "[[b]]").unwrap();
        fs::write(
            vault.join("Board.canvas"),
            "{\"nodes\":[{\"type\":\"file\",\"file\":\"b.md\"}]}",
        )
        .unwrap();
        fs::write(vault.join("z.md"), "[[b]]").unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();

        // z.md was read once, so the index knows it links to b.
        let bytes: &[u8] = b"---\nk: v\n---\n- [ ] x [[b]] \xfe\n";
        let bad = ["z.md", "2026-12-20.md", "inbox/2026-12-20 capture.md"];
        for path in bad {
            fs::write(vault.join(path), bytes).unwrap();
        }
        let snapshot = || {
            ["a.md", "b.md", "Board.canvas"]
                .iter()
                .chain(&bad)
                .map(|p| fs::read(vault.join(p)).unwrap())
                .collect::<Vec<_>>()
        };
        let before = snapshot();
        let refused = |e: String, path: &str| {
            assert!(
                e.starts_with(&format!("{path} isn't saved as UTF-8 text")),
                "{e}"
            );
        };
        refused(open.read("z.md").unwrap_err(), "z.md");
        // Autosave of a note that was open while another program changed it.
        refused(open.write("z.md", "typed").unwrap_err(), "z.md");
        refused(
            open.append_daily("2026-12-20", "- x", None).unwrap_err(),
            "2026-12-20.md",
        );
        refused(
            open.capture_note("2026-12-20", "x", None).unwrap_err(),
            "inbox/2026-12-20 capture.md",
        );
        refused(
            open.complete_task("z.md", 4, "x [[b]]", None).unwrap_err(),
            "z.md",
        );
        refused(
            open.set_property("z.md", "k", "v", "w", None).unwrap_err(),
            "z.md",
        );
        refused(open.rename("b.md", "Bee").unwrap_err(), "z.md");
        refused(open.delete("z.md").unwrap_err(), "z.md");
        assert_eq!(snapshot(), before, "no file changed");
        assert!(!vault.join("Bee.md").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_linking_note_refuses_a_rename_by_name() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = std::env::temp_dir().join(format!(
            "foxnotes-test-{}-rename-locked",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        fs::write(vault.join("a.md"), "[[b]]").unwrap();
        fs::write(vault.join("b.md"), "target").unwrap();
        fs::write(vault.join("z.md"), "[[b]]").unwrap();
        let open = OpenVault::default();
        open.open(&vault, &base.join("data")).unwrap();
        let lock = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(vault.join("z.md"))
            .unwrap();
        let e = open.rename("b.md", "Bee").unwrap_err();
        assert!(e.starts_with("couldn't read z.md: "), "{e}");
        assert_eq!(fs::read_to_string(vault.join("a.md")).unwrap(), "[[b]]");
        assert!(vault.join("b.md").exists() && !vault.join("Bee.md").exists());
        drop(lock);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn open_list_read_write() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-commands", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (vault, data) = (base.join("vault"), base.join("data"));
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::create_dir_all(vault.join("Projects")).unwrap();
        fs::write(vault.join("a.md"), "one").unwrap();

        let open = OpenVault::default();
        assert!(open.list().is_err(), "nothing is open yet");
        let notes = open.open(&vault, &data).unwrap();
        assert_eq!(
            notes.iter().map(|n| n.path.as_str()).collect::<Vec<_>>(),
            ["a.md"]
        );

        open.write("Projects/b.md", "two").unwrap();
        assert_eq!(open.read("Projects/b.md").unwrap(), "two");
        assert_eq!(open.list().unwrap().len(), 2);
        assert!(open.write(".obsidian/x.md", "no").is_err());
        open.write("a.md", "[[Projects/b]]").unwrap();
        open.list().unwrap();
        assert_eq!(open.backlinks("Projects/b.md").unwrap(), ["a.md"]);

        fs::write(vault.join("Untitled.md"), "keep").unwrap();
        assert_eq!(open.create(None).unwrap(), "Untitled 1.md");
        assert_eq!(open.create(None).unwrap(), "Untitled 2.md");
        assert_eq!(
            open.read("Untitled.md").unwrap(),
            "keep",
            "never overwrites"
        );
        assert_eq!(
            fs::read_dir(&data).unwrap().count(),
            1,
            "one cached index file"
        );
        assert!(!vault.join("index.json").exists());

        let _ = fs::remove_dir_all(&base);
    }
}
