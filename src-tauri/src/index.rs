//! The note index: what FoxNotes knows about every note without re-reading the vault.
//! Kept on disk between launches (in the app's own folder, never the vault) and updated
//! incrementally: size and modified time are compared first; a note is read and hashed
//! only when they differ (TECH.md performance budget).

use crate::dates;
use crate::links;
use crate::props;
use crate::storage::VaultStorage;
use crate::tags;
use crate::tasks::{self, Task};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Bumped when the cached fields change, so an old cache rebuilds instead of showing no links.
const VERSION: u32 = 7;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexedNote {
    pub name: String,
    pub size: u64,
    pub modified_ms: u64,
    /// When the file was made; 0 if the system cannot say.
    pub made_ms: u64,
    /// blake3 of the note's text, hex. Tells a real edit from a touched timestamp.
    pub hash: String,
    /// Link targets in the text (see `links::targets`).
    pub links: Vec<String>,
    /// Tags, lower case, without `#` (see `tags::tags`).
    pub tags: Vec<String>,
    /// Open checklist items (see `tasks::open_tasks`).
    pub tasks: Vec<Task>,
    /// Top-level frontmatter properties as display text (see `props::properties`).
    pub properties: BTreeMap<String, String>,
    /// What the note's dates are read from (see `dates::keys`).
    pub dates: BTreeMap<String, String>,
    /// The last read failed (not UTF-8, or locked by another program). The fields taken from the
    /// text are those of the last good read, if any, and the next refresh reads the note again.
    #[serde(default)]
    pub unread: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteIndex {
    #[serde(default)]
    version: u32,
    /// Keyed by vault-relative path, e.g. `Projects/Roadmap.md`.
    pub notes: BTreeMap<String, IndexedNote>,
}

/// What one refresh found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RefreshReport {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    pub unchanged: usize,
    /// Notes that couldn't be read; they are counted here only.
    pub unread: usize,
}

impl NoteIndex {
    pub fn refresh(&mut self, store: &dyn VaultStorage) -> Result<RefreshReport, String> {
        let mut report = RefreshReport::default();
        self.version = VERSION;
        let mut next = BTreeMap::new();
        for entry in store.list_notes()? {
            let (size, modified_ms, made_ms) = (entry.size, entry.modified_ms, entry.made_ms);
            let old = self.notes.remove(&entry.path);
            if let Some(old) = old
                .as_ref()
                .filter(|o| !o.unread && o.size == size && o.modified_ms == modified_ms)
            {
                report.unchanged += 1;
                let same = IndexedNote {
                    made_ms,
                    ..old.clone()
                };
                next.insert(entry.path, same);
                continue;
            }
            // One note that can't be read must not take the whole list with it.
            let Ok(text) = store.read_note(&entry.path) else {
                report.unread += 1;
                let mut kept = old.unwrap_or_default();
                kept.name = entry.name;
                kept.size = size;
                kept.modified_ms = modified_ms;
                kept.made_ms = made_ms;
                kept.unread = true;
                next.insert(entry.path, kept);
                continue;
            };
            let hash = blake3::hash(text.as_bytes()).to_hex().to_string();
            match &old {
                None => report.added += 1,
                Some(o) if o.hash != hash => report.changed += 1,
                Some(_) => report.unchanged += 1,
            }
            next.insert(
                entry.path,
                IndexedNote {
                    name: entry.name,
                    size,
                    modified_ms,
                    made_ms,
                    hash,
                    links: links::targets(&text),
                    tags: tags::tags(&text),
                    tasks: tasks::open_tasks(&text),
                    properties: props::properties(&text),
                    dates: dates::keys(&text),
                    unread: false,
                },
            );
        }
        report.removed = self.notes.len();
        self.notes = next;
        Ok(report)
    }

    /// Notes whose text links to `name` (a note's name, not its path), by path, sorted.
    /// shortcut: a link matches on its last part, so `Folder/Name` and `Name` both count.
    /// Every tag and how many notes have it, sorted by tag.
    /// Every open task with its note's path: dated ones first by date, then the rest by path.
    pub fn open_tasks(&self) -> Vec<(String, Task)> {
        let mut all: Vec<(String, Task)> = self
            .notes
            .iter()
            .flat_map(|(path, n)| n.tasks.iter().map(move |t| (path.clone(), t.clone())))
            .collect();
        // `None` sorts first, so key on (no date, date) to put dated tasks first.
        all.sort_by(|a, b| (a.1.due.is_none(), &a.1.due).cmp(&(b.1.due.is_none(), &b.1.due)));
        all
    }

