//! Vault file rules: which paths FoxNotes may touch, listing notes, and atomic save.
//! Ported from the first scaffold.
//! Step 2 puts these behind the `VaultStorage` trait (std::fs on Windows, SAF on Android).

use crate::picture::is_stamp;
use crate::storage::{FileTimes, NoteStat};
use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteEntry {
    /// Vault-relative path with `/` separators, e.g. `Projects/Roadmap.md`.
    pub path: String,
    /// File name without `.md`.
    pub name: String,
    pub size: u64,
    /// Last modified time in milliseconds since 1970.
    pub modified_ms: u64,
    /// When the file was made, the same way; 0 if the system cannot say.
    #[serde(skip)]
    pub made_ms: u64,
}

/// Modified time in milliseconds since 1970 (0 if the system cannot say).
pub fn modified_ms(meta: &fs::Metadata) -> u64 {
    since_1970(meta.modified())
}

fn since_1970(time: std::io::Result<std::time::SystemTime>) -> u64 {
    time.ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn is_hidden(name: &OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

fn has_extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// Every `.md` note in the vault, sorted case-insensitively by path.
/// Hidden folders (`.obsidian/`, `.git/`, `.trash/`) are never entered.
pub fn list_notes(vault: &Path) -> Result<Vec<NoteEntry>, String> {
    list_files(vault, "md")
}

/// Every `.base` view file in the vault, the same way as `list_notes`.
pub fn list_bases(vault: &Path) -> Result<Vec<NoteEntry>, String> {
    list_files(vault, "base")
}

/// Every `.canvas` moodboard (JSON Canvas) in the vault, the same way as `list_notes`.
pub fn list_canvases(vault: &Path) -> Result<Vec<NoteEntry>, String> {
    list_files(vault, "canvas")
}

/// Every `.psd` drawing in the vault, the same way as `list_notes`.
pub fn list_drawings(vault: &Path) -> Result<Vec<NoteEntry>, String> {
    list_files(vault, "psd")
}

fn list_files(vault: &Path, ext: &str) -> Result<Vec<NoteEntry>, String> {
    list(vault, |path| has_extension(path, ext))
}

/// Every visible file in the vault, the same way as `list_notes`.
pub fn list_all(vault: &Path) -> Result<Vec<NoteEntry>, String> {
    list(vault, |_| true)
}

fn list(vault: &Path, wanted: impl Fn(&Path) -> bool) -> Result<Vec<NoteEntry>, String> {
    if !vault.is_dir() {
        return Err(format!("not a directory: {}", vault.display()));
    }
    let mut out = Vec::new();
    let mut dirs = vec![vault.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            // Only the vault itself must be readable; a subfolder that isn't is skipped.
            Err(e) if dir == vault => return Err(e.to_string()),
            Err(_) => continue,
        };
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name();
            if is_hidden(&name) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file() && wanted(&path) {
                let Ok(rel) = path.strip_prefix(vault) else {
                    continue;
                };
                // Size and date come with the folder listing, so no extra lookup per note.
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                out.push(NoteEntry {
                    path: rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/"),
                    name: path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    size: meta.len(),
                    modified_ms: modified_ms(&meta),
                    made_ms: since_1970(meta.created()),
                });
            }
        }
    }
    out.sort_by_key(|n| n.path.to_lowercase());
    Ok(out)
}

/// Every visible folder in the vault as a vault-relative path, sorted case-insensitively.
/// Links are left out, like in `list_files`.
pub fn list_folders(vault: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut dirs = vec![(vault.to_path_buf(), String::new())];
    while let Some((dir, parent)) = dirs.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if parent.is_empty() => return Err(e.to_string()),
            Err(_) => continue,
        };
        for entry in entries.filter_map(Result::ok) {
            if is_hidden(&entry.file_name()) || !entry.file_type().is_ok_and(|k| k.is_dir()) {
                continue;
            }
            // A name that isn't valid text can't be asked for again, so it isn't offered.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = if parent.is_empty() {
                name
            } else {
                format!("{parent}/{name}")
            };
            dirs.push((entry.path(), path.clone()));
            out.push(path);
        }
    }
    out.sort_by_key(|p| p.to_lowercase());
    Ok(out)
}

