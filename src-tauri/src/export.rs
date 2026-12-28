//! Export: a zip of the whole vault or of one folder. People keep it as a backup, so it holds
//! every visible file or it fails: anything that can't be read stops it, and nothing is left.

use crate::vault;
use std::fs;
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// Types that are compressed already; deflating them again only costs time.
const STORED: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "heic", "mp3", "m4a", "ogg", "opus", "flac",
    "mp4", "m4v", "mov", "webm", "mkv", "pdf", "zip", "7z", "gz", "rar", "docx", "xlsx", "pptx",
    "epub",
];

/// From this size on, a file gets the zip64 fields (needed at 4 GiB). A little early, because
/// deflate can make a file slightly larger.
const LARGE: u64 = 4_000_000_000;

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Exported {
    /// The zip's file name.
    pub name: String,
    pub files: u64,
    /// The zip's size in bytes.
    pub size: u64,
    /// Links and junctions, which are not followed.
    pub links: u64,
}

/// Whether an export is running, from the save dialog to the end.
#[derive(Default)]
pub struct Exporting(AtomicBool);

pub struct Running<'a>(&'a AtomicBool);

impl Exporting {
    /// Refused while another export runs. The export ends when the result is dropped.
    pub fn start(&self) -> Result<Running<'_>, String> {
        if self.0.swap(true, Ordering::AcqRel) {
            return Err("another export is still running".into());
        }
        Ok(Running(&self.0))
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// `<vault or folder name> YYYY-MM-DD.zip`, with today's local date.
pub fn suggested_name(vault: &Path, folder: &str) -> String {
    let source = if folder.is_empty() {
        vault
    } else {
        Path::new(folder)
    };
    let name = source
        .file_name()
        .map_or("Vault".into(), |n| n.to_string_lossy());
    match local_time(SystemTime::now()) {
        Some(now) => format!("{name} {}.zip", now.date()),
        None => format!("{name}.zip"),
    }
}

/// Write a zip of the vault, or of `folder` when it isn't empty, to `target`. An older zip there
/// is replaced only once the new one is complete.
pub fn write_zip(vault: &Path, folder: &str, target: &Path) -> Result<Exported, String> {
    write_zip_with(vault, folder, target, |path| fs::File::open(path))
}

/// `write_zip`, with the way files are opened supplied, so tests can make one fail.
fn write_zip_with<R: Read>(
    vault: &Path,
    folder: &str,
    target: &Path,
    open: impl Fn(&Path) -> io::Result<R>,
) -> Result<Exported, String> {
    let root = fs::canonicalize(vault).map_err(|e| format!("couldn't read the vault: {e}"))?;
    let start = if folder.is_empty() {
        root.clone()
    } else {
        vault::resolve_folder(vault, folder)?
    };

    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the zip needs a file name")?;
    // Also keeps a note from being replaced by a zip.
    if !name.to_lowercase().ends_with(".zip") {
        return Err("the file name must end in .zip".into());
    }
    let dir = target
        .parent()
        .and_then(|d| fs::canonicalize(d).ok())
        .ok_or("the folder for the zip doesn't exist")?;
    if let Ok(rel) = dir.strip_prefix(&root)
        && rel.iter().any(vault::is_hidden)
    {
        return Err("the zip can't go into a hidden folder of the vault".into());
    }
    let target = dir.join(name);
    // The older zip as it is spelled on disk, which is how the walk meets it. A link is replaced
    // itself, so the file it leads to still belongs in the zip.
    let replaced = match fs::symlink_metadata(&target) {
        Ok(meta) if meta.is_dir() => return Err(format!("{name} is a folder")),
        Ok(meta) if meta.is_file() => {
            Some(fs::canonicalize(&target).map_err(|e| format!("couldn't replace {name}: {e}"))?)
        }
        _ => None,
    };

    // Hidden, so the walk skips it.
    let tmp = dir.join(format!(".{name}.foxnotes.tmp"));
    let written = fs::File::create(&tmp)
        .map_err(cant_write)
        .and_then(|file| fill(file, &root, start, replaced.as_deref(), open))
        .and_then(|counts| {
            fs::rename(&tmp, &target).map_err(cant_write)?;
            Ok(counts)
        });
    match written {
        Ok((files, links, size)) => Ok(Exported {
            name: name.to_string(),
            files,
            size,
            links,
        }),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn cant_write(e: impl std::fmt::Display) -> String {
    format!("couldn't write the zip: {e}")
}

/// Put everything under `start` into the zip and flush it to disk. Returns the number of files,
/// the number of links skipped, and the zip's size. Closes the file, also when it fails.
fn fill<R: Read>(
    file: fs::File,
    root: &Path,
    start: PathBuf,
    replaced: Option<&Path>,
    open: impl Fn(&Path) -> io::Result<R>,
) -> Result<(u64, u64, u64), String> {
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let mut buffer = vec![0; 64 * 1024];
    let (mut files, mut links) = (0, 0);
    let mut dirs = vec![start];
    while let Some(dir) = dirs.pop() {
        let name = entry_name(root, &dir)?;
        let cant_read = |e: io::Error| match name.as_str() {
            "" => format!("couldn't read the vault folder: {e}"),
            _ => format!("couldn't read {name}: {e}"),
        };
        // Every folder gets an entry of its own, so empty ones are kept too.
        if !name.is_empty() {
            let meta = fs::metadata(&dir).map_err(cant_read)?;
            zip.add_directory(name.as_str(), options(&meta))
                .map_err(|e| format!("couldn't add {name}: {e}"))?;
        }
        let mut entries = fs::read_dir(&dir)
            .and_then(Iterator::collect::<io::Result<Vec<_>>>)
            .map_err(cant_read)?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            if vault::is_hidden(&entry.file_name()) {
                continue;
            }
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
            if kind.is_symlink() {
                links += 1;
            } else if kind.is_dir() {
                dirs.push(path);
            } else if replaced != Some(path.as_path()) {
                add_file(&mut zip, root, &path, &open, &mut buffer)?;
                files += 1;
            }
        }
    }
    let file = zip
        .finish()
        .map_err(cant_write)?
        .into_inner()
        .map_err(cant_write)?;
    file.sync_all().map_err(cant_write)?;
    let size = file.metadata().map_err(cant_write)?.len();
    Ok((files, links, size))
}

fn add_file<R: Read>(
    zip: &mut ZipWriter<BufWriter<fs::File>>,
    root: &Path,
    path: &Path,
    open: impl Fn(&Path) -> io::Result<R>,
    buffer: &mut [u8],
) -> Result<(), String> {
    let name = entry_name(root, path)?;
    let cant_read = |e: io::Error| format!("couldn't read {name}: {e}");
    let mut file = open(path).map_err(cant_read)?;
    let meta = fs::metadata(path).map_err(cant_read)?;
    let stored = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| STORED.contains(&e.to_ascii_lowercase().as_str()));
    let method = if stored {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    zip.start_file(name.as_str(), options(&meta).compression_method(method))
        .map_err(|e| format!("couldn't add {name}: {e}"))?;
    // Not `io::copy`: its error doesn't say whether the file or the zip failed.
    let mut copied = 0;
    loop {
        let count = match file.read(buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(cant_read(e)),
        };
        zip.write_all(&buffer[..count]).map_err(cant_write)?;
        copied += count as u64;
    }
    if copied < meta.len() {
        return Err(format!("couldn't read all of {name}"));
    }
    Ok(())
}

/// The vault-relative path with `/`. A name that isn't valid text would come out changed, so it
/// is refused.
fn entry_name(root: &Path, path: &Path) -> Result<String, String> {
    path.strip_prefix(root)
        .ok()
        .and_then(|rel| rel.iter().map(|part| part.to_str()).collect())
        .map(|parts: Vec<&str>| parts.join("/"))
        .ok_or_else(|| format!("the name of {} can't be stored in a zip", path.display()))
}

fn options(meta: &fs::Metadata) -> SimpleFileOptions {
    let options = SimpleFileOptions::default().large_file(meta.len() >= LARGE);
    match meta.modified().ok().and_then(zip_time) {
        Some(time) => options.last_modified_time(time),
        None => options,
    }
}

/// Zips hold local time without a zone, from 1980 to 2107.
fn zip_time(time: SystemTime) -> Option<DateTime> {
    let t = local_time(time)?;
    let year = u16::try_from(t.year()).ok()?;
    DateTime::from_date_and_time(
        year,
        t.month().into(),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
    )
    .ok()
}

/// UTC where the system can't say what the local time is.
fn local_time(time: SystemTime) -> Option<time::OffsetDateTime> {
    let seconds = time.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let utc = time::OffsetDateTime::from_unix_timestamp(seconds.try_into().ok()?).ok()?;
    let offset = time::UtcOffset::local_offset_at(utc).unwrap_or(time::UtcOffset::UTC);
    utc.checked_to_offset(offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use zip::ZipArchive;

    /// A folder holding a vault (`v`) and room for zips outside it.
    fn temp_vault(tag: &str) -> (PathBuf, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("foxnotes-export-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let vault = dir.join("v");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join(".obsidian/app.json"), "{}").unwrap();
        fs::write(vault.join("a.md"), "one").unwrap();
        fs::create_dir_all(vault.join("Projects/Sub")).unwrap();
        fs::write(vault.join("Projects/plan.md"), "two").unwrap();
        fs::write(vault.join("Projects/Sub/deep.md"), "three").unwrap();
        (dir, vault)
    }

    fn names(zip: &Path) -> Vec<String> {
        let archive = ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
        let mut names: Vec<String> = archive
            .file_names()
            .map(|n| n.unwrap().into_owned())
            .collect();
        names.sort();
        names
    }

    fn file_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn names_bytes_times_and_empty_things_come_back() {
        let (dir, vault) = temp_vault("round");
        let bytes: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
        fs::create_dir_all(vault.join("Žąsų ežeras/tuščias")).unwrap();
        fs::write(vault.join("Žąsų ežeras/lapė 🦊.md"), "ačiū 🦊").unwrap();
        fs::write(vault.join("Žąsų ežeras/photo.PNG"), &bytes).unwrap();
        fs::write(vault.join("drawing.psd"), &bytes).unwrap();
        fs::write(vault.join("empty.md"), "").unwrap();
        fs::write(vault.join(".a.md.foxnotes.tmp"), "half").unwrap();
        fs::create_dir_all(vault.join("Projects/.git")).unwrap();
        fs::write(vault.join("Projects/.git/HEAD"), "x").unwrap();
        let modified = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        fs::File::options()
            .write(true)
            .open(vault.join("a.md"))
            .unwrap()
            .set_modified(modified)
            .unwrap();

        let out = dir.join("out.zip");
        let done = write_zip(&vault, "", &out).unwrap();
        assert_eq!(
            done,
            Exported {
                name: "out.zip".into(),
                files: 7,
                size: fs::metadata(&out).unwrap().len(),
                links: 0,
            }
        );
        assert_eq!(
            names(&out),
            [
                "Projects/",
                "Projects/Sub/",
                "Projects/Sub/deep.md",
                "Projects/plan.md",
                "a.md",
                "drawing.psd",
                "empty.md",
                "Žąsų ežeras/",
                "Žąsų ežeras/lapė 🦊.md",
                "Žąsų ežeras/photo.PNG",
                "Žąsų ežeras/tuščias/",
            ]
        );
        let mut archive = ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        let mut read = |name: &str| {
            let mut file = archive.by_name(name).unwrap();
            let mut content = Vec::new();
            file.read_to_end(&mut content).unwrap();
            (content, file.compression(), file.last_modified())
        };
        assert_eq!(read("Žąsų ežeras/lapė 🦊.md").0, "ačiū 🦊".as_bytes());
        assert_eq!(read("empty.md").0, b"");
        let photo = read("Žąsų ežeras/photo.PNG");
        assert_eq!(
            (photo.0, photo.1),
            (bytes.clone(), CompressionMethod::Stored)
        );
        let drawing = read("drawing.psd");
        assert_eq!((drawing.0, drawing.1), (bytes, CompressionMethod::Deflated));
        assert_eq!(read("a.md").2, zip_time(modified));
        assert_eq!(file_names(&dir), ["out.zip", "v"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn one_folder_keeps_its_place_in_the_vault() {
        let (dir, vault) = temp_vault("folder");
        let out = dir.join("out.zip");
        assert_eq!(write_zip(&vault, "Projects/Sub", &out).unwrap().files, 1);
        assert_eq!(names(&out), ["Projects/Sub/", "Projects/Sub/deep.md"]);
        for bad in [".obsidian", "..", "missing", "a.md"] {
            assert!(write_zip(&vault, bad, &out).is_err(), "{bad}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_zip_saved_in_the_vault_does_not_hold_itself() {
        let (dir, vault) = temp_vault("inside");
        let out = vault.join("Projects/Backup.zip");
        let first = write_zip(&vault, "", &out).unwrap();
        fs::write(vault.join("b.md"), "new").unwrap();
        // Another zip is a file like any other.
        fs::write(vault.join("Projects/other.zip"), "x").unwrap();
        let second = write_zip(&vault, "", &out).unwrap();
        assert_eq!((first.files, second.files), (3, 5));
        let listed = names(&out);
        assert!(listed.contains(&"b.md".to_string()));
        assert!(listed.contains(&"Projects/other.zip".to_string()));
        assert!(!listed.iter().any(|n| n.contains("Backup")), "{listed:?}");
        // The save dialog can return the name in another letter case.
        #[cfg(windows)]
        {
            write_zip(&vault, "", &vault.join("projects/BACKUP.zip")).unwrap();
            let listed = names(&out);
            assert!(!listed.iter().any(|n| n.contains("ackup")), "{listed:?}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Gives some bytes, then fails, like a disk or network that drops out.
    struct Broken(bool);
    impl Read for Broken {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0 {
                return Err(io::Error::other("the disk is gone"));
            }
            self.0 = true;
            buf[0] = b'x';
            Ok(1)
        }
    }

    #[test]
    fn a_file_that_fails_leaves_nothing_and_keeps_the_older_zip() {
        let (dir, vault) = temp_vault("broken");
        let out = dir.join("out.zip");
        let failing = |path: &Path| -> io::Result<Box<dyn Read>> {
            if path.ends_with("plan.md") {
                return Ok(Box::new(Broken(false)));
            }
            Ok(Box::new(fs::File::open(path)?))
        };
        let error = write_zip_with(&vault, "", &out, failing).unwrap_err();
        assert!(error.contains("Projects/plan.md"), "{error}");
        assert_eq!(file_names(&dir), ["v"]);

        fs::write(&out, "older").unwrap();
        write_zip_with(&vault, "", &out, failing).unwrap_err();
        assert_eq!(fs::read_to_string(&out).unwrap(), "older");

        // A file that ends too early is as bad.
        let short = |path: &Path| fs::File::open(path).map(|f| f.take(2));
        let error = write_zip_with(&vault, "", &out, short).unwrap_err();
        assert!(error.contains("a.md"), "{error}");
        assert_eq!(fs::read_to_string(&out).unwrap(), "older");
        assert_eq!(file_names(&dir), ["out.zip", "v"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_file_locked_by_another_program_stops_the_export() {
        use std::os::windows::fs::OpenOptionsExt;
        let (dir, vault) = temp_vault("locked");
        let lock = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(vault.join("Projects/plan.md"))
            .unwrap();
        let error = write_zip(&vault, "", &dir.join("out.zip")).unwrap_err();
        assert!(error.contains("Projects/plan.md"), "{error}");
        assert_eq!(file_names(&dir), ["v"]);
        drop(lock);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn links_are_counted_and_not_followed() {
        let (dir, vault) = temp_vault("links");
        let outside = dir.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.md"), "x").unwrap();
        let link = vault.join("linked");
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
        let out = dir.join("out.zip");
        let done = write_zip(&vault, "", &out).unwrap();
        assert_eq!((done.files, done.links), (3, 1));
        assert!(!names(&out).iter().any(|n| n.contains("linked")));
        assert!(write_zip(&vault, "linked", &out).is_err());
        assert!(
            !vault::list_folders(&vault)
                .unwrap()
                .contains(&"linked".into())
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bad_places_for_the_zip_are_refused() {
        let (dir, vault) = temp_vault("places");
        assert!(write_zip(&vault, "", &vault.join("a.md")).is_err());
        assert!(write_zip(&vault, "", &vault.join(".obsidian/out.zip")).is_err());
        assert!(write_zip(&vault, "", &dir.join("missing/out.zip")).is_err());
        fs::create_dir(dir.join("folder.zip")).unwrap();
        assert!(write_zip(&vault, "", &dir.join("folder.zip")).is_err());
        assert_eq!(fs::read_to_string(vault.join("a.md")).unwrap(), "one");
        assert_eq!(file_names(&vault.join(".obsidian")), ["app.json"]);
        assert_eq!(file_names(&dir), ["folder.zip", "v"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn suggested_names_and_one_export_at_a_time() {
        let name = suggested_name(Path::new("/x/My notes"), "");
        assert!(name.starts_with("My notes 20") && name.len() == "My notes 2026-01-01.zip".len());
        assert!(suggested_name(Path::new("/x/v"), "Projects/Sub").starts_with("Sub 20"));
        assert!(suggested_name(Path::new("/"), "").starts_with("Vault 20"));

        let exporting = Exporting::default();
        let running = exporting.start().unwrap();
        assert!(exporting.start().is_err());
        drop(running);
        assert!(exporting.start().is_ok());
    }

    /// Needs about 9 GB of disk and some minutes: `cargo test -- --ignored over_4_gb`.
    #[test]
    #[ignore = "writes over 8 GB"]
    fn files_over_4_gb_come_back() {
        const SIZE: u64 = 4_400_000_000;
        let (dir, vault) = temp_vault("large");
        fs::File::create(vault.join("film.mp4"))
            .and_then(|f| f.set_len(SIZE))
            .unwrap();
        fs::write(vault.join("z.md"), "last").unwrap();
        let out = dir.join("out.zip");
        assert!(write_zip(&vault, "", &out).unwrap().size > SIZE);
        let mut archive = ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        // Reading to the end also checks the checksum.
        let film = io::copy(&mut archive.by_name("film.mp4").unwrap(), &mut io::sink()).unwrap();
        assert_eq!(film, SIZE);
        let mut last = String::new();
        archive
            .by_name("z.md")
            .unwrap()
            .read_to_string(&mut last)
            .unwrap();
        assert_eq!(last, "last");
        fs::remove_dir_all(&dir).unwrap();
    }
}
