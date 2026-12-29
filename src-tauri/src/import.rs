//! Import: copies a folder, or text files, into the vault. The originals are only read, nothing in
//! the vault is ever replaced, and an import that fails leaves nothing visible behind: files are
//! written under a hidden name and get their real one at the end.

use crate::dates::{Change, Dating, dated};
use crate::export::{self, Found};
use crate::vault;
use std::collections::HashSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Imported {
    /// Where the files went, relative to the vault.
    pub folder: String,
    pub files: u64,
    /// Links and junctions, which are not followed.
    pub links: u64,
}

/// Copy the folder `source`, with everything visible in it, to a new folder at the top of the
/// vault, named like it.
pub fn import_folder(vault: &Path, source: &Path) -> Result<Imported, String> {
    import_folder_with(vault, source, |path| fs::File::open(path))
}

/// `import_folder`, with the way files are opened supplied, so tests can make one fail.
fn import_folder_with<R: Read>(
    vault: &Path,
    source: &Path,
    open: impl Fn(&Path) -> io::Result<R>,
) -> Result<Imported, String> {
    let root = vault_root(vault)?;
    // As it was picked: for a link that is the link's own name.
    let name = source
        .file_name()
        .ok_or("this is a whole drive; pick a folder in it")?
        .to_str()
        .ok_or("the folder's name isn't valid text")?;
    let source = fs::canonicalize(source).map_err(|e| format!("couldn't read {name}: {e}"))?;
    let parent = source
        .parent()
        .ok_or("this is a whole drive; pick a folder in it")?;
    if name.starts_with('.') || source.file_name().is_some_and(vault::is_hidden) {
        return Err(format!(
            "{name} is a hidden folder, and those aren't imported"
        ));
    }
    if source == root {
        return Err("this folder is the open vault".into());
    }
    if source.starts_with(&root) {
        return Err(format!("{name} is already in the vault"));
    }
    if root.starts_with(&source) {
        return Err(format!("the open vault is inside {name}"));
    }
    if !source.is_dir() {
        return Err(format!("{name} is not a folder"));
    }

    let found = export::walk(parent, source.clone(), None)?;
    if found.files.is_empty() {
        return Err(format!("there is nothing to import in {name}"));
    }
    let (tmp, ()) = fresh(&root, |path| fs::create_dir(path)).map_err(cant_write)?;
    let placed = copy_all(&found, &source, &tmp, open)
        .and_then(|()| place(&tmp, &root, name, "").map_err(cant_write));
    match placed {
        Ok(folder) => Ok(Imported {
            folder,
            files: found.files.len() as u64,
            links: found.links,
        }),
        Err(e) => {
            let _ = patiently(|| fs::remove_dir_all(&tmp));
            Err(e)
        }
    }
}

/// Save each `.txt` file as a new note in the vault's inbox folder, with its dates when there is a
/// `dating`.
pub fn import_texts(
    vault: &Path,
    files: &[PathBuf],
    dating: Option<&Dating>,
) -> Result<Imported, String> {
    import_texts_with(vault, files, |file, text| {
        file.write_all(dated(text.to_owned(), dating, Change::New).as_bytes())
    })
}

/// `import_texts`, with the way a note is written supplied, so tests can make one fail.
fn import_texts_with(
    vault: &Path,
    files: &[PathBuf],
    write: impl Fn(&mut fs::File, &str) -> io::Result<()>,
) -> Result<Imported, String> {
    let root = vault_root(vault)?;
    if files.is_empty() {
        return Err("there is nothing to import".into());
    }
    // Read everything first, so a bad file stops the import before anything is written.
    let notes = files
        .iter()
        .map(|file| read_text(&root, file))
        .collect::<Result<Vec<_>, _>>()?;

    let (folder, created) = vault::find_or_make_folder(&root, "inbox")?;
    let written = vault::resolve_folder(&root, &folder).and_then(|inbox| {
        let mut written = Vec::new();
        for (name, text) in &notes {
            match save_note(&inbox, name, |file| write(file, text)) {
                Ok(note) => written.push(inbox.join(note)),
                Err(e) => {
                    for note in &written {
                        let _ = patiently(|| fs::remove_file(note));
                    }
                    return Err(format!("couldn't save {name}.md: {e}"));
                }
            }
        }
        Ok(())
    });
    if let Err(e) = written {
        if created {
            // Only removes an empty folder.
            let _ = patiently(|| fs::remove_dir(root.join(&folder)));
        }
        return Err(e);
    }
    Ok(Imported {
        folder,
        files: notes.len() as u64,
        links: 0,
    })
}