/// Turn a vault-relative path into a full path to a Markdown note.
/// Rejects absolute paths, `..`, hidden files and folders (so `.obsidian/` is never touched),
/// files other than `.md` notes and `.base` views, and links that lead outside the vault.
pub fn resolve(vault: &Path, path: &str) -> Result<PathBuf, String> {
    resolve_with(vault, path, &["md", "base", "canvas"])
}

/// Image types a note can show (covers, embeds). Read-only: nothing writes them.
pub const IMAGES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp"];

/// `resolve`, allowing only the given extensions.
pub fn resolve_with(vault: &Path, path: &str, exts: &[&str]) -> Result<PathBuf, String> {
    let rel = visible(path)?;
    if !exts.iter().any(|e| has_extension(rel, e)) {
        return Err(format!("only {} files can be opened here", exts.join(", ")));
    }
    inside(vault, rel)
}

/// Turn a vault-relative path into the full path of an existing folder, as it is spelled on
/// disk. The same rules as for notes; a folder reached through a link is refused.
pub fn resolve_folder(vault: &Path, path: &str) -> Result<PathBuf, String> {
    let root = fs::canonicalize(vault).map_err(|e| e.to_string())?;
    let full = inside(vault, visible(path)?)?;
    let through_link = full
        .ancestors()
        .take_while(|p| *p != root)
        .any(Path::is_symlink);
    if through_link || !full.is_dir() {
        return Err(format!("{path} is not a folder in the vault"));
    }
    fs::canonicalize(&full).map_err(|e| e.to_string())
}

/// A vault-relative path without `..`, a drive, or hidden names.
fn visible(path: &str) -> Result<&Path, String> {
    let rel = Path::new(path);
    if path.is_empty() || rel.is_absolute() {
        return Err("invalid path".into());
    }
    let only_visible_names = rel.components().all(|c| match c {
        Component::Normal(s) => !is_hidden(s),
        _ => false,
    });
    if !only_visible_names {
        return Err("invalid path".into());
    }
    Ok(rel)
}

/// The full path, refused when a link leads it outside the vault.
fn inside(vault: &Path, rel: &Path) -> Result<PathBuf, String> {
    let root = fs::canonicalize(vault).map_err(|e| e.to_string())?;
    let full = root.join(rel);
    // The note may not exist yet, so check the deepest part that does.
    let anchor = if full.exists() {
        full.clone()
    } else {
        full.parent().ok_or("invalid path")?.to_path_buf()
    };
    let canon = fs::canonicalize(&anchor).map_err(|e| e.to_string())?;
    if !canon.starts_with(&root) {
        return Err("path escapes vault".into());
    }
    Ok(full)
}

/// An image's bytes, for covers. Only image types, never hidden folders.
pub fn read_image(vault: &Path, path: &str) -> Result<Vec<u8>, String> {
    fs::read(resolve_with(vault, path, IMAGES)?).map_err(|e| e.to_string())
}

pub fn read_note(vault: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(resolve(vault, path)?).map_err(|e| match e.kind() {
        std::io::ErrorKind::InvalidData => not_utf8(path),
        _ => e.to_string(),
    })
}

fn not_utf8(path: &str) -> String {
    format!(
        "{path} isn't saved as UTF-8 text, so FoxNotes can't read it. In Notepad, use Save as and pick the encoding UTF-8."
    )
}

/// The vault-root folder called `name` in any letter case, created when missing. Returns its
/// name as it is on disk.
pub fn ensure_folder(vault: &Path, name: &str) -> Result<String, String> {
    find_or_make_folder(vault, name).map(|(found, _)| found)
}

