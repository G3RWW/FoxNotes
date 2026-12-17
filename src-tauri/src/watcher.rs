//! Desktop file watcher: tells the app which notes changed outside FoxNotes (Obsidian, sync tools).
//! Events are debounced, so a burst of saves is reported once. Only visible `.md` notes are
//! reported; hidden folders such as `.obsidian/` and FoxNotes' own temp files are ignored.
//! Android has no watcher; it re-checks on resume instead (TECH.md).

use notify_debouncer_full::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// Keep this alive for as long as the vault should be watched; dropping it stops watching.
pub type VaultWatcher = Debouncer<RecommendedWatcher, RecommendedCache>;

/// Vault-relative `/` path of a note, or `None` for anything FoxNotes must not report.
fn note_path(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for c in rel.components() {
        let Component::Normal(s) = c else { return None };
        let s = s.to_str()?;
        if s.starts_with('.') {
            return None;
        }
        parts.push(s);
    }
    let last = parts.last()?;
    last.to_ascii_lowercase()
        .ends_with(".md")
        .then(|| parts.join("/"))
}

/// Watch `root` and call `on_change` with the sorted, de-duplicated notes that changed.
pub fn watch_vault(
    root: impl Into<PathBuf>,
    on_change: impl Fn(Vec<String>) + Send + 'static,
) -> Result<VaultWatcher, String> {
    let root = std::fs::canonicalize(root.into()).map_err(|e| e.to_string())?;
    let base = root.clone();
    let mut debouncer = new_debouncer(
        Duration::from_millis(300),
        None,
        move |result: DebounceEventResult| {
            let Ok(events) = result else { return };
            let changed: BTreeSet<String> = events
                .iter()
                .flat_map(|e| e.paths.iter())
                .filter_map(|p| {
                    note_path(
                        &base,
                        &std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()),
                    )
                })
                .collect();
            if !changed.is_empty() {
                on_change(changed.into_iter().collect());
            }
        },
    )
    .map_err(|e| e.to_string())?;
    debouncer
        .watch(&root, RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;
    Ok(debouncer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::mpsc;

    #[test]
    fn note_paths_follow_the_vault_rules() {
        let root = Path::new("/v");
        assert_eq!(
            note_path(root, Path::new("/v/a.md")).as_deref(),
            Some("a.md")
        );
        assert_eq!(
            note_path(root, Path::new("/v/Projects/B.MD")).as_deref(),
            Some("Projects/B.MD")
        );
        assert_eq!(note_path(root, Path::new("/v/.obsidian/x.md")), None);
        assert_eq!(note_path(root, Path::new("/v/.a.md.foxnotes.tmp")), None);
        assert_eq!(note_path(root, Path::new("/v/pic.png")), None);
        assert_eq!(note_path(root, Path::new("/elsewhere/a.md")), None);
    }

    #[test]
    fn reports_an_edited_note_and_ignores_obsidian() {
        let dir = std::env::temp_dir().join(format!("foxnotes-test-{}-watch", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".obsidian")).unwrap();
        let (tx, rx) = mpsc::channel();
        let _watcher = watch_vault(&dir, move |paths| tx.send(paths).unwrap()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        fs::write(dir.join(".obsidian/workspace.md"), "x").unwrap();
        fs::write(dir.join("Inbox.md"), "hello").unwrap();
        let mut seen = BTreeSet::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !seen.contains("Inbox.md") && std::time::Instant::now() < deadline {
            if let Ok(paths) = rx.recv_timeout(Duration::from_millis(500)) {
                seen.extend(paths);
            }
        }
        assert!(seen.contains("Inbox.md"), "no change reported: {seen:?}");
        assert!(
            seen.iter().all(|p| !p.starts_with('.')),
            "hidden path reported: {seen:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