pub fn vault_root(vault: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(vault).map_err(|e| format!("couldn't read the vault: {e}"))
}

pub fn cant_write(e: io::Error) -> String {
    format!("couldn't write to the vault: {e}")
}

/// Copy everything found in `source` into the empty folder `target`.
fn copy_all<R: Read>(
    found: &Found,
    source: &Path,
    target: &Path,
    open: impl Fn(&Path) -> io::Result<R>,
) -> Result<(), String> {
    let place_of = |path: &Path| {
        path.strip_prefix(source)
            .map(|rel| target.join(rel))
            .map_err(|e| e.to_string())
    };
    for (name, path) in &found.folders {
        // The first one is `source` itself, whose copy is `target`.
        if path != source {
            fs::create_dir(place_of(path)?).map_err(|e| format!("couldn't copy {name}: {e}"))?;
        }
    }
    let mut buffer = vec![0; 64 * 1024];
    for (name, path) in &found.files {
        copy_file(name, path, &place_of(path)?, &open, &mut buffer)?;
    }
    // Last, because adding files changes a folder's time. Not worth failing for.
    for (_, path) in &found.folders {
        if let Ok(time) = fs::metadata(path).and_then(|meta| meta.modified()) {
            let _ = set_folder_time(&place_of(path)?, time);
        }
    }
    Ok(())
}

/// Not `fs::copy`: that also copies "read-only", and a note must stay editable.
fn copy_file<R: Read>(
    name: &str,
    from: &Path,
    to: &Path,
    open: impl Fn(&Path) -> io::Result<R>,
    buffer: &mut [u8],
) -> Result<(), String> {
    let cant_read = |e: io::Error| format!("couldn't read {name}: {e}");
    let cant_copy = |e: io::Error| format!("couldn't copy {name}: {e}");
    let mut original = open(from).map_err(cant_read)?;
    let meta = fs::metadata(from).map_err(cant_read)?;
    let mut copy = fs::File::create_new(to).map_err(cant_copy)?;
    let mut copied = 0;
    loop {
        let count = match original.read(buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(cant_read(e)),
        };
        copy.write_all(&buffer[..count]).map_err(cant_copy)?;
        copied += count as u64;
    }
    if copied < meta.len() || copy.metadata().map_err(cant_copy)?.len() != copied {
        return Err(format!("couldn't copy all of {name}"));
    }
    meta.modified()
        .and_then(|time| copy.set_modified(time))
        .map_err(cant_copy)?;
    drop(copy);
    Ok(())
}

#[cfg(windows)]
fn set_folder_time(folder: &Path, time: SystemTime) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
    };
    fs::File::options()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(folder)?
        .set_modified(time)
}

#[cfg(not(windows))]
fn set_folder_time(folder: &Path, time: SystemTime) -> io::Result<()> {
    fs::File::open(folder)?.set_modified(time)
}

/// The name (without `.md`) and text of the note a `.txt` file becomes.
fn read_text(root: &Path, file: &Path) -> Result<(String, String), String> {
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("the name of {} isn't valid text", file.display()))?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    if !ext.eq_ignore_ascii_case("txt") {
        return Err(format!("{name} is not a .txt file"));
    }
    let cant_read = |e: io::Error| format!("couldn't read {name}: {e}");
    let full = fs::canonicalize(file).map_err(cant_read)?;
    if let Ok(rel) = full.strip_prefix(root)
        && rel.iter().any(vault::is_hidden)
    {
        return Err(format!("{name} is hidden in the vault"));
    }
    let bytes = fs::read(&full).map_err(cant_read)?;
    let text = decode(&bytes)
        .filter(|text| !text.contains('\0'))
        .ok_or_else(|| format!("{name} can't be read as text"))?;
    // A leading dot would hide the note.
    let stem = stem.trim_start_matches('.');
    let stem = if stem.trim().is_empty() {
        "Untitled"
    } else {
        stem
    };
    Ok((stem.to_string(), text))
}