/// `ensure_folder`, also telling whether this call created the folder.
pub fn find_or_make_folder(vault: &Path, name: &str) -> Result<(String, bool), String> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) {
        return Err("invalid folder name".into());
    }
    let folders: Vec<String> = fs::read_dir(vault)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.eq_ignore_ascii_case(name))
        .collect();
    // The exact name wins where the disk keeps both (Android).
    if let Some(found) = folders.iter().find(|n| *n == name).or(folders.first()) {
        return Ok((found.clone(), false));
    }
    fs::create_dir(vault.join(name)).map_err(|e| e.to_string())?;
    Ok((name.to_string(), true))
}

/// Save a note without ever leaving a half-written file: write a hidden temp file next to it,
/// flush it to disk, then rename it over the note. A file that isn't UTF-8 is never replaced:
/// another program can have saved it that way while the note was open here.
pub fn write_note(vault: &Path, path: &str, content: &str) -> Result<(), String> {
    replace_note(vault, path, content, None)
}

/// `write_note`, giving the file these times, as if nothing was written now. The times are set
/// before the file takes the note's place, so the note never has others.
pub fn write_note_at(
    vault: &Path,
    path: &str,
    content: &str,
    times: &FileTimes,
) -> Result<(), String> {
    let mut set = fs::FileTimes::new();
    if let Some(modified) = times.modified {
        set = set.set_modified(modified);
    }
    #[cfg(windows)]
    if let Some(made) = times.made {
        use std::os::windows::fs::FileTimesExt;
        set = set.set_created(made);
    }
    replace_note(vault, path, content, Some(set))
}

fn replace_note(
    vault: &Path,
    path: &str,
    content: &str,
    times: Option<fs::FileTimes>,
) -> Result<(), String> {
    let full = resolve(vault, path)?;
    if fs::read_to_string(&full).is_err_and(|e| e.kind() == std::io::ErrorKind::InvalidData) {
        return Err(not_utf8(path));
    }
    write_file(full, content.as_bytes(), times)
}

/// Save a new note. Returns false, and changes nothing, when something already has that name, also
/// when another program makes it at the same moment.
pub fn create_note(vault: &Path, path: &str, content: &str) -> Result<bool, String> {
    let full = resolve(vault, path)?;
    let mut file = match fs::File::create_new(&full) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        // Windows says "access denied" for some of them, such as a folder.
        Err(_) if full.exists() => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    let written = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written {
        let _ = fs::remove_file(&full);
        return Err(e.to_string());
    }
    Ok(true)
}

/// Save a new drawing file (flattened PNG, layered PSD) or moodboard picture. Never overwrites.
pub fn create_drawing(vault: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let full = resolve_with(vault, path, &["png", "psd", "jpg", "jpeg", "gif", "webp"])?;
    if full.exists() {
        return Err(format!("{path} already exists"));
    }
    write_file(full, bytes, None)
}

/// The largest PSD that is opened. It has to fit in memory a few times over.
const MAX_DRAWING: u64 = 200 * 1024 * 1024;

/// The full path of an existing `.psd`. Refused when it is a link, or when a linked folder on the
/// way leads to a hidden one.
fn drawing_file(vault: &Path, path: &str) -> Result<(PathBuf, fs::Metadata), String> {
    let full = resolve_with(vault, path, &["psd"])?;
    let meta = fs::symlink_metadata(&full).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("{path} no longer exists"),
        _ => e.to_string(),
    })?;
    if !meta.is_file() {
        return Err(format!("{path} is not a file"));
    }
    let root = fs::canonicalize(vault).map_err(|e| e.to_string())?;
    let real = fs::canonicalize(&full).map_err(|e| e.to_string())?;
    let real = real.strip_prefix(&root).map_err(|e| e.to_string())?;
    if real.iter().any(is_hidden) {
        return Err("invalid path".into());
    }
    Ok((full, meta))
}

fn stat_of(meta: &fs::Metadata) -> NoteStat {
    NoteStat {
        size: meta.len(),
        modified_ms: modified_ms(meta),
    }
}

pub fn drawing_stat(vault: &Path, path: &str) -> Result<NoteStat, String> {
    drawing_file(vault, path).map(|(_, meta)| stat_of(&meta))
}