    /// Links between notes that exist, as (from path, to path) pairs, for the graph view. A link
    /// target matches a note by path without `.md` or by name, ignoring case; self-links and
    /// links to missing notes are left out.
    pub fn graph(&self) -> Vec<(String, String)> {
        let mut by_key = std::collections::HashMap::new();
        for (path, n) in &self.notes {
            by_key.entry(n.name.to_lowercase()).or_insert(path);
            by_key.insert(path.trim_end_matches(".md").to_lowercase(), path);
        }
        let mut edges: Vec<(String, String)> = self
            .notes
            .iter()
            .flat_map(|(from, n)| {
                let by_key = &by_key;
                n.links.iter().filter_map(move |t| {
                    let to = by_key.get(&t.to_lowercase())?;
                    (*to != from).then(|| (from.clone(), (*to).clone()))
                })
            })
            .collect();
        edges.sort();
        edges.dedup();
        edges
    }

    /// Every note's properties, by path, for table views.
    pub fn properties(&self) -> Vec<(String, BTreeMap<String, String>)> {
        self.notes
            .iter()
            .map(|(p, n)| (p.clone(), n.properties.clone()))
            .collect()
    }

    pub fn tags(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for tag in self.notes.values().flat_map(|n| &n.tags) {
            *counts.entry(tag.clone()).or_insert(0) += 1;
        }
        counts
    }

    /// Notes tagged `tag` or a tag under it (`area` finds `area/sub`), by path.
    pub fn tagged(&self, tag: &str) -> Vec<String> {
        let tag = tag.trim_start_matches('#').to_lowercase();
        let under = format!("{tag}/");
        self.notes
            .iter()
            .filter(|(_, n)| n.tags.iter().any(|t| *t == tag || t.starts_with(&under)))
            .map(|(path, _)| path.clone())
            .collect()
    }