fn decode(bytes: &[u8]) -> Option<String> {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let (pairs, rest) = bytes.as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|pair| unit(*pair)).collect();
        String::from_utf16(&units).ok().filter(|_| rest.is_empty())
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, text @ ..] => String::from_utf8(text.to_vec()).ok(),
        [0xFF, 0xFE, text @ ..] => utf16(text, u16::from_le_bytes),
        [0xFE, 0xFF, text @ ..] => utf16(text, u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => Some(text.to_string()),
            Err(_) => from_code_page(bytes, 0),
        },
    }
}

/// Text in one of Windows' old encodings; 0 is the one this PC uses for programs without Unicode.
#[cfg(windows)]
fn from_code_page(bytes: &[u8], page: u32) -> Option<String> {
    use windows_sys::Win32::Globalization::{MB_ERR_INVALID_CHARS, MultiByteToWideChar};
    let len = i32::try_from(bytes.len()).ok()?;
    let convert = |out: *mut u16, room: i32| {
        // SAFETY: `bytes` holds `len` bytes, and `out` has `room` units, or is null when `room`
        // is 0, which only asks for the length.
        let count = unsafe {
            MultiByteToWideChar(page, MB_ERR_INVALID_CHARS, bytes.as_ptr(), len, out, room)
        };
        (count > 0).then_some(count)
    };
    let room = convert(std::ptr::null_mut(), 0)?;
    let mut units = vec![0; usize::try_from(room).ok()?];
    convert(units.as_mut_ptr(), room)?;
    String::from_utf16(&units).ok()
}

#[cfg(not(windows))]
fn from_code_page(_: &[u8], _: u32) -> Option<String> {
    None
}

/// Write a new note called `name`, or `name 2` and so on, and return its file name.
fn save_note(
    dir: &Path,
    name: &str,
    write: impl Fn(&mut fs::File) -> io::Result<()>,
) -> io::Result<String> {
    let (tmp, mut file) = fresh(dir, |path| fs::File::create_new(path))?;
    let written = write(&mut file).and_then(|()| file.sync_all());
    drop(file);
    let placed = written.and_then(|()| place(&tmp, dir, name, ".md"));
    if placed.is_err() {
        let _ = patiently(|| fs::remove_file(&tmp));
    }
    placed
}