pub fn read_drawing(vault: &Path, path: &str) -> Result<Vec<u8>, String> {
    let (full, meta) = drawing_file(vault, path)?;
    if meta.len() > MAX_DRAWING {
        return Err("it is larger than 200 MB".into());
    }
    fs::read(full).map_err(|e| e.to_string())
}

/// Whether FoxNotes gave the file its name: `Drawing YYYY-MM-DD HHMMSS.psd`.
fn is_drawing_name(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|n| n.strip_prefix("Drawing "))
        .and_then(|n| n.strip_suffix(".psd"))
        .is_some_and(is_stamp)
}

/// Save a drawing over itself: the `psd` at `path`, or the `png` of the same name beside it, which
/// is created when missing. Only a drawing with FoxNotes' own name, and only while its PSD is the
/// one `opened` describes, so work from another program is never replaced. Returns what the PSD is
/// now.
pub fn replace_drawing(
    vault: &Path,
    path: &str,
    kind: &str,
    bytes: &[u8],
    opened: NoteStat,
) -> Result<NoteStat, String> {
    let signature: &[u8] = match kind {
        "psd" => b"8BPS",
        "png" => b"\x89PNG\r\n\x1a\n",
        _ => return Err("invalid drawing".into()),
    };
    if !bytes.starts_with(signature) {
        return Err("invalid drawing".into());
    }
    let (psd, meta) = drawing_file(vault, path)?;
    if !psd.file_name().is_some_and(is_drawing_name) {
        return Err(format!("{path} was not made by FoxNotes"));
    }
    if stat_of(&meta) != opened {
        return Err(format!("{path} was changed in another program"));
    }
    let target = psd.with_extension(kind);
    match fs::symlink_metadata(&target) {
        Ok(meta) if meta.is_file() && !meta.permissions().readonly() => {
            let mut start = vec![0; signature.len()];
            let read = fs::File::open(&target).and_then(|mut f| f.read_exact(&mut start));
            if read.is_err() || start != signature {
                return Err(format!("the {kind} file there is not a {kind} picture"));
            }
        }
        Ok(_) => return Err(format!("the {kind} file there can't be replaced")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    write_file(target, bytes, None)?;
    drawing_stat(vault, path)
}

/// Write through a hidden temp file, flushed, then renamed into place.
fn write_file(full: PathBuf, content: &[u8], times: Option<fs::FileTimes>) -> Result<(), String> {
    let dir = full.parent().ok_or("invalid path")?;
    let file_name = full.file_name().ok_or("invalid path")?.to_string_lossy();
    let tmp = dir.join(format!(".{file_name}.foxnotes.tmp"));
    let written = fs::File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(content)?;
            if let Some(times) = times {
                f.set_times(times)?;
            }
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, &full));
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

/// The path a note gets when renamed to `name` (no `.md`), staying in its folder.
/// Refuses names that are empty, hidden, or use characters Windows or Android forbid.
pub fn renamed_path(from: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
    {
        return Err(format!("\"{name}\" can't be a note name"));
    }
    Ok(match from.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{name}.md"),
        None => format!("{name}.md"),
    })
}

/// Whether renaming `from` to `to` would replace another file. The disk decides: some letters look
/// equal in lower case (`K` and the Kelvin sign) but are different files on Windows.
pub fn is_taken(vault: &Path, from: &str, to: &str) -> bool {
    let (Ok(src), Ok(dst)) = (resolve(vault, from), resolve(vault, to)) else {
        return false; // The rename itself refuses these paths.
    };
    let same_file = || {
        crate::links::same_name(from, to)
            && matches!((src.canonicalize(), dst.canonicalize()), (Ok(a), Ok(b)) if a == b)
    };
    dst.exists() && !same_file()
}

/// Rename a note within its folder. Refuses to replace another note; a change of case only
/// (`note` to `Note`) is allowed, since Windows sees those as the same file.
pub fn rename_note(vault: &Path, from: &str, to: &str) -> Result<(), String> {
    let (src, dst) = (resolve(vault, from)?, resolve(vault, to)?);
    if !src.is_file() {
        return Err(format!("{from} no longer exists"));
    }
    if is_taken(vault, from, to) {
        return Err(format!("{to} already exists"));
    }
    fs::rename(&src, &dst).map_err(|e| e.to_string())
}

