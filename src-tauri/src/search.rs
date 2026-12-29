//! Full-text search over note contents: case-insensitive, every word must appear on the line.
//! shortcut: reads each note per search (fine for a few thousand notes); add a cached word
//! index if the 2,000-note search budget in TECH.md is missed.

use crate::dates::Names;
use crate::storage::VaultStorage;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub path: String,
    /// 1-based line number.
    pub line: usize,
    /// The matching line, trimmed and cut to 160 characters.
    pub text: String,
}

/// Up to `limit` matching lines across `paths`, in path order. The dates every note has about
/// itself come last, so "created" or a year doesn't fill the list with them. An empty query finds
/// nothing.
pub fn search(
    store: &dyn VaultStorage,
    paths: &[String],
    query: &str,
    limit: usize,
    names: &Names,
) -> Vec<Hit> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let (mut hits, mut dates) = (Vec::new(), Vec::new());
    for path in paths {
        // A note deleted since the last listing is skipped, not an error.
        let Ok(text) = store.read_note(path) else {
            continue;
        };
        let date_lines = crate::dates::date_lines(&text, names);
        for (i, line) in text.lines().enumerate() {
            let lower = line.to_lowercase();
            if words.iter().all(|w| lower.contains(w.as_str())) {
                let hit = Hit {
                    path: path.clone(),
                    line: i + 1,
                    text: line.trim().chars().take(160).collect(),
                };
                if date_lines.contains(&i) {
                    if dates.len() < limit {
                        dates.push(hit);
                    }
                    continue;
                }
                hits.push(hit);
                if hits.len() == limit {
                    return hits;
                }
            }
        }
    }
    dates.truncate(limit.saturating_sub(hits.len()));
    hits.append(&mut dates);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::FsVault;
    use std::fs;

    #[test]
    fn finds_lines_with_every_word_any_case() {
        let dir = std::env::temp_dir().join(format!("foxnotes-test-{}-search", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let store = FsVault::new(&dir).unwrap();
        store
            .write_note("a.md", "Sync ideas\nlocal-first SYNC across devices")
            .unwrap();
        store.write_note("b.md", "nothing here").unwrap();
        let paths = ["a.md".to_owned(), "b.md".to_owned(), "gone.md".to_owned()];
        let hits = search(&store, &paths, "sync devices", 10, &Names::default());
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].path.as_str(), hits[0].line), ("a.md", 2));
        assert_eq!(
            search(&store, &paths, "sync", 1, &Names::default()).len(),
            1,
            "stops at the limit"
        );
        assert!(search(&store, &paths, "  ", 10, &Names::default()).is_empty());
        store
            .write_note("a.md", "---\ncreated: 2026-12-28\ndue: 2026-12-28\n---\n")
            .unwrap();
        store.write_note("b.md", "Created on 2026-12-28.").unwrap();
        let found = |query, limit| -> Vec<_> {
            let hits = search(&store, &paths, query, limit, &Names::default());
            hits.into_iter().map(|hit| (hit.path, hit.line)).collect()
        };
        let (due, text, date) = (("a.md".into(), 3), ("b.md".into(), 1), ("a.md".into(), 2));
        assert_eq!(found("2026", 10), [due, text, date], "dates come last");
        assert_eq!(found("created", 1), [("b.md".to_owned(), 1)]);
        let _ = fs::remove_dir_all(&dir);
    }
}
