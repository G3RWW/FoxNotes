//! Export: a zip of the whole vault or of one folder, with the notes as they are or as web pages
//! (html.rs). People keep it as a backup, so it holds every visible file or it fails: anything
//! that can't be read stops it, and nothing is left.

use crate::html::Site;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Every file as it is in the vault.
    Markdown,
    /// Notes as web pages, plus a page that lists them; other files as they are.
    Html,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Exported {
    /// The zip's file name.
    pub name: String,
    /// Files of the vault in the zip. The list of pages in an HTML export isn't counted.
    pub files: u64,
    /// The zip's size in bytes.
    pub size: u64,
    /// Links and junctions, which are not followed.
    pub links: u64,
}

/// Whether an export or an import (import.rs) is running, from its dialog to the end.
#[derive(Default)]
pub struct Transfer(AtomicBool);

pub struct Running<'a>(&'a AtomicBool);

impl Transfer {
    /// Refused while another export or import runs. This one ends when the result is dropped.
    pub fn start(&self) -> Result<Running<'_>, String> {
        if self.0.swap(true, Ordering::AcqRel) {
            return Err("another export or import is still running".into());
        }
        Ok(Running(&self.0))
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// The name of the vault or folder being exported.
fn source_name(vault: &Path, folder: &str) -> String {
    let source = if folder.is_empty() {
        vault
    } else {
        Path::new(folder)
    };
    source
        .file_name()
        .map_or("Vault".into(), |n| n.to_string_lossy().into_owned())
}

/// `<vault or folder name> YYYY-MM-DD.zip`, with today's local date. Web pages get `HTML` in it.
pub fn suggested_name(vault: &Path, folder: &str, format: Format) -> String {
    let mut name = source_name(vault, folder);
    if format == Format::Html {
        name.push_str(" HTML");
    }
    match local_time(SystemTime::now()) {
        Some(now) => format!("{name} {}.zip", now.date()),
        None => format!("{name}.zip"),
    }
}

/// Write a zip of the vault, or of `folder` when it isn't empty, to `target`. An older zip there
/// is replaced only once the new one is complete.
pub fn write_zip(
    vault: &Path,
    folder: &str,
    format: Format,
    target: &Path,
) -> Result<Exported, String> {
    write_zip_with(vault, folder, format, target, |path| fs::File::open(path))
}

/// `write_zip`, with the way files are opened supplied, so tests can make one fail.
fn write_zip_with<R: Read>(
    vault: &Path,
    folder: &str,
    format: Format,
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
        .and_then(|file| {
            let found = walk(&root, start, replaced.as_deref())?;
            let site = match format {
                Format::Markdown => None,
                Format::Html => Some(site(vault, folder, &found)?),
            };
            let size = fill(file, &found, site.as_ref(), open)?;
            Ok((found.files.len() as u64, found.links, size))
        })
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

/// What an export or a folder import holds: paths in the zip (or for messages) and on disk.
pub struct Found {
    /// A folder comes before the folders in it.
    pub folders: Vec<(String, PathBuf)>,
    pub files: Vec<(String, PathBuf)>,
    /// Links that were skipped.
    pub links: u64,
}

/// Everything visible under `start`, apart from the zip being replaced. Named relative to `root`.
pub fn walk(root: &Path, start: PathBuf, replaced: Option<&Path>) -> Result<Found, String> {
    let mut found = Found {
        folders: Vec::new(),
        files: Vec::new(),
        links: 0,
    };
    let mut dirs = vec![start];
    while let Some(dir) = dirs.pop() {
        let name = entry_name(root, &dir)?;
        let mut entries = fs::read_dir(&dir)
            .and_then(Iterator::collect::<io::Result<Vec<_>>>)
            .map_err(|e| match name.as_str() {
                "" => format!("couldn't read the vault folder: {e}"),
                _ => format!("couldn't read {name}: {e}"),
            })?;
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
                found.links += 1;
            } else if kind.is_dir() {
                dirs.push(path);
            } else if replaced != Some(path.as_path()) {
                found.files.push((entry_name(root, &path)?, path));
            }
        }
        // Every folder gets an entry of its own, so empty ones are kept too.
        if !name.is_empty() {
            found.folders.push((name, dir));
        }
    }
    Ok(found)
}