/// Delete a note and return its text, so the caller can offer Undo by writing it back.
/// shortcut: removes the file outright, no system recycle bin; file recovery snapshots cover it later.
pub fn delete_note(vault: &Path, path: &str) -> Result<String, String> {
    let text = read_note(vault, path)?;
    fs::remove_file(resolve(vault, path)?).map_err(|e| e.to_string())?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_subfolder_that_cannot_be_read_is_skipped() {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
        let base =
            std::env::temp_dir().join(format!("foxnotes-test-{}-locked-dir", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("shut")).unwrap();
        fs::write(base.join("a.md"), "one").unwrap();
        fs::write(base.join("shut/b.md"), "two").unwrap();
        let lock = fs::File::options()
            .read(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(base.join("shut"))
            .unwrap();
        assert!(fs::read_dir(base.join("shut")).is_err());
        let notes: Vec<_> = list_notes(&base).unwrap();
        assert_eq!(notes.iter().map(|n| &n.path).collect::<Vec<_>>(), ["a.md"]);
        assert_eq!(list_folders(&base).unwrap(), ["shut"]);
        drop(lock);
        assert_eq!(list_notes(&base).unwrap().len(), 2);
        let _ = fs::remove_dir_all(&base);
    }

    fn temp_vault(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("foxnotes-test-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".obsidian")).unwrap();
        fs::create_dir_all(dir.join("Projects")).unwrap();
        dir
    }

    #[test]
    fn drawings_are_listed_and_read_within_limits() {
        let v = temp_vault("drawings");
        fs::write(v.join("Projects/Logo.PSD"), "8BPS1").unwrap();
        fs::write(v.join("a.psd"), "8BPS").unwrap();
        fs::write(v.join("a.png"), "x").unwrap();
        fs::write(v.join(".obsidian/b.psd"), "8BPS").unwrap();
        let paths: Vec<_> = list_drawings(&v).unwrap();
        assert_eq!(
            paths.iter().map(|d| &d.path).collect::<Vec<_>>(),
            ["a.psd", "Projects/Logo.PSD"]
        );
        assert_eq!(read_drawing(&v, "Projects/Logo.PSD").unwrap(), b"8BPS1");
        assert_eq!(drawing_stat(&v, "a.psd").unwrap().size, 4);
        for bad in [
            "a.png",
            ".obsidian/b.psd",
            "../a.psd",
            "C:/a.psd",
            "none.psd",
        ] {
            assert!(read_drawing(&v, bad).is_err(), "{bad}");
            assert!(drawing_stat(&v, bad).is_err(), "{bad}");
        }
        // Sparse, so nothing this large is written.
        let big = fs::File::create(v.join("big.psd")).unwrap();
        big.set_len(MAX_DRAWING + 1).unwrap();
        drop(big);
        assert!(read_drawing(&v, "big.psd").unwrap_err().contains("200 MB"));
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn a_drawing_is_replaced_only_when_it_is_ours_and_unchanged() {
        const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnew";
        let v = temp_vault("replace");
        let path = "Projects/Drawing 2026-12-29 101500.psd";
        let png = v.join("Projects/Drawing 2026-12-29 101500.png");
        let on_disk = || fs::read(v.join(path)).unwrap();
        fs::write(v.join(path), "8BPSold").unwrap();
        let first = drawing_stat(&v, path).unwrap();

        // In its own folder, and the missing picture is made beside it.
        let saved = replace_drawing(&v, path, "psd", b"8BPSnewer", first).unwrap();
        assert_eq!(saved.size, 9);
        assert_eq!(on_disk(), b"8BPSnewer");
        assert_eq!(
            replace_drawing(&v, path, "png", PNG, saved).unwrap(),
            saved,
            "a picture does not change the PSD's version"
        );
        assert_eq!(fs::read(&png).unwrap(), PNG);
        assert_eq!(fs::read_dir(v.join("Projects")).unwrap().count(), 2);

        // Not from an older version, for neither file.
        for (kind, bytes) in [("psd", &b"8BPSx"[..]), ("png", PNG)] {
            let err = replace_drawing(&v, path, kind, bytes, first).unwrap_err();
            assert!(err.contains("changed in another program"), "{err}");
        }
        // The same size at another time is a change too.
        let file = fs::File::options().write(true).open(v.join(path)).unwrap();
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(9))
            .unwrap();
        drop(file);
        assert!(replace_drawing(&v, path, "psd", b"8BPSx", saved).is_err());
        let now = drawing_stat(&v, path).unwrap();

        // Wrong bytes, and wrong bytes already there.
        assert!(replace_drawing(&v, path, "psd", PNG, now).is_err());
        assert!(replace_drawing(&v, path, "png", b"8BPSx", now).is_err());
        assert!(replace_drawing(&v, path, "md", b"8BPSx", now).is_err());
        fs::write(&png, "notes").unwrap();
        assert!(replace_drawing(&v, path, "png", PNG, now).is_err());
        assert_eq!(fs::read(&png).unwrap(), b"notes");
        assert_eq!(on_disk(), b"8BPSnewer");
        fs::write(v.join(path), "text").unwrap();
        let now = drawing_stat(&v, path).unwrap();
        assert!(replace_drawing(&v, path, "psd", b"8BPSx", now).is_err());
        assert_eq!(on_disk(), b"text");

        // Not a missing file, and not a name that FoxNotes doesn't give.
        fs::remove_file(v.join(path)).unwrap();
        let err = replace_drawing(&v, path, "psd", b"8BPSx", now).unwrap_err();
        assert!(err.contains("no longer exists"), "{err}");
        assert!(!v.join(path).exists());
        for name in [
            "Logo.psd",
            "Drawing 1.psd",
            "Drawing 2026-12-29 101500 2.psd",
            "Drawing 2026-12-29 101500.PSD",
            ".obsidian/Drawing 2026-12-29 101500.psd",
        ] {
            fs::write(v.join(name), "8BPSold").unwrap();
            let now = fs::metadata(v.join(name)).unwrap();
            assert!(
                replace_drawing(&v, name, "psd", b"8BPSx", stat_of(&now)).is_err(),
                "{name}"
            );
            assert_eq!(fs::read(v.join(name)).unwrap(), b"8BPSold", "{name}");
            fs::remove_file(v.join(name)).unwrap();
        }
        assert!(
            replace_drawing(&v, "../Drawing 2026-12-29 101500.psd", "psd", b"8BPSx", now).is_err()
        );
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn path_rules() {
        let v = temp_vault("rules");
        assert!(resolve(&v, "Note.md").is_ok());
        assert!(resolve(&v, "Projects/Roadmap.md").is_ok());
        assert!(resolve(&v, "notes..v2.md").is_ok());
        assert!(resolve(&v, "Books.base").is_ok());
        assert!(resolve(&v, "notes.txt").is_err());
        assert!(
            resolve(&v, "cover.png").is_err(),
            "notes paths never reach images"
        );
        assert!(resolve_with(&v, "cover.PNG", IMAGES).is_ok());
        assert!(resolve_with(&v, ".obsidian/x.png", IMAGES).is_err());
        assert!(resolve(&v, "Projects/UPPER.MD").is_ok());
        assert!(resolve(&v, "../outside.md").is_err());
        assert!(resolve(&v, "Projects/../../outside.md").is_err());
        assert!(resolve(&v, ".obsidian/workspace.json").is_err());
        assert!(resolve(&v, ".obsidian/x.md").is_err());
        assert!(resolve(&v, "Projects/image.png").is_err());
        assert!(resolve(&v, "").is_err());
        assert!(resolve(&v, "C:/Windows/x.md").is_err());
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn folders_are_listed_and_resolved_without_hidden_ones() {
        let v = temp_vault("folders");
        fs::create_dir_all(v.join("archive/Žiema 🦊")).unwrap();
        fs::create_dir_all(v.join("Projects/.secret")).unwrap();
        fs::write(v.join("note.md"), "x").unwrap();
        assert_eq!(
            list_folders(&v).unwrap(),
            ["archive", "archive/Žiema 🦊", "Projects"]
        );
        assert!(resolve_folder(&v, "archive/Žiema 🦊").is_ok());
        for bad in [
            "",
            ".",
            "..",
            "../x",
            ".obsidian",
            "Projects/.secret",
            "note.md",
            "missing",
        ] {
            assert!(resolve_folder(&v, bad).is_err(), "should be refused: {bad}");
        }
        fs::remove_dir_all(&v).unwrap();
    }

    #[test]
    fn write_then_read_and_list() {
        let v = temp_vault("io");
        write_note(&v, "Projects/Roadmap.md", "# Hi").unwrap();
        write_note(&v, "Projects/Roadmap.md", "# Hi again").unwrap();
        write_note(&v, "b.md", "b").unwrap();
        assert_eq!(read_note(&v, "Projects/Roadmap.md").unwrap(), "# Hi again");
        fs::write(v.join(".obsidian/hidden.md"), "x").unwrap();
        fs::write(v.join("Projects/picture.png"), "x").unwrap();
        let notes = list_notes(&v).unwrap();
        let paths: Vec<_> = notes.iter().map(|n| n.path.as_str()).collect();
        assert_eq!(paths, vec!["b.md", "Projects/Roadmap.md"]);
        assert_eq!(notes[1].name, "Roadmap");
        let leftovers: Vec<_> = fs::read_dir(v.join("Projects"))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".foxnotes.tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp file left behind");
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn writing_outside_the_rules_fails_and_leaves_nothing() {
        let v = temp_vault("deny");
        assert!(write_note(&v, ".obsidian/app.md", "x").is_err());
        assert!(!v.join(".obsidian/app.md").exists());
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn delete_returns_the_text_and_removes_the_file() {
        let dir = std::env::temp_dir().join(format!("foxnotes-test-{}-delete", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        write_note(&dir, "a.md", "keep me").unwrap();
        assert_eq!(delete_note(&dir, "a.md").unwrap(), "keep me");
        assert!(!dir.join("a.md").exists());
        assert!(delete_note(&dir, "a.md").is_err(), "already gone");
        assert!(delete_note(&dir, ".obsidian/app.md").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_rules() {
        assert_eq!(renamed_path("a.md", "B").unwrap(), "B.md");
        assert_eq!(
            renamed_path("Projects/a.md", " Plan ").unwrap(),
            "Projects/Plan.md"
        );
        for bad in ["", "  ", ".hidden", "a/b", "a:b", "what?"] {
            assert!(
                renamed_path("a.md", bad).is_err(),
                "{bad:?} should be refused"
            );
        }
        let dir = temp_vault("rename");
        write_note(&dir, "a.md", "one").unwrap();
        write_note(&dir, "b.md", "two").unwrap();
        assert!(
            rename_note(&dir, "a.md", "b.md").is_err(),
            "never replaces another note"
        );
        assert_eq!(read_note(&dir, "b.md").unwrap(), "two");
        rename_note(&dir, "a.md", "c.md").unwrap();
        assert_eq!(read_note(&dir, "c.md").unwrap(), "one");
        assert!(read_note(&dir, "a.md").is_err());
        rename_note(&dir, "c.md", "C.md").unwrap();
        write_note(&dir, "\u{212a}.md", "kelvin").unwrap();
        write_note(&dir, "k.md", "letter").unwrap();
        assert!(
            rename_note(&dir, "k.md", "\u{212a}.md").is_err(),
            "equal in lower case, but another file"
        );
        assert_eq!(read_note(&dir, "\u{212a}.md").unwrap(), "kelvin");
        assert!(rename_note(&dir, "missing.md", "d.md").is_err());
        assert!(rename_note(&dir, "b.md", ".obsidian/b.md").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
