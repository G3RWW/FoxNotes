//! One interface to the vault, so the rest of the app never sees paths or Android URIs (TECH.md).
//! `FsVault` is the desktop backend over `std::fs`; the Android Storage Access Framework
//! backend comes later in build step 2.

use crate::vault::{self, NoteEntry};
use std::path::PathBuf;
use std::time::SystemTime;

/// What the note index compares to decide whether a note changed, before reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteStat {
    pub size: u64,
    /// Last modified time in milliseconds since 1970.
    pub modified_ms: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct FileTimes {
    pub made: Option<SystemTime>,
    pub modified: Option<SystemTime>,
}

pub trait VaultStorage: Send + Sync {
    fn list_notes(&self) -> Result<Vec<NoteEntry>, String>;
    /// Every `.base` view file (Obsidian Bases).
    fn list_bases(&self) -> Result<Vec<NoteEntry>, String>;
    /// Every `.canvas` moodboard (JSON Canvas).
    fn list_canvases(&self) -> Result<Vec<NoteEntry>, String>;
    fn read_note(&self, path: &str) -> Result<String, String>;
    /// An image's bytes (covers); image types only.
    fn read_image(&self, path: &str) -> Result<Vec<u8>, String>;
    /// Save a new drawing `.png` or `.psd`; never overwrites.
    fn create_drawing(&self, path: &str, bytes: &[u8]) -> Result<(), String>;
    /// Every `.psd` drawing.
    fn list_drawings(&self) -> Result<Vec<NoteEntry>, String>;
    /// A `.psd` drawing's bytes, up to 200 MB.
    fn read_drawing(&self, path: &str) -> Result<Vec<u8>, String>;
    fn drawing_stat(&self, path: &str) -> Result<NoteStat, String>;
    /// Save a drawing's PSD, or the PNG beside it, over the one there, if FoxNotes made it and its
    /// PSD is still as `opened` says. Returns what the PSD is now.
    fn replace_drawing(
        &self,
        path: &str,
        kind: &str,
        bytes: &[u8],
        opened: NoteStat,
    ) -> Result<NoteStat, String>;
    fn write_note(&self, path: &str, content: &str) -> Result<(), String>;
    /// Save a note and give its file these times, where the system can.
    fn write_note_at(&self, path: &str, content: &str, times: &FileTimes) -> Result<(), String>;
    /// Save a new note; false when something already has that name, which is left alone.
    fn create_note(&self, path: &str, content: &str) -> Result<bool, String>;
    /// A vault-root folder in any letter case, created when missing; returns its real name.
    fn ensure_folder(&self, name: &str) -> Result<String, String>;
    fn stat(&self, path: &str) -> Result<NoteStat, String>;
    /// Whether a note's file is marked read-only.
    fn is_read_only(&self, path: &str) -> Result<bool, String>;
    /// When a note's file was made and last changed, as far as the system tells.
    fn file_times(&self, path: &str) -> Result<FileTimes, String>;
    /// Whether renaming `from` to `to` would replace another file.
    fn is_taken(&self, from: &str, to: &str) -> bool;
    fn rename_note(&self, from: &str, to: &str) -> Result<(), String>;
    /// Delete a note, returning its text for Undo.
    fn delete_note(&self, path: &str) -> Result<String, String>;
}

/// A vault on the local file system (Windows, and desktop in general).
pub struct FsVault {
    root: PathBuf,
}

impl FsVault {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, String> {
        let root = root.into();
        if !root.is_dir() {
            return Err(format!("not a directory: {}", root.display()));
        }
        Ok(Self { root })
    }
}

impl VaultStorage for FsVault {
    fn list_notes(&self) -> Result<Vec<NoteEntry>, String> {
        vault::list_notes(&self.root)
    }

    fn list_bases(&self) -> Result<Vec<NoteEntry>, String> {
        vault::list_bases(&self.root)
    }

    fn list_canvases(&self) -> Result<Vec<NoteEntry>, String> {
        vault::list_canvases(&self.root)
    }

    fn read_note(&self, path: &str) -> Result<String, String> {
        vault::read_note(&self.root, path)
    }

    fn read_image(&self, path: &str) -> Result<Vec<u8>, String> {
        vault::read_image(&self.root, path)
    }

    fn create_drawing(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        vault::create_drawing(&self.root, path, bytes)
    }

    fn list_drawings(&self) -> Result<Vec<NoteEntry>, String> {
        vault::list_drawings(&self.root)
    }

    fn read_drawing(&self, path: &str) -> Result<Vec<u8>, String> {
        vault::read_drawing(&self.root, path)
    }

    fn drawing_stat(&self, path: &str) -> Result<NoteStat, String> {
        vault::drawing_stat(&self.root, path)
    }

    fn replace_drawing(
        &self,
        path: &str,
        kind: &str,
        bytes: &[u8],
        opened: NoteStat,
    ) -> Result<NoteStat, String> {
        vault::replace_drawing(&self.root, path, kind, bytes, opened)
    }

    fn write_note(&self, path: &str, content: &str) -> Result<(), String> {
        vault::write_note(&self.root, path, content)
    }

    fn write_note_at(&self, path: &str, content: &str, times: &FileTimes) -> Result<(), String> {
        vault::write_note_at(&self.root, path, content, times)
    }

    fn create_note(&self, path: &str, content: &str) -> Result<bool, String> {
        vault::create_note(&self.root, path, content)
    }

    fn ensure_folder(&self, name: &str) -> Result<String, String> {
        vault::ensure_folder(&self.root, name)
    }

    fn is_taken(&self, from: &str, to: &str) -> bool {
        vault::is_taken(&self.root, from, to)
    }

    fn rename_note(&self, from: &str, to: &str) -> Result<(), String> {
        vault::rename_note(&self.root, from, to)
    }

    fn delete_note(&self, path: &str) -> Result<String, String> {
        vault::delete_note(&self.root, path)
    }

    fn is_read_only(&self, path: &str) -> Result<bool, String> {
        let meta =
            std::fs::metadata(vault::resolve(&self.root, path)?).map_err(|e| e.to_string())?;
        Ok(meta.permissions().readonly())
    }

    fn file_times(&self, path: &str) -> Result<FileTimes, String> {
        let meta =
            std::fs::metadata(vault::resolve(&self.root, path)?).map_err(|e| e.to_string())?;
        Ok(FileTimes {
            made: meta.created().ok(),
            modified: meta.modified().ok(),
        })
    }

    fn stat(&self, path: &str) -> Result<NoteStat, String> {
        let meta =
            std::fs::metadata(vault::resolve(&self.root, path)?).map_err(|e| e.to_string())?;
        Ok(NoteStat {
            size: meta.len(),
            modified_ms: vault::modified_ms(&meta),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn fs_vault_works_through_the_trait() {
        let dir =
            std::env::temp_dir().join(format!("foxnotes-test-{}-storage", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".obsidian")).unwrap();
        let store: Box<dyn VaultStorage> = Box::new(FsVault::new(&dir).unwrap());

        store.write_note("Inbox.md", "hello").unwrap();
        assert_eq!(store.read_note("Inbox.md").unwrap(), "hello");
        assert_eq!(store.stat("Inbox.md").unwrap().size, 5);
        assert!(store.stat("Inbox.md").unwrap().modified_ms > 0);
        assert_eq!(store.list_notes().unwrap().len(), 1);
        assert!(store.read_note(".obsidian/app.md").is_err());
        assert!(store.stat("Missing.md").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_folder_is_not_a_vault() {
        assert!(FsVault::new(std::env::temp_dir().join("foxnotes-no-such-vault")).is_err());
    }
}