fn site(vault: &Path, folder: &str, found: &Found) -> Result<Site, String> {
    fn names(entries: &[(String, PathBuf)]) -> Vec<&str> {
        entries.iter().map(|(name, _)| name.as_str()).collect()
    }
    let notes = vault::list_notes(vault)?
        .into_iter()
        .map(|note| note.path)
        .collect();
    Ok(Site::new(
        &source_name(vault, folder),
        notes,
        &names(&found.files),
        &names(&found.folders),
    ))
}

/// Put everything found into the zip, the notes as pages when there is a `site`, and flush it to
/// disk. Returns the zip's size. Closes the file, also when it fails.
fn fill<R: Read>(
    file: fs::File,
    found: &Found,
    site: Option<&Site>,
    open: impl Fn(&Path) -> io::Result<R>,
) -> Result<u64, String> {
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let mut buffer = vec![0; 64 * 1024];
    for (name, path) in &found.folders {
        let meta = fs::metadata(path).map_err(|e| format!("couldn't read {name}: {e}"))?;
        zip.add_directory(name.as_str(), options(&meta))
            .map_err(|e| format!("couldn't add {name}: {e}"))?;
    }
    for (name, path) in &found.files {
        match site.and_then(|site| Some((site, site.page_path(name)?))) {
            Some((site, page)) => {
                let (text, meta) = read_note(name, path, &open)?;
                let content = site.note_page(name, &text);
                add_page(&mut zip, page, options(&meta), &content)?;
            }
            None => add_file(&mut zip, name, path, &open, &mut buffer)?,
        }
    }
    if let Some(site) = site {
        let options = with_time(SimpleFileOptions::default(), SystemTime::now());
        add_page(&mut zip, site.index_path(), options, &site.index_page())?;
    }
    let file = zip
        .finish()
        .map_err(cant_write)?
        .into_inner()
        .map_err(cant_write)?;
    file.sync_all().map_err(cant_write)?;
    Ok(file.metadata().map_err(cant_write)?.len())
}