/// Make something new in `dir` under a hidden name that is free.
pub fn fresh<T>(dir: &Path, make: impl Fn(&Path) -> io::Result<T>) -> io::Result<(PathBuf, T)> {
    let mut n = 1;
    loop {
        let path = dir.join(format!(".foxnotes-import-{n}.tmp"));
        match make(&path) {
            Ok(made) => return Ok((path, made)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Give `tmp` its real name in `dir`: `name`, or `name 2`, `name 3` and so on when taken in any
/// letter case. Returns that name.
fn place(tmp: &Path, dir: &Path, name: &str, ext: &str) -> io::Result<String> {
    let taken = fs::read_dir(dir)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().to_lowercase()))
        .collect::<io::Result<HashSet<_>>>()?;
    let mut n = 1;
    loop {
        let free = match n {
            1 => format!("{name}{ext}"),
            _ => format!("{name} {n}{ext}"),
        };
        n += 1;
        if taken.contains(&free.to_lowercase()) {
            continue;
        }
        match patiently(|| rename_new(tmp, &dir.join(&free))) {
            Ok(()) => return Ok(free),
            // Appeared since the listing, or the disk compares names in its own way.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// Rename, failing when `to` exists. `fs::rename` would replace a file or an empty folder.
#[cfg(windows)]
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both are zero-terminated and outlive the call.
    match unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// shortcut: checks first, so there is a tiny gap; use `renameat2` when Linux gets a release.
#[cfg(not(windows))]
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

/// Try again for about two seconds while Windows says "access denied" or "in use": virus
/// scanners, sync tools and our own watcher look into new files for a moment.
pub fn patiently<T>(work: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for wait in [20, 50, 100, 200, 500, 1000] {
        match work() {
            Err(e) if cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32)) => {
                std::thread::sleep(Duration::from_millis(wait));
            }
            done => return done,
        }
    }
    work()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::OpenVault;
    use std::time::UNIX_EPOCH;

    /// A folder holding a vault (`v`) and a folder to import (`Recipes`).
    fn temp(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("foxnotes-import-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (vault, source) = (dir.join("v"), dir.join("Recipes"));
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join(".obsidian/app.json"), "{}").unwrap();
        fs::write(vault.join("a.md"), "one").unwrap();
        fs::create_dir_all(source.join("Sriubos/tuščias")).unwrap();
        fs::write(source.join("soup.md"), "[[Šaltibarščiai 🦊]]").unwrap();
        fs::write(source.join("Sriubos/Šaltibarščiai 🦊.md"), "burokėliai").unwrap();
        fs::write(source.join("Sriubos/photo.png"), [0, 159, 255]).unwrap();
        (dir, vault, source)
    }

    /// Every path below `dir` with its content (folders have none), hidden ones too.
    fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
        let mut all = Vec::new();
        let mut dirs = vec![dir.to_path_buf()];
        while let Some(next) = dirs.pop() {
            for entry in fs::read_dir(next).unwrap() {
                let path = entry.unwrap().path();
                let rel = path.strip_prefix(dir).unwrap().to_str().unwrap();
                let rel = rel.replace('\\', "/");
                if path.is_dir() {
                    all.push((rel, None));
                    dirs.push(path);
                } else {
                    all.push((rel, Some(fs::read(&path).unwrap())));
                }
            }
        }
        all.sort();
        all
    }

    fn done(folder: &str, files: u64, links: u64) -> Imported {
        Imported {
            folder: folder.into(),
            files,
            links,
        }
    }

    fn write_all(dir: &Path, files: &[(&str, &[u8])]) -> Vec<PathBuf> {
        files
            .iter()
            .map(|(name, bytes)| {
                let path = dir.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(&path, bytes).unwrap();
                path
            })
            .collect()
    }

    #[test]
    fn a_folder_is_copied_whole_and_the_original_stays() {
        let (dir, vault, source) = temp("copy");
        let time = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        let soup = source.join("soup.md");
        fs::File::options()
            .write(true)
            .open(&soup)
            .and_then(|f| f.set_modified(time))
            .unwrap();
        set_folder_time(&source.join("Sriubos"), time).unwrap();
        let before = tree(&source);

        assert_eq!(import_folder(&vault, &source), Ok(done("Recipes", 3, 0)));
        assert_eq!(tree(&vault.join("Recipes")), before);
        assert_eq!(tree(&source), before);
        for path in ["soup.md", "Sriubos"] {
            let meta = fs::metadata(vault.join("Recipes").join(path)).unwrap();
            assert_eq!(meta.modified().unwrap(), time, "{path}");
        }
        assert_eq!(fs::read(vault.join("a.md")).unwrap(), b"one");
        assert_eq!(fs::read_dir(&vault).unwrap().count(), 3);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_read_only_file_can_be_edited_after_the_import() {
        let (dir, vault, source) = temp("read-only");
        let soup = source.join("soup.md");
        let normal = fs::metadata(&soup).unwrap().permissions();
        let mut locked = normal.clone();
        locked.set_readonly(true);
        fs::set_permissions(&soup, locked).unwrap();
        import_folder(&vault, &source).unwrap();
        fs::write(vault.join("Recipes/soup.md"), "edited").unwrap();
        fs::set_permissions(&soup, normal).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_taken_folder_name_gets_a_number_in_any_letter_case() {
        let (dir, vault, source) = temp("names");
        fs::write(vault.join("RECIPES"), "a file").unwrap();
        fs::create_dir(vault.join("recipes 2")).unwrap();
        let before = tree(&vault);
        assert_eq!(import_folder(&vault, &source).unwrap().folder, "Recipes 3");
        assert_eq!(import_folder(&vault, &source).unwrap().folder, "Recipes 4");
        let after = tree(&vault);
        assert!(before.iter().all(|entry| after.contains(entry)));

        let fox = dir.join("Žąsys 🦊");
        fs::create_dir(vault.join("žĄSYS 🦊")).unwrap();
        write_all(&fox, &[("x.md", b"x")]);
        assert_eq!(import_folder(&vault, &fox).unwrap().folder, "Žąsys 🦊 2");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn something_that_appears_in_the_meantime_is_not_replaced() {
        let (dir, vault, _) = temp("gap");
        let (folder, file) = (vault.join("new"), vault.join("new.md"));
        fs::create_dir(&folder).unwrap();
        fs::write(&file, "new").unwrap();
        fs::create_dir(vault.join("empty")).unwrap();
        for from in [&folder, &file] {
            for to in ["empty", "a.md"] {
                let e = rename_new(from, &vault.join(to)).unwrap_err();
                assert_eq!(e.kind(), io::ErrorKind::AlreadyExists, "{to}");
            }
        }
        assert!(folder.is_dir() && vault.join("empty").is_dir());
        assert_eq!(fs::read(vault.join("a.md")).unwrap(), b"one");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hidden_entries_are_not_copied_and_links_are_counted() {
        let (dir, vault, source) = temp("hidden");
        write_all(
            &source,
            &[
                (".obsidian/app.json", b"{}"),
                ("Sriubos/.git/HEAD", b"x"),
                (".secret.md", b"x"),
            ],
        );
        let outside = dir.join("outside");
        write_all(&outside, &[("secret.md", b"x")]);
        let link = source.join("linked");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        // A junction, which needs no special rights.
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([&link, &outside])
                .output()
                .unwrap()
                .status
                .success()
        );
        // Hidden entries aren't even read.
        let open = |path: &Path| {
            assert!(
                !path
                    .strip_prefix(&dir)
                    .is_ok_and(|p| p.iter().any(vault::is_hidden))
            );
            fs::File::open(path)
        };
        assert_eq!(
            import_folder_with(&vault, &source, open),
            Ok(done("Recipes", 3, 1))
        );
        let copied: Vec<_> = tree(&vault.join("Recipes"))
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(
            copied,
            [
                "Sriubos",
                "Sriubos/photo.png",
                "Sriubos/tuščias",
                "Sriubos/Šaltibarščiai 🦊.md",
                "soup.md",
            ]
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn folders_that_cannot_be_imported_are_refused() {
        let (dir, vault, _) = temp("refused");
        write_all(&vault, &[("Projects/plan.md", b"x")]);
        write_all(&dir, &[(".hidden/x.md", b"x"), ("Empty/.x.md", b"x")]);
        fs::create_dir(dir.join("Empty/sub")).unwrap();
        let before = tree(&dir);
        let mut sources = vec![
            (vault.clone(), "is the open vault"),
            (vault.join("Projects/../"), "whole drive"),
            (vault.join("Projects"), "already in the vault"),
            (dir.clone(), "vault is inside"),
            (dir.join(".hidden"), "hidden folder"),
            (dir.join("Empty"), "nothing to import"),
            (dir.join("missing"), "couldn't read missing"),
            (vault.join("a.md"), "already in the vault"),
        ];
        let drive = if cfg!(windows) { "C:\\" } else { "/" };
        sources.push((drive.into(), "whole drive"));
        // The vault under another spelling of its name.
        #[cfg(windows)]
        sources.push((dir.join("V"), "is the open vault"));
        for (source, message) in sources {
            let e = import_folder(&vault, &source).unwrap_err();
            assert!(e.contains(message), "{}: {e}", source.display());
        }
        assert_eq!(tree(&dir), before);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_that_fails_halfway_leaves_nothing() {
        struct Broken(bool);
        impl Read for Broken {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                if std::mem::replace(&mut self.0, true) {
                    return Err(io::Error::other("disk trouble"));
                }
                buffer[0] = b'x';
                Ok(1)
            }
        }
        let (dir, vault, source) = temp("half");
        // Left by an earlier crash; not ours to touch.
        write_all(&vault, &[(".foxnotes-import-1.tmp/x.md", b"old")]);
        let (vault_before, source_before) = (tree(&vault), tree(&source));

        let breaks = |path: &Path| -> io::Result<Box<dyn Read>> {
            if path.ends_with("photo.png") {
                return Ok(Box::new(Broken(false)));
            }
            Ok(Box::new(fs::File::open(path)?))
        };
        let e = import_folder_with(&vault, &source, breaks).unwrap_err();
        assert!(e.contains("Recipes/Sriubos/photo.png: disk trouble"), "{e}");
        assert_eq!(tree(&vault), vault_before);

        // Shorter than the file says it is.
        let short = |path: &Path| Ok(fs::File::open(path)?.take(4));
        let e = import_folder_with(&vault, &source, short).unwrap_err();
        assert!(e.contains("couldn't copy all of"), "{e}");
        assert_eq!(tree(&vault), vault_before);

        assert_eq!(tree(&source), source_before);
        assert!(import_folder(&vault, &source).is_ok());
        assert!(vault.join(".foxnotes-import-1.tmp/x.md").is_file());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_note_that_is_not_utf8_is_copied_as_it_is() {
        let (dir, vault, source) = temp("not-utf8");
        fs::write(source.join("old.md"), b"\xfeas").unwrap();
        import_folder(&vault, &source).unwrap();
        assert_eq!(fs::read(vault.join("Recipes/old.md")).unwrap(), b"\xfeas");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn imported_notes_are_listed_searched_and_linked() {
        let (dir, vault, source) = temp("index");
        let open = OpenVault::default();
        assert_eq!(open.open(&vault, &dir.join("cache")).unwrap().len(), 1);
        // Running as in the app: its look at the new files must not stop the final rename.
        let watcher = crate::watcher::watch_vault(&vault, |_| {}).unwrap();
        import_folder(&vault, &source).unwrap();
        let texts = write_all(&dir, &[("todo.txt", b"[[soup]] milk")]);
        import_texts(&vault, &texts, None).unwrap();

        let paths: Vec<_> = open.list().unwrap().into_iter().map(|n| n.path).collect();
        let deep = "Recipes/Sriubos/Šaltibarščiai 🦊.md";
        assert_eq!(paths, [deep, "Recipes/soup.md", "a.md", "inbox/todo.md"]);
        assert_eq!(
            open.search("burokėliai", &crate::dates::Names::default())
                .unwrap()[0]
                .path,
            deep
        );
        assert_eq!(open.backlinks(deep).unwrap(), ["Recipes/soup.md"]);
        assert_eq!(
            open.backlinks("Recipes/soup.md").unwrap(),
            ["inbox/todo.md"]
        );
        drop(watcher);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn texts_become_notes_in_the_inbox_under_free_names() {
        let (dir, vault, _) = temp("texts");
        write_all(&vault, &[("Inbox/LAPĖ 🦊.md", b"mine")]);
        let files = write_all(
            &dir,
            &[
                ("1/lapė 🦊.txt", b"one\r\ntwo\nthree"),
                ("1/Plan.v2.TXT", b"a"),
                ("2/plan.v2.txt", b"b"),
                ("1/.hidden.txt", b"c"),
                ("1/.txt", b"d"),
                ("1/..txt", b""),
            ],
        );
        let before = tree(&dir.join("1"));
        assert_eq!(import_texts(&vault, &files, None), Ok(done("Inbox", 6, 0)));
        let read = |name: &str| fs::read(vault.join("Inbox").join(name)).unwrap();
        assert_eq!(read("LAPĖ 🦊.md"), b"mine");
        assert_eq!(read("lapė 🦊 2.md"), b"one\r\ntwo\nthree");
        assert_eq!(read("Plan.v2.md"), b"a");
        assert_eq!(read("plan.v2 2.md"), b"b");
        assert_eq!(read("hidden.md"), b"c");
        assert_eq!(read("Untitled.md"), b"d");
        assert_eq!(read("Untitled 2.md"), b"");
        assert_eq!(fs::read_dir(vault.join("Inbox")).unwrap().count(), 7);
        // With dates on, the notes get them; the files they come from stay as they are.
        let now =
            chrono::NaiveDate::from_ymd_opt(2026, 12, 28).and_then(|day| day.and_hms_opt(9, 5, 0));
        let dating = now.map(|now| Dating {
            now,
            names: crate::dates::Names::default(),
        });
        import_texts(&vault, &files[..1], dating.as_ref()).unwrap();
        assert_eq!(
            read("lapė 🦊 3.md"),
            "---\r\ncreated: 2026-12-28T09:05:00\r\nupdated: 2026-12-28T09:05:00\r\n---\r\none\r\ntwo\nthree"
                .as_bytes()
        );
        assert_eq!(tree(&dir.join("1")), before);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn each_encoding_is_read() {
        let text = "Ačiū 🦊\r\n";
        let utf16 = |mark: [u8; 2], bytes: fn(u16) -> [u8; 2]| {
            let mut all = mark.to_vec();
            all.extend(text.encode_utf16().flat_map(bytes));
            all
        };
        let little = utf16([0xFF, 0xFE], u16::to_le_bytes);
        assert_eq!(decode(text.as_bytes()).as_deref(), Some(text));
        assert_eq!(
            decode(format!("\u{feff}{text}").as_bytes()).as_deref(),
            Some(text)
        );
        assert_eq!(decode(&little).as_deref(), Some(text));
        assert_eq!(
            decode(&utf16([0xFE, 0xFF], u16::to_be_bytes)).as_deref(),
            Some(text)
        );
        assert_eq!(decode(b"").as_deref(), Some(""));
        assert_eq!(decode(&little[..little.len() - 1]), None);
        assert_eq!(decode(b"\xff\xfe\x00\xd8"), None);
        assert_eq!(decode(b"\xef\xbb\xbf\xe8"), None);
        // Baltic Windows text; which page `decode` uses depends on the PC.
        #[cfg(windows)]
        {
            assert_eq!(from_code_page(b"A\xe8i\xfb", 1257).as_deref(), Some("Ačiū"));
            assert_eq!(from_code_page(b"\xff", 65001), None);
            assert_eq!(decode(b"A\xe8i\xfb"), from_code_page(b"A\xe8i\xfb", 0));
        }
    }

    #[test]
    fn a_bad_file_among_good_ones_writes_nothing() {
        let (dir, vault, _) = temp("bad");
        let good = write_all(&dir, &[("good.txt", b"x")]);
        let bad = write_all(
            &dir,
            &[
                ("nul.txt", b"a\0b"),
                ("odd.txt", b"\xff\xfea"),
                ("page.html", b"x"),
                ("txt", b"x"),
            ],
        );
        let secret = write_all(&vault, &[(".obsidian/x.txt", b"x")]);
        let before = tree(&vault);
        let others = [dir.join("missing.txt")];
        for bad in bad.iter().chain(&secret).chain(&others) {
            let e = import_texts(&vault, &[good[0].clone(), bad.clone()], None).unwrap_err();
            assert!(
                e.contains(bad.file_name().unwrap().to_str().unwrap()),
                "{e}"
            );
            assert_eq!(tree(&vault), before);
        }
        assert!(import_texts(&vault, &[], None).is_err());
        assert_eq!(tree(&vault), before);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_write_that_fails_removes_the_notes_before_it() {
        let (dir, vault, _) = temp("undo");
        let files = write_all(&dir, &[("one.txt", b"one"), ("two.txt", b"two")]);
        let fails = |file: &mut fs::File, text: &str| {
            file.write_all(b"half")?;
            if text == "two" {
                return Err(io::Error::other("disk full"));
            }
            Ok(())
        };
        let before = tree(&vault);
        let e = import_texts_with(&vault, &files, fails).unwrap_err();
        assert!(e.contains("two.md: disk full"), "{e}");
        assert_eq!(tree(&vault), before);

        // An inbox that was there stays, also when it is empty.
        fs::create_dir(vault.join("inbox")).unwrap();
        let before = tree(&vault);
        assert!(import_texts_with(&vault, &files, fails).is_err());
        assert_eq!(tree(&vault), before);
        fs::remove_dir_all(&dir).unwrap();
    }
}