    pub fn backlinks(&self, name: &str) -> Vec<String> {
        self.notes
            .iter()
            .filter(|(_, n)| {
                n.links.iter().any(|l| {
                    l.rsplit('/')
                        .next()
                        .is_some_and(|last| crate::links::same_name(last, name))
                })
            })
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Load a saved index; a missing, unreadable or older-version file gives an empty index.
    pub fn load(file: &Path) -> Self {
        std::fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<NoteIndex>(&bytes).ok())
            .filter(|i| i.version == VERSION)
            .unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = file.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self).map_err(|e| e.to_string())?)
            .and_then(|()| std::fs::rename(&tmp, file))
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::FsVault;
    use std::fs;

    #[test]
    fn refresh_finds_added_changed_removed_and_survives_a_restart() {
        let base = std::env::temp_dir().join(format!("foxnotes-test-{}-index", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let store = FsVault::new(&vault).unwrap();
        store.write_note("a.md", "one").unwrap();
        store.write_note("b.md", "two").unwrap();

        let mut index = NoteIndex::default();
        assert_eq!(
            index.refresh(&store).unwrap(),
            RefreshReport {
                added: 2,
                ..Default::default()
            }
        );
        assert_eq!(
            index.refresh(&store).unwrap(),
            RefreshReport {
                unchanged: 2,
                ..Default::default()
            }
        );

        store.write_note("a.md", "one, edited").unwrap();
        fs::remove_file(vault.join("b.md")).unwrap();
        store.write_note("c.md", "three").unwrap();
        assert_eq!(
            index.refresh(&store).unwrap(),
            RefreshReport {
                added: 1,
                changed: 1,
                removed: 1,
                ..Default::default()
            }
        );

        let cache = base.join("app-data").join("index.json");
        index.save(&cache).unwrap();
        let mut reloaded = NoteIndex::load(&cache);
        assert_eq!(reloaded, index);
        assert_eq!(
            reloaded.refresh(&store).unwrap(),
            RefreshReport {
                unchanged: 2,
                ..Default::default()
            }
        );
        assert!(
            !vault.join("index.json").exists(),
            "the index must never be written into the vault"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn backlinks_follow_links_by_name() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-backlinks", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(vault.join("Projects")).unwrap();
        let store = FsVault::new(&vault).unwrap();
        store
            .write_note("a.md", "see [[B]] and ![[c|shown]]")
            .unwrap();
        store.write_note("b.md", "back to [[A#top]]").unwrap();
        store.write_note("Projects/c.md", "x").unwrap();
        let mut index = NoteIndex::default();
        index.refresh(&store).unwrap();
        assert_eq!(index.backlinks("b"), ["a.md"]);
        assert_eq!(index.backlinks("A"), ["b.md"], "case does not matter");
        assert_eq!(index.backlinks("c"), ["a.md"]);
        assert!(
            index.backlinks("a.md").is_empty(),
            "a file name is not a link name"
        );
        store.write_note("d.md", "#Area/sub and #area").unwrap();
        store.write_note("e.md", "#area/other").unwrap();
        index.refresh(&store).unwrap();
        assert_eq!(index.tags().get("area"), Some(&1));
        assert_eq!(index.tagged("#Area"), ["d.md", "e.md"]);
        assert_eq!(index.tagged("area/sub"), ["d.md"]);
        store
            .write_note("f.md", "- [ ] later\n- [ ] soon 📅 2026-12-19")
            .unwrap();
        store
            .write_note("g.md", "- [ ] sooner 📅 2026-12-18")
            .unwrap();
        index.refresh(&store).unwrap();
        let order: Vec<_> = index
            .open_tasks()
            .into_iter()
            .map(|(p, t)| (p, t.text))
            .collect();
        assert_eq!(
            order,
            [
                ("g.md".to_owned(), "sooner 📅 2026-12-18".to_owned()),
                ("f.md".to_owned(), "soon 📅 2026-12-19".to_owned()),
                ("f.md".to_owned(), "later".to_owned()),
            ]
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_note_that_is_not_utf8_does_not_hide_the_others() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-unread", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let vault = base.join("vault");
        fs::create_dir_all(&vault).unwrap();
        let store = FsVault::new(&vault).unwrap();
        store.write_note("a.md", "[[b]] #tag\n- [ ] task").unwrap();
        store.write_note("b.md", "word").unwrap();
        let bad = vault.join("bad.md");
        fs::write(&bad, b"word \xfe").unwrap();

        let mut index = NoteIndex::default();
        let report = |added, unchanged, changed, unread| RefreshReport {
            added,
            unchanged,
            changed,
            unread,
            removed: 0,
        };
        assert_eq!(index.refresh(&store).unwrap(), report(2, 0, 0, 1));
        let paths: Vec<_> = index.notes.keys().cloned().collect();
        assert_eq!(paths, ["a.md", "b.md", "bad.md"]);
        assert_eq!(index.tagged("tag"), ["a.md"]);
        assert_eq!(index.graph(), [("a.md".to_owned(), "b.md".to_owned())]);
        assert_eq!(index.open_tasks().len(), 1);
        let hits = crate::search::search(&store, &paths, "word", 10, &Default::default());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "b.md");

        let cache = base.join("index.json");
        index.save(&cache).unwrap();
        let mut index = NoteIndex::load(&cache);
        assert!(index.notes["bad.md"].unread);
        assert_eq!(index.refresh(&store).unwrap(), report(0, 2, 0, 1));

        // Fixed, with the same size and time: still read again.
        let time = fs::metadata(&bad).unwrap().modified().unwrap();
        fs::write(&bad, "word !").unwrap();
        let file = fs::File::options().write(true).open(&bad).unwrap();
        file.set_modified(time).unwrap();
        drop(file);
        assert_eq!(index.refresh(&store).unwrap(), report(0, 2, 1, 0));
        assert!(!index.notes["bad.md"].unread);
        assert_eq!(index.refresh(&store).unwrap(), report(0, 3, 0, 0));
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_note_keeps_what_was_read_before() {
        use std::os::windows::fs::OpenOptionsExt;
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-locked", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let store = FsVault::new(&base).unwrap();
        store.write_note("a.md", "[[b]] #tag").unwrap();
        let mut index = NoteIndex::default();
        index.refresh(&store).unwrap();
        let before = index.notes["a.md"].clone();

        store.write_note("a.md", "[[b]] #tag, more").unwrap();
        let lock = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(base.join("a.md"))
            .unwrap();
        assert_eq!(index.refresh(&store).unwrap().unread, 1);
        let held = &index.notes["a.md"];
        assert!(held.unread);
        assert_eq!(
            (&held.links, &held.tags, &held.hash),
            (&before.links, &before.tags, &before.hash)
        );
        assert_ne!(held.size, before.size);
        drop(lock);
        assert_eq!(index.refresh(&store).unwrap().changed, 1);
        assert!(!index.notes["a.md"].unread);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_broken_cache_file_is_ignored() {
        let file = std::env::temp_dir().join(format!(
            "foxnotes-test-{}-bad-index.json",
            std::process::id()
        ));
        fs::write(&file, "not json").unwrap();
        assert_eq!(NoteIndex::load(&file), NoteIndex::default());
        let _ = fs::remove_file(&file);
    }
    /// TECH.md budget: 1,000 notes indexed in < 1 s on first open, < 200 ms from the cache.
    /// Run with: cargo test --release -- --ignored --nocapture index_budget
    #[test]
    #[ignore]
    fn index_budget_for_1000_notes() {
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-budget", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let body = "Some text with a [[link]] and #tag.\n".repeat(40);
        for i in 0..1000 {
            fs::write(base.join(format!("note {i}.md")), &body).unwrap();
        }
        let store = FsVault::new(&base).unwrap();
        let mut index = NoteIndex::default();
        let start = std::time::Instant::now();
        index.refresh(&store).unwrap();
        let first = start.elapsed();
        let start = std::time::Instant::now();
        index.refresh(&store).unwrap();
        let cached = start.elapsed();
        println!("1,000 notes: first {first:?}, cached {cached:?}");
        assert!(first.as_millis() < 1000 && cached.as_millis() < 200);
        let _ = fs::remove_dir_all(&base);
    }
}