/// The whole text of a note, for a page.
fn read_note<R: Read>(
    name: &str,
    path: &Path,
    open: impl Fn(&Path) -> io::Result<R>,
) -> Result<(String, fs::Metadata), String> {
    let cant_read = |e: io::Error| format!("couldn't read {name}: {e}");
    let mut file = open(path).map_err(cant_read)?;
    let meta = fs::metadata(path).map_err(cant_read)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(cant_read)?;
    if (bytes.len() as u64) < meta.len() {
        return Err(format!("couldn't read all of {name}"));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{name} isn't valid UTF-8 text"))?;
    Ok((text, meta))
}

fn add_page(
    zip: &mut ZipWriter<BufWriter<fs::File>>,
    name: &str,
    options: SimpleFileOptions,
    content: &str,
) -> Result<(), String> {
    let options = options
        .compression_method(CompressionMethod::Deflated)
        .large_file(content.len() as u64 >= LARGE);
    zip.start_file(name, options)
        .map_err(|e| format!("couldn't add {name}: {e}"))?;
    zip.write_all(content.as_bytes()).map_err(cant_write)
}

fn add_file<R: Read>(
    zip: &mut ZipWriter<BufWriter<fs::File>>,
    name: &str,
    path: &Path,
    open: impl Fn(&Path) -> io::Result<R>,
    buffer: &mut [u8],
) -> Result<(), String> {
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
    zip.start_file(name, options(&meta).compression_method(method))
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

/// The path below `root` with `/`. A name that isn't valid text would come out changed, so it
/// is refused.
fn entry_name(root: &Path, path: &Path) -> Result<String, String> {
    path.strip_prefix(root)
        .ok()
        .and_then(|rel| rel.iter().map(|part| part.to_str()).collect())
        .map(|parts: Vec<&str>| parts.join("/"))
        .ok_or_else(|| format!("the name of {} isn't valid text", path.display()))
}

fn options(meta: &fs::Metadata) -> SimpleFileOptions {
    let options = SimpleFileOptions::default().large_file(meta.len() >= LARGE);
    match meta.modified() {
        Ok(time) => with_time(options, time),
        Err(_) => options,
    }
}

fn with_time(options: SimpleFileOptions, time: SystemTime) -> SimpleFileOptions {
    match zip_time(time) {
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
        let done = write_zip(&vault, "", Format::Markdown, &out).unwrap();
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
        assert_eq!(
            write_zip(&vault, "Projects/Sub", Format::Markdown, &out)
                .unwrap()
                .files,
            1
        );
        assert_eq!(names(&out), ["Projects/Sub/", "Projects/Sub/deep.md"]);
        for bad in [".obsidian", "..", "missing", "a.md"] {
            assert!(
                write_zip(&vault, bad, Format::Markdown, &out).is_err(),
                "{bad}"
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_zip_saved_in_the_vault_does_not_hold_itself() {
        let (dir, vault) = temp_vault("inside");
        let out = vault.join("Projects/Backup.zip");
        let first = write_zip(&vault, "", Format::Markdown, &out).unwrap();
        fs::write(vault.join("b.md"), "new").unwrap();
        // Another zip is a file like any other.
        fs::write(vault.join("Projects/other.zip"), "x").unwrap();
        let second = write_zip(&vault, "", Format::Markdown, &out).unwrap();
        assert_eq!((first.files, second.files), (3, 5));
        let listed = names(&out);
        assert!(listed.contains(&"b.md".to_string()));
        assert!(listed.contains(&"Projects/other.zip".to_string()));
        assert!(!listed.iter().any(|n| n.contains("Backup")), "{listed:?}");
        // The save dialog can return the name in another letter case.
        #[cfg(windows)]
        {
            write_zip(
                &vault,
                "",
                Format::Markdown,
                &vault.join("projects/BACKUP.zip"),
            )
            .unwrap();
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
        let error = write_zip_with(&vault, "", Format::Markdown, &out, failing).unwrap_err();
        assert!(error.contains("Projects/plan.md"), "{error}");
        assert_eq!(file_names(&dir), ["v"]);

        fs::write(&out, "older").unwrap();
        write_zip_with(&vault, "", Format::Markdown, &out, failing).unwrap_err();
        assert_eq!(fs::read_to_string(&out).unwrap(), "older");

        // A file that ends too early is as bad.
        let short = |path: &Path| fs::File::open(path).map(|f| f.take(2));
        let error = write_zip_with(&vault, "", Format::Markdown, &out, short).unwrap_err();
        assert!(error.contains("a.md"), "{error}");
        assert_eq!(fs::read_to_string(&out).unwrap(), "older");
        assert_eq!(file_names(&dir), ["out.zip", "v"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    fn read(zip: &Path, name: &str) -> String {
        let mut archive = ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
        let mut text = String::new();
        let mut file = archive.by_name(name).unwrap();
        file.read_to_string(&mut text).unwrap();
        text
    }

    #[test]
    fn web_pages_replace_the_notes_and_other_files_stay() {
        let (dir, vault) = temp_vault("html");
        fs::write(vault.join("a.html"), "<b>mine</b>").unwrap();
        fs::write(vault.join("Projects/lapė #1 🦊.md"), "[[a]] ![[pic.png]]").unwrap();
        fs::write(vault.join("Projects/Sub/pic.png"), "pixels").unwrap();
        fs::write(
            vault.join("Projects/plan.md"),
            "[[Deep]] [[a]] [x](lap%C4%97%20%231%20🦊.md) [y](Sub/pic.png)",
        )
        .unwrap();
        let out = dir.join("out.zip");
        let done = write_zip(&vault, "", Format::Html, &out).unwrap();
        assert_eq!((done.files, done.links), (6, 0));
        assert_eq!(
            names(&out),
            [
                "Projects/",
                "Projects/Sub/",
                "Projects/Sub/deep.html",
                "Projects/Sub/pic.png",
                "Projects/lapė #1 🦊.html",
                "Projects/plan.html",
                "a 2.html",
                "a.html",
                "index.html",
            ]
        );
        assert_eq!(read(&out, "a.html"), "<b>mine</b>");
        assert_eq!(read(&out, "Projects/Sub/pic.png"), "pixels");
        assert!(read(&out, "index.html").contains("<a href=\"a%202.html\">a</a>"));
        let plan = read(&out, "Projects/plan.html");
        for link in [
            "\"../index.html\"",
            "\"Sub/deep.html\"",
            "\"../a%202.html\"",
            "\"lap%C4%97%20%231%20%F0%9F%A6%8A.html\"",
            "\"Sub/pic.png\"",
        ] {
            assert!(plan.contains(link), "{link} in {plan}");
        }

        // One folder: links that lead out of it are marked.
        let done = write_zip(&vault, "Projects", Format::Html, &out).unwrap();
        assert_eq!(done.files, 4);
        assert!(names(&out).contains(&"index.html".to_string()));
        assert!(!names(&out).iter().any(|n| n.starts_with("a")));
        assert!(read(&out, "index.html").contains("<title>Projects</title>"));
        let plan = read(&out, "Projects/plan.html");
        assert!(plan.contains("<span class=\"missing\">a</span>"), "{plan}");
        assert!(plan.contains("\"Sub/deep.html\""), "{plan}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn web_pages_are_complete_or_nothing() {
        let (dir, vault) = temp_vault("html-broken");
        let out = dir.join("out.zip");
        fs::write(&out, "older").unwrap();
        let failing = |path: &Path| -> io::Result<Box<dyn Read>> {
            if path.ends_with("plan.md") {
                return Ok(Box::new(Broken(false)));
            }
            Ok(Box::new(fs::File::open(path)?))
        };
        let short = |path: &Path| fs::File::open(path).map(|f| f.take(2));
        let error = write_zip_with(&vault, "", Format::Html, &out, failing).unwrap_err();
        assert!(error.contains("Projects/plan.md"), "{error}");
        let error = write_zip_with(&vault, "", Format::Html, &out, short).unwrap_err();
        assert!(error.contains("a.md"), "{error}");
        fs::write(vault.join("Projects/old.md"), b"caf\xe9").unwrap();
        let error = write_zip(&vault, "", Format::Html, &out).unwrap_err();
        assert!(error.contains("Projects/old.md"), "{error}");
        assert_eq!(fs::read_to_string(&out).unwrap(), "older");
        assert_eq!(file_names(&dir), ["out.zip", "v"]);
        // As it is, the note is fine.
        assert!(write_zip(&vault, "", Format::Markdown, &out).is_ok());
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
        let error = write_zip(&vault, "", Format::Markdown, &dir.join("out.zip")).unwrap_err();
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
        let done = write_zip(&vault, "", Format::Markdown, &out).unwrap();
        assert_eq!((done.files, done.links), (3, 1));
        assert!(!names(&out).iter().any(|n| n.contains("linked")));
        assert!(write_zip(&vault, "linked", Format::Markdown, &out).is_err());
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
        assert!(write_zip(&vault, "", Format::Markdown, &vault.join("a.md")).is_err());
        assert!(
            write_zip(
                &vault,
                "",
                Format::Markdown,
                &vault.join(".obsidian/out.zip")
            )
            .is_err()
        );
        assert!(write_zip(&vault, "", Format::Markdown, &dir.join("missing/out.zip")).is_err());
        fs::create_dir(dir.join("folder.zip")).unwrap();
        assert!(write_zip(&vault, "", Format::Markdown, &dir.join("folder.zip")).is_err());
        assert_eq!(fs::read_to_string(vault.join("a.md")).unwrap(), "one");
        assert_eq!(file_names(&vault.join(".obsidian")), ["app.json"]);
        assert_eq!(file_names(&dir), ["folder.zip", "v"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn suggested_names_and_one_transfer_at_a_time() {
        let name = suggested_name(Path::new("/x/My notes"), "", Format::Markdown);
        assert!(name.starts_with("My notes 20") && name.len() == "My notes 2026-01-01.zip".len());
        assert!(
            suggested_name(Path::new("/x/v"), "Projects/Sub", Format::Markdown)
                .starts_with("Sub 20")
        );
        assert!(suggested_name(Path::new("/"), "", Format::Markdown).starts_with("Vault 20"));

        let name = suggested_name(Path::new("/x/v"), "", Format::Html);
        assert!(name.starts_with("v HTML 20"), "{name}");
        let format = |name: &str| serde_json::from_value::<Format>(name.into()).ok();
        assert_eq!(format("markdown"), Some(Format::Markdown));
        assert_eq!(format("html"), Some(Format::Html));
        assert_eq!(format("pdf"), None);

        let transfer = Transfer::default();
        let running = transfer.start().unwrap();
        assert!(transfer.start().is_err());
        drop(running);
        assert!(transfer.start().is_ok());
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
        assert!(write_zip(&vault, "", Format::Markdown, &out).unwrap().size > SIZE);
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
