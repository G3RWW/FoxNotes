//! Import of the zip Notion makes with "Markdown & CSV". The zip is untrusted and only read. What
//! isn't clearly understood stays exactly as Notion wrote it. As in import.rs, everything is
//! written under a hidden name first, so a failed import leaves nothing visible behind.

use crate::html::{decode, folder_of, join, note_name, relative};
use crate::import::{Imported, cant_write, fresh, patiently, rename_new, vault_root};
use crate::vault;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{self, BufReader, Read, Write};
use std::ops::Range;
use std::path::Path;
use zip::ZipArchive;
use zip::result::ZipError;

struct Limits {
    entries: usize,
    bytes: u64,
}

const LIMITS: Limits = Limits {
    entries: 200_000,
    bytes: 20 << 30,
};
/// A longer page or table is copied as it is, so a bad zip can't fill the memory.
const WHOLE: u64 = 64 << 20;
/// Folders inside each other; far more than Windows can show.
const DEPTH: usize = 200;

type Zip = ZipArchive<BufReader<fs::File>>;

/// Unpack the Notion export `zip` into a new folder at the top of the vault.
pub fn import_notion(vault: &Path, zip: &Path) -> Result<Imported, String> {
    import_notion_with(vault, zip, &LIMITS, || {})
}

/// `import_notion`, with the limits and what happens just before the end supplied, for tests.
fn import_notion_with(
    vault: &Path,
    zip: &Path,
    limits: &Limits,
    before_the_end: impl FnOnce(),
) -> Result<Imported, String> {
    let root = vault_root(vault)?;
    let zip = fs::canonicalize(zip).map_err(|e| format!("couldn't read the zip: {e}"))?;
    if let Ok(rel) = zip.strip_prefix(&root)
        && rel.iter().any(vault::is_hidden)
    {
        return Err("the zip is hidden in the vault".into());
    }
    // Chosen first, because links can need it.
    let folder = free_folder(&root).map_err(|e| format!("couldn't read the vault: {e}"))?;
    let (tmp, ()) = fresh(&root, |path| fs::create_dir(path)).map_err(cant_write)?;
    let done = unpack(&root, &zip, &tmp, &folder, limits).and_then(|(files, links)| {
        before_the_end();
        match patiently(|| rename_new(&tmp, &root.join(&folder))) {
            Ok(()) => Ok(Imported {
                folder: folder.clone(),
                files,
                links,
            }),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(format!(
                "\"{folder}\" appeared in the vault in the meantime; try again"
            )),
            Err(e) => Err(cant_write(e)),
        }
    });
    if done.is_err() {
        let _ = patiently(|| fs::remove_dir_all(&tmp));
    }
    done
}

fn free_folder(root: &Path) -> io::Result<String> {
    let taken = fs::read_dir(root)?
        .map(|entry| Ok(key(&entry?.file_name().to_string_lossy())))
        .collect::<io::Result<HashSet<_>>>()?;
    let mut name = "Notion import".to_string();
    let mut n = 1;
    while taken.contains(&key(&name)) {
        n += 1;
        name = format!("Notion import {n}");
    }
    Ok(name)
}

/// Names with the same key are the same file on Windows, in every alphabet.
fn key(name: &str) -> String {
    name.to_uppercase().to_lowercase()
}

/// Write the whole export to `tmp`. Returns how many files that were and how many links were
/// skipped.
fn unpack(
    root: &Path,
    zip: &Path,
    tmp: &Path,
    folder: &str,
    limits: &Limits,
) -> Result<(u64, u64), String> {
    let mut found = Found::default();
    let mut source = Source {
        zips: vec![open_zip(zip, "the zip")?],
        buffer: vec![0; 64 * 1024],
    };
    found.add(&source.zips[0], 0, limits)?;

    // A large export holds zips instead of the files. A zip among pages is somebody's file.
    let mut parts = Vec::new();
    if !["md", "csv", "html"].iter().any(|ext| found.has(ext)) {
        let (zips, files): (Vec<_>, Vec<_>) = std::mem::take(&mut found.files)
            .into_iter()
            .partition(|item| has_ext(&item.path, "zip"));
        found.files = files;
        if found.files.is_empty() {
            // They only held the zips.
            found.folders.clear();
        }
        for part in zips {
            let path = tmp.join(format!(".part-{}.zip", parts.len() + 1));
            let mut file = fs::File::create_new(&path).map_err(cant_write)?;
            source.copy(&part, &mut file)?;
            drop(file);
            source.zips.push(open_zip(&path, &part.path)?);
            parts.push(path);
            let number = source.zips.len() - 1;
            found.add(&source.zips[number], number, limits)?;
        }
    }
    if !found.has("md") && !found.has("csv") {
        let wrong = "this isn't a Notion export of the kind Markdown & CSV";
        return Err(if found.has("html") {
            format!("{wrong}; export again and pick \"Markdown & CSV\" in Notion")
        } else {
            wrong.into()
        });
    }

    let plan = Plan::new(root, folder, &found, &mut source)?;
    let place = |path: &str| {
        let rel = path.strip_prefix(folder).unwrap_or(path);
        tmp.join(rel.trim_start_matches('/'))
    };
    for path in plan.folders.values() {
        // The first one is `tmp` itself.
        fs::create_dir_all(place(path)).map_err(|e| format!("couldn't make {path}: {e}"))?;
    }
    let mut written = 0;
    for (item, path) in found.files.iter().zip(&plan.files) {
        let Some(path) = path else { continue };
        let cant = |e: io::Error| format!("couldn't write {path}: {e}");
        let mut file = fs::File::create_new(place(path)).map_err(cant)?;
        if has_ext(path, "md") && item.size <= WHOLE {
            let bytes = source.read(item)?;
            let bytes = match String::from_utf8(bytes) {
                Ok(text) => plan.note(item, path, &text).into_bytes(),
                Err(other) => other.into_bytes(),
            };
            file.write_all(&bytes).map_err(cant)?;
        } else {
            source.copy(item, &mut file)?;
        }
        written += 1;
    }

    // Windows doesn't delete open files.
    drop(source);
    for part in &parts {
        patiently(|| fs::remove_file(part)).map_err(cant_write)?;
    }
    Ok((written, found.links))
}

// ---- Reading the zip ----

fn open_zip(path: &Path, name: &str) -> Result<Zip, String> {
    let file = fs::File::open(path).map_err(|e| format!("couldn't read {name}: {e}"))?;
    let zip = ZipArchive::new(BufReader::new(file)).map_err(|e| zip_error(name, &e))?;
    if zip.has_duplicate_names() {
        return Err(format!(
            "{name} is damaged: it holds the same file name twice"
        ));
    }
    Ok(zip)
}

fn zip_error(name: &str, e: &ZipError) -> String {
    match e {
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => locked(name),
        ZipError::Io(e) => format!("couldn't read {name}: {e}"),
        ZipError::InvalidArchive(_) => format!("{name} is damaged or isn't a zip ({e})"),
        _ => format!("couldn't read {name}: {e}"),
    }
}

fn locked(name: &str) -> String {
    format!("{name} is locked with a password")
}

/// A file in one of the zips.
struct Item {
    zip: usize,
    index: usize,
    path: String,
    size: u64,
}

struct Source {
    zips: Vec<Zip>,
    buffer: Vec<u8>,
}

impl Source {
    fn copy(&mut self, item: &Item, to: &mut impl Write) -> Result<(), String> {
        let name = &item.path;
        let damaged = |e: io::Error| format!("couldn't read {name}, the zip may be damaged: {e}");
        let mut entry = self.zips[item.zip]
            .by_index(item.index)
            .map_err(|e| zip_error(name, &e))?;
        let mut left = item.size;
        loop {
            // One byte past the end shows that it is the end, which also checks the checksum.
            let room = left.clamp(1, self.buffer.len() as u64) as usize;
            let count = match entry.read(&mut self.buffer[..room]) {
                Ok(count) => count,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(damaged(e)),
            };
            if (count == 0) != (left == 0) {
                return Err(format!(
                    "the zip is damaged: {name} isn't as long as it says"
                ));
            }
            if count == 0 {
                return Ok(());
            }
            to.write_all(&self.buffer[..count])
                .map_err(|e| format!("couldn't write {name}: {e}"))?;
            left -= count as u64;
        }
    }

    fn read(&mut self, item: &Item) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        self.copy(item, &mut bytes)?;
        Ok(bytes)
    }

    fn same(&mut self, a: &Item, b: &Item) -> Result<bool, String> {
        Ok(a.size == b.size && a.size <= WHOLE && self.read(a)? == self.read(b)?)
    }

    /// The column names of a table; none when it can't be understood.
    fn columns(&mut self, item: &Item) -> Result<Vec<String>, String> {
        if item.size > WHOLE {
            return Ok(Vec::new());
        }
        let bytes = self.read(item)?;
        Ok(std::str::from_utf8(&bytes)
            .ok()
            .and_then(csv_header)
            .unwrap_or_default())
    }
}

#[derive(Default)]
struct Found {
    files: Vec<Item>,
    folders: BTreeSet<String>,
    links: u64,
    entries: usize,
}

impl Found {
    fn has(&self, ext: &str) -> bool {
        self.files.iter().any(|item| has_ext(&item.path, ext))
    }

    fn add(&mut self, zip: &Zip, number: usize, limits: &Limits) -> Result<(), String> {
        self.entries += zip.len();
        if self.entries > limits.entries {
            return Err(format!(
                "the zip holds more than {} files, which is too many",
                limits.entries
            ));
        }
        for index in 0..zip.len() {
            let entry = zip
                .by_index_data(index)
                .map_err(|e| zip_error("the zip", &e))?;
            // Not every program says that its names are UTF-8.
            let name = match std::str::from_utf8(entry.name_raw()) {
                Ok(name) => name.to_string(),
                Err(_) => entry
                    .name()
                    .map_err(|e| zip_error("the zip", &e))?
                    .into_owned(),
            };
            let path = safe_path(&name)?;
            if entry.is_symlink() {
                self.links += 1;
                continue;
            }
            let Some(path) = path else { continue };
            if entry.encrypted() {
                return Err(locked("the zip"));
            }
            let mut folder = if entry.is_dir() {
                path.as_str()
            } else {
                folder_of(&path)
            };
            while !folder.is_empty() && self.folders.insert(folder.to_string()) {
                folder = folder_of(folder);
            }
            if !entry.is_dir() {
                self.files.push(Item {
                    zip: number,
                    index,
                    size: entry.size(),
                    path,
                });
            }
        }
        let bytes = self
            .files
            .iter()
            .fold(0u64, |sum, item| sum.saturating_add(item.size));
        if bytes > limits.bytes {
            return Err(format!(
                "the zip is too big: more than {} GB unpacked",
                limits.bytes >> 30
            ));
        }
        Ok(())
    }
}

/// The path of an entry without empty parts; nothing for a hidden one, an error for one that
/// points out of the zip.
fn safe_path(name: &str) -> Result<Option<String>, String> {
    // `C: notes <id>.md` is a page; its colon is replaced later.
    let drive = matches!(name.as_bytes(), [letter, b':'] | [letter, b':', b'/', ..] if letter.is_ascii_alphabetic());
    let parts: Vec<&str> = name
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if drive || name.starts_with('/') || name.contains('\\') || parts.contains(&"..") {
        return Err(format!(
            "the zip isn't safe to unpack, because of the file \"{name}\" in it"
        ));
    }
    if parts.len() > DEPTH {
        return Err("the zip has too many folders inside each other".into());
    }
    // `.NET <id>.md` is a page with a dot in its title, not a hidden file.
    let hidden = |part: &&str| part.starts_with('.') && Name::file(part).id.is_none();
    Ok((!parts.is_empty() && !parts.iter().any(hidden)).then(|| parts.join("/")))
}

// ---- Names ----

fn has_ext(path: &str, ext: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, e)| e.eq_ignore_ascii_case(ext))
}

/// The parts of a name in the export.
struct Name<'a> {
    title: &'a str,
    id: Option<String>,
    /// With the dot; empty when there is none.
    ext: &'a str,
    /// `X <id>_all.csv`: the table with every row, next to one with the rows of a view.
    all: bool,
}

impl<'a> Name<'a> {
    fn folder(name: &'a str) -> Self {
        let (title, id) = split_id(name);
        Name {
            title,
            id,
            ext: "",
            all: false,
        }
    }

    fn file(name: &'a str) -> Self {
        let dot = name.rfind('.').filter(|dot| {
            let ext = &name[dot + 1..];
            (1..=16).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric())
        });
        let (stem, ext) = name.split_at(dot.unwrap_or(name.len()));
        if ext.eq_ignore_ascii_case(".csv")
            && let Some(stem) = stem.strip_suffix("_all")
            && let (title, Some(id)) = split_id(stem)
        {
            return Name {
                title,
                id: Some(id),
                ext,
                all: true,
            };
        }
        let (title, id) = split_id(stem);
        Name {
            title,
            id,
            ext,
            all: false,
        }
    }
}

/// Take the ` <32 hex>` off the end.
fn split_id(name: &str) -> (&str, Option<String>) {
    name.len()
        .checked_sub(33)
        .and_then(|at| name.split_at_checked(at))
        .and_then(|(title, id)| Some((title, id.strip_prefix(' ')?)))
        .filter(|(_, id)| id.bytes().all(|b| b.is_ascii_hexdigit()))
        .map_or((name, None), |(title, id)| {
            (title, Some(id.to_ascii_lowercase()))
        })
}

/// A title as a file name that Windows and links in Obsidian can hold. Never empty, hidden, or a
/// path.
fn clean(title: &str) -> String {
    let mut name: String = title
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '#' | '^' | '[' | ']' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    // Windows allows 255 units; this leaves room for a number and an extension.
    let mut units = 0;
    name.retain(|c| {
        units += c.len_utf16();
        units <= 200
    });
    let edge = |c: char| c == '.' || c.is_whitespace();
    let name = name.trim_matches(edge);
    let first = name.split('.').next().unwrap_or("").trim_end();
    let device = |prefix: &str| {
        first
            .get(..3)
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
            && matches!(first[3..].chars().collect::<Vec<_>>()[..],
                [c] if c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
    };
    let reserved = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .iter()
        .any(|name| first.eq_ignore_ascii_case(name));
    if name.is_empty() {
        "Untitled".into()
    } else if reserved || device("COM") || device("LPT") {
        format!("_{name}")
    } else {
        name.into()
    }
}

/// Things in one folder that get the same name: a page or a table, and its own folder.
struct Group<'a> {
    title: &'a str,
    id: Option<String>,
    /// Pages and tables can have a folder of their own; other files can't.
    owner: bool,
    /// With what comes after the name.
    files: Vec<(usize, String)>,
    /// `X <id>_all.csv`, until it is clear what it becomes.
    all: Option<usize>,
    folder: Option<&'a str>,
}

/// Where everything goes, and what links need to know.
struct Plan {
    /// For each file its new path in the vault; nothing for a table that is there twice.
    files: Vec<Option<String>>,
    /// Old path to new path; "" is the import itself.
    folders: BTreeMap<String, String>,
    /// Old path to new path.
    targets: HashMap<String, String>,
    /// Page id to new path; nothing when several pages have the id.
    ids: HashMap<String, Option<String>>,
    /// How many notes in the vault and the import have a name, by its key.
    names: HashMap<String, usize>,
    /// The columns of the table a folder belongs to, by its old path.
    columns: HashMap<String, Vec<String>>,
}

impl Plan {
    fn new(root: &Path, top: &str, found: &Found, source: &mut Source) -> Result<Self, String> {
        let mut plan = Plan {
            files: found.files.iter().map(|_| None).collect(),
            folders: BTreeMap::from([(String::new(), top.to_string())]),
            targets: HashMap::new(),
            ids: HashMap::new(),
            names: HashMap::new(),
            columns: HashMap::new(),
        };
        let mut inside: BTreeMap<&str, (Vec<usize>, Vec<&str>)> = BTreeMap::new();
        for (number, item) in found.files.iter().enumerate() {
            inside
                .entry(folder_of(&item.path))
                .or_default()
                .0
                .push(number);
        }
        for path in &found.folders {
            inside.entry(folder_of(path)).or_default().1.push(path);
        }
        // Sorted, so a folder comes before the folders in it.
        for (parent, (mut files, folders)) in inside {
            files.sort_by_key(|&number| &found.files[number].path);
            let mut groups = groups(found, &files, &folders);
            for group in &mut groups {
                plan.table(found, source, group)?;
            }
            plan.name(found, parent, &groups);
        }

        for note in vault::list_notes(root)? {
            *plan.names.entry(key(&note.name)).or_default() += 1;
        }
        for (item, path) in found.files.iter().zip(&plan.files) {
            let Some(path) = path else { continue };
            if has_ext(path, "md") {
                *plan.names.entry(key(note_name(path))).or_default() += 1;
                if let Some(id) = Name::file(last(&item.path)).id {
                    plan.ids
                        .entry(id)
                        .and_modify(|page| *page = None)
                        .or_insert_with(|| Some(path.clone()));
                }
            }
        }
        Ok(plan)
    }

    /// Settle what `X <id>_all.csv` becomes, and read the columns when the table has a folder.
    fn table(
        &mut self,
        found: &Found,
        source: &mut Source,
        group: &mut Group,
    ) -> Result<(), String> {
        let tables: Vec<usize> = group
            .files
            .iter()
            .map(|(number, _)| *number)
            .chain(group.all)
            .filter(|&number| has_ext(&found.files[number].path, "csv"))
            .collect();
        if let Some(folder) = group.folder
            && !tables.is_empty()
        {
            let mut columns = Vec::new();
            for &number in &tables {
                columns.extend(source.columns(&found.files[number])?);
            }
            self.columns.insert(folder.to_string(), columns);
        }
        if let Some(all) = group.all {
            match group.files.first() {
                None => group.files.push((all, ".csv".into())),
                // Stays in `all`: it is there twice.
                Some(&(view, _)) if source.same(&found.files[view], &found.files[all])? => {
                    return Ok(());
                }
                Some(_) => group.files.push((all, " all.csv".into())),
            }
            group.all = None;
        }
        Ok(())
    }

    /// Give everything in the folder `parent` a free name.
    fn name(&mut self, found: &Found, parent: &str, groups: &[Group]) {
        let base = self.folders[parent].clone();
        let mut taken = HashSet::new();
        let mut numbers: HashMap<String, usize> = HashMap::new();
        let mut names: Vec<Option<String>> = groups.iter().map(|_| None).collect();
        // First everything that can keep its own name, then the numbered ones.
        for numbered in [false, true] {
            for (group, chosen) in groups.iter().zip(&mut names) {
                if chosen.is_some() {
                    continue;
                }
                let title = clean(group.title);
                let n = numbers.entry(key(&title)).or_insert(1);
                loop {
                    let name = match *n {
                        1 => title.clone(),
                        n => format!("{title} {n}"),
                    };
                    let mut keys: Vec<String> = group
                        .files
                        .iter()
                        .map(|(_, after)| key(&format!("{name}{after}")))
                        .collect();
                    keys.extend(group.folder.map(|_| key(&name)));
                    if !keys.iter().any(|key| taken.contains(key)) {
                        taken.extend(keys);
                        *chosen = Some(name);
                        break;
                    }
                    if !numbered {
                        break;
                    }
                    *n += 1;
                }
            }
        }
        for (group, name) in groups.iter().zip(names) {
            let Some(name) = name else { continue };
            for (number, after) in &group.files {
                let path = format!("{base}/{name}{after}");
                self.target(&found.files[*number].path, &path);
                self.files[*number] = Some(path);
            }
            if let (Some(all), Some((_, after))) = (group.all, group.files.first()) {
                self.target(&found.files[all].path, &format!("{base}/{name}{after}"));
            }
            if let Some(folder) = group.folder {
                self.folders
                    .insert(folder.to_string(), format!("{base}/{name}"));
            }
        }
    }

    fn target(&mut self, old: &str, new: &str) {
        self.targets
            .entry(old.to_string())
            .or_insert_with(|| new.to_string());
    }

    /// The text of the page `item`, which goes to `path`, for Obsidian.
    fn note(&self, item: &Item, path: &str, text: &str) -> String {
        let folder = folder_of(&item.path);
        let page = Page {
            plan: self,
            folder,
            path,
        };
        let columns = self.columns.get(folder).map_or(&[][..], Vec::as_slice);
        let (front, body) = page
            .properties(text, columns)
            .unwrap_or_else(|| (String::new(), text.to_string()));
        front + &page.links(&callouts(&body))
    }

    /// A wikilink to the note at `path`, showing `text`.
    fn wikilink(&self, path: &str, text: &str) -> String {
        let name = note_name(path);
        let alone = self.names.get(&key(name)).is_none_or(|count| *count < 2);
        let target = if alone {
            name
        } else {
            path.rsplit_once('.').map_or(path, |(stem, _)| stem)
        };
        let text = if text.trim().is_empty() { name } else { text };
        if text == target {
            format!("[[{target}]]")
        } else {
            format!("[[{target}|{text}]]")
        }
    }
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Which files and folders, all in one folder, belong together.
fn groups<'a>(found: &'a Found, files: &[usize], folders: &[&'a str]) -> Vec<Group<'a>> {
    let mut groups: Vec<Group> = Vec::new();
    // Tables by title and id, to bring `X <id>.csv` and `X <id>_all.csv` together.
    let mut tables: HashMap<(&str, String), usize> = HashMap::new();
    for &number in files {
        let name = Name::file(last(&found.files[number].path));
        let table = name.ext.eq_ignore_ascii_case(".csv");
        if table && let Some(id) = &name.id {
            let at = *tables
                .entry((name.title, id.clone()))
                .or_insert(groups.len());
            if let Some(group) = groups.get_mut(at) {
                if name.all && group.all.is_none() {
                    group.all = Some(number);
                    continue;
                }
                if !name.all && group.files.is_empty() {
                    group.files.push((number, name.ext.to_string()));
                    continue;
                }
            }
        }
        groups.push(Group {
            title: name.title,
            id: name.id,
            owner: table || name.ext.eq_ignore_ascii_case(".md"),
            files: if name.all {
                Vec::new()
            } else {
                vec![(number, name.ext.to_string())]
            },
            all: name.all.then_some(number),
            folder: None,
        });
    }

    let mut by_id: HashMap<String, usize> = HashMap::new();
    let mut by_title: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, group) in groups.iter().enumerate().filter(|(_, group)| group.owner) {
        if let Some(id) = &group.id {
            by_id.entry(id.clone()).or_insert(at);
        }
        by_title.entry(group.title).or_default().push(at);
    }
    let (with_id, without): (Vec<_>, Vec<_>) = folders
        .iter()
        .map(|&path| (path, Name::folder(last(path))))
        .partition(|(_, name)| name.id.is_some());
    for (path, name) in with_id.into_iter().chain(without) {
        let owner = match &name.id {
            Some(id) => by_id.get(id).copied(),
            None => match by_title.get(name.title).map(Vec::as_slice) {
                Some([only]) => Some(*only),
                _ => None,
            },
        };
        match owner.filter(|&at| groups[at].folder.is_none()) {
            Some(at) => groups[at].folder = Some(path),
            None => groups.push(Group {
                title: name.title,
                id: name.id,
                owner: false,
                files: Vec::new(),
                all: None,
                folder: Some(path),
            }),
        }
    }
    groups
}

// ---- Links ----

struct Page<'a> {
    plan: &'a Plan,
    /// The page's folder in the export.
    folder: &'a str,
    /// Its new path in the vault.
    path: &'a str,
}

/// A link or picture that is being read.
struct Open<'a> {
    start: usize,
    image: bool,
    inline: bool,
    address: String,
    title: bool,
    /// Where the last thing in its text ends.
    end: usize,
    /// Its text, as long as that is only text.
    plain: Option<String>,
    source: &'a str,
}

/// How often to try again when an address has a `)` in it, or a relation has one in a title.
const TRIES: usize = 16;

impl Page<'_> {
    /// Where an address in this page leads, and the `#part` after it.
    fn find<'l>(&self, address: &'l str) -> Option<(&str, &'l str)> {
        let path = |address: &str| {
            if address.is_empty() || address.starts_with('/') {
                return None;
            }
            [decode(address), address.to_string()]
                .iter()
                .find_map(|path| self.plan.targets.get(&join(self.folder, path)?))
        };
        if let Some(found) = path(address) {
            return Some((found, ""));
        }
        let at = address.find('#')?;
        Some((path(&address[..at])?, &address[at..]))
    }

    /// The page a notion.so or notion.site address leads to.
    fn find_web(&self, address: &str) -> Option<&str> {
        let (scheme, rest) = address.split_once("://")?;
        if !["http", "https"]
            .iter()
            .any(|s| scheme.eq_ignore_ascii_case(s))
        {
            return None;
        }
        let rest = rest.split(['?', '#']).next()?;
        let (host, path) = rest.split_once('/')?;
        let host = host.to_ascii_lowercase();
        if !["notion.so", "notion.site"].iter().any(|site| {
            host.strip_suffix(site)
                .is_some_and(|before| before.is_empty() || before.ends_with('.'))
        }) {
            return None;
        }
        // `Title-<id>`; the id can have dashes in it.
        let part = last(path.trim_end_matches('/')).replace('-', "");
        let id = part.get(part.len().checked_sub(32)?..)?;
        self.plan.ids.get(&id.to_ascii_lowercase())?.as_deref()
    }

    /// Point the links in `text` at the new places, outside code.
    fn links(&self, text: &str) -> String {
        let options =
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();
        let mut open: Vec<Open> = Vec::new();
        let mut table = false;
        for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
            if let Event::End(TagEnd::Link | TagEnd::Image) = event {
                edits.extend(open.pop().and_then(|link| self.link(&link, &range, table)));
                continue;
            }
            if let Some(link) = open.last_mut() {
                link.end = link.end.max(range.end);
                match (&event, &mut link.plain) {
                    (Event::Text(more), Some(plain)) => plain.push_str(more),
                    _ => link.plain = None,
                }
            }
            match event {
                Event::Start(Tag::Table(_)) => table = true,
                Event::End(TagEnd::Table) => table = false,
                Event::Start(
                    ref tag @ (Tag::Link {
                        link_type,
                        ref dest_url,
                        ref title,
                        ..
                    }
                    | Tag::Image {
                        link_type,
                        ref dest_url,
                        ref title,
                        ..
                    }),
                ) => {
                    let image = matches!(tag, Tag::Image { .. });
                    open.push(Open {
                        start: range.start,
                        image,
                        inline: link_type == LinkType::Inline,
                        address: match link_type {
                            LinkType::Inline | LinkType::Autolink => dest_url.to_string(),
                            _ => String::new(),
                        },
                        title: !title.is_empty(),
                        end: range.start + 1 + usize::from(image),
                        plain: Some(String::new()),
                        source: text,
                    });
                }
                _ => {}
            }
        }

        edits.sort_by_key(|(range, _)| range.start);
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        for (range, new) in edits {
            if range.start < done {
                continue;
            }
            out.push_str(&text[done..range.start]);
            out.push_str(&new);
            done = range.end;
        }
        out + &text[done..]
    }

    /// What to write for a link, and in place of what; nothing when it stays.
    fn link(
        &self,
        link: &Open,
        range: &Range<usize>,
        table: bool,
    ) -> Option<(Range<usize>, String)> {
        let source = link.source;
        let wiki = |path: &str, text: &str| {
            let link = self.plan.wikilink(path, text);
            if table {
                link.replace('|', "\\|")
            } else {
                link
            }
        };
        if !link.inline {
            // `<https://notion.so/…>`
            let page = self.find_web(&link.address)?;
            return Some((range.clone(), wiki(page, "")));
        }
        let close = link.end + source[link.end..].find(|c| c != ' ')?;
        let after = source[close..].strip_prefix("](")?;
        let start = source.len() - after.trim_start_matches([' ', '\t', '\r', '\n']).len();
        let mut place = start..start + address_length(&source[start..])?;
        let mut whole = range.clone();
        let mut found = self.find(&link.address);
        if found.is_none() && !link.image {
            found = self.find_web(&link.address).map(|page| (page, ""));
        }
        if found.is_none() {
            // Markdown ends the address of `1) Plan` at its `)`. An exact match with a file in
            // the export shows where it really ends.
            let line = source[start..].lines().next()?;
            for (at, _) in line.match_indices(')').take(TRIES) {
                // Notion encodes spaces, so this is the text after the link.
                if line[..at].contains([' ', '\t']) || line[..at].contains("](") {
                    break;
                }
                if let Some(target) = self.find(&line[..at]) {
                    found = Some(target);
                    place = start..start + at;
                    whole.end = place.end + 1;
                    break;
                }
            }
        }
        let (target, part) = found?;

        let text = match &link.plain {
            Some(text) => text.clone(),
            None if table => source[link.start + 1..close].replace("\\|", "|"),
            None => source[link.start + 1..close].to_string(),
        };
        if has_ext(target, "md")
            && !link.image
            && !link.title
            && part.is_empty()
            && !text.contains(['[', ']', '\n', '\r'])
        {
            return Some((whole, wiki(target, &text)));
        }
        let new = relative(self.path, target);
        if part.is_empty() && decode(&new) == decode(&link.address) {
            return None;
        }
        Some((place, new + part))
    }

    // ---- Properties ----

    /// The property lines under the title as frontmatter, and the text without them. Nothing
    /// unless every line is understood.
    fn properties(&self, text: &str, columns: &[String]) -> Option<(String, String)> {
        let mut lines = text.split_inclusive('\n');
        let title = lines.next()?;
        let empty = lines.next()?;
        if !title.starts_with("# ") || !empty.trim().is_empty() {
            return None;
        }
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let mut front = format!("---{nl}");
        let mut used = HashSet::new();
        let mut length = title.len() + empty.len();
        for line in lines {
            length += line.len();
            let line = line.strip_suffix('\n').unwrap_or(line);
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.trim().is_empty() {
                break;
            }
            let (column, value) = columns
                .iter()
                .filter_map(|column| {
                    let value = line.strip_prefix(column.as_str())?.strip_prefix(": ")?;
                    Some((column.as_str(), value))
                })
                .max_by_key(|(column, _)| column.len())?;
            let tags = column.eq_ignore_ascii_case("tags");
            let name = if tags { "tags" } else { column };
            if !plain_key(name) || !used.insert(name.to_lowercase()) {
                return None;
            }
            let list = if tags {
                Some(tag_list(value)?)
            } else {
                self.relation(value)
            };
            front.push_str(name);
            front.push(':');
            match list {
                Some(items) => {
                    for item in items {
                        front.push_str(&format!("{nl}  - {item}"));
                    }
                }
                None if value.is_empty() => {}
                None => front.push_str(&format!(" {}", scalar(value)?)),
            }
            front.push_str(nl);
        }
        if used.is_empty() {
            return None;
        }
        front.push_str(&format!("---{nl}"));
        let rest = &text[length..];
        let empty = if rest.is_empty() { "" } else { empty };
        Some((front, format!("{title}{empty}{rest}")))
    }

    /// The pages in `Title (path.md), Title (path.md)`; nothing when any part is something else.
    fn relation(&self, value: &str) -> Option<Vec<String>> {
        let mut pages = Vec::new();
        let mut rest = value;
        loop {
            let (end, page) = rest
                .match_indices(".md)")
                .map(|(at, end)| at + end.len())
                .filter(|&end| rest[end..].is_empty() || rest[end..].starts_with(", "))
                .take(TRIES)
                .find_map(|end| {
                    let part = &rest[..end - 1];
                    part.rmatch_indices(" (")
                        .take(TRIES)
                        .filter_map(|(at, open)| self.find(&part[at + open.len()..]))
                        .find(|(path, part)| part.is_empty() && has_ext(path, "md"))
                        .map(|(path, _)| (end, path))
                })?;
            pages.push(format!("\"{}\"", self.plan.wikilink(page, "")));
            if rest[end..].is_empty() {
                return Some(pages);
            }
            rest = &rest[end + 2..];
        }
    }
}

/// How long the address at the start of `text` is, by the rules of Markdown.
fn address_length(text: &str) -> Option<usize> {
    let pointed = text.starts_with('<');
    let mut depth = 0;
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '>' if pointed => return Some(at + 1),
            _ if pointed => {}
            '(' => depth += 1,
            ')' if depth == 0 => return Some(at),
            ')' => depth -= 1,
            c if c.is_ascii_whitespace() => return Some(at),
            _ => {}
        }
    }
    None
}

/// Whether props.rs and Obsidian both read this property name as it is written.
fn plain_key(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && !name.contains(':')
        && !name.contains(" #")
        && !name.contains(char::is_control)
        && !name.starts_with(INDICATORS)
        && name != "<<"
}

/// What starts something else than text in YAML.
const INDICATORS: [char; 19] = [
    '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@', '`',
];

/// A property value in YAML, which props.rs and Obsidian read back exactly; nothing when there is
/// no such way.
fn scalar(value: &str) -> Option<String> {
    let odd = |c: char| {
        (c.is_control() && c != '\t') || matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}')
    };
    if value.contains(odd) {
        return None;
    }
    if let Some(date) = date(value) {
        return Some(date);
    }
    let plain = value.trim() == value
        && !value.is_empty()
        && !value.starts_with(INDICATORS)
        && !value.ends_with(':')
        && ![": ", ":\t", " #", "\t#"]
            .iter()
            .any(|mark| value.contains(mark))
        && !looks_typed(value);
    if plain || is_number(value) {
        return Some(value.into());
    }
    // props.rs takes the quotes off and changes nothing between them.
    if !value.contains(['"', '\\']) {
        Some(format!("\"{value}\""))
    } else if !value.contains('\'') {
        Some(format!("'{value}'"))
    } else {
        None
    }
}

/// A number that is the same after it was read and written again.
fn is_number(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
    let all_digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    all_digits(whole)
        && all_digits(part)
        && (whole == "0" || !whole.starts_with('0'))
        && digits.len() <= 15
}

/// Whether YAML could read this text as a number, a date, yes or no, or nothing.
fn looks_typed(value: &str) -> bool {
    const WORDS: [&str; 13] = [
        "null", "~", "true", "false", "yes", "no", "on", "off", "y", "n", ".inf", "+.inf", ".nan",
    ];
    WORDS.iter().any(|word| value.eq_ignore_ascii_case(word))
        || value.contains(|c: char| c.is_ascii_digit())
            && value
                .chars()
                .all(|c| c.is_ascii_hexdigit() || "+-_.,: xXoOtTzZ".contains(c))
}

/// `December 28, 2026` and `December 28, 2026 3:05 PM` the way Obsidian writes dates.
fn date(value: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let number = |text: &str, lengths: Range<usize>| {
        let ok = lengths.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
        text.parse::<u16>().ok().filter(|_| ok)
    };
    let mut words = value.split(' ');
    let month = words.next()?;
    let month = MONTHS.iter().position(|name| *name == month)? as u8 + 1;
    let day = number(words.next()?.strip_suffix(',')?, 1..3)?;
    let year = number(words.next()?, 4..5)?;
    let real = time::Month::try_from(month).ok()?;
    time::Date::from_calendar_date(year.into(), real, day.try_into().ok()?).ok()?;
    let date = format!("{year:04}-{month:02}-{day:02}");
    let Some(clock) = words.next() else {
        return Some(date);
    };
    let (hour, minute) = clock.split_once(':')?;
    let hour = number(hour, 1..3).filter(|hour| (1..=12).contains(hour))?;
    let minute = number(minute, 2..3).filter(|minute| *minute < 60)?;
    let hour = match words.next()? {
        "AM" => hour % 12,
        "PM" => hour % 12 + 12,
        _ => return None,
    };
    words
        .next()
        .is_none()
        .then(|| format!("{date}T{hour:02}:{minute:02}"))
}

/// The tags in `one, two words`, in YAML.
fn tag_list(value: &str) -> Option<Vec<String>> {
    let mut tags = Vec::new();
    for tag in value.split(',') {
        let tag: String = tag
            .trim()
            .trim_start_matches('#')
            .chars()
            .map(|c| match c {
                '_' | '-' | '/' => c,
                '\u{2000}'..='\u{206f}' | '\u{2e00}'..='\u{2e7f}' => '-',
                c if c.is_ascii_punctuation() || c.is_whitespace() || c.is_control() => '-',
                c => c,
            })
            .collect();
        if tag.is_empty() {
            continue;
        }
        let tag = match is_number(&tag) {
            // Text, or it would be a number between the tags.
            true => format!("\"{tag}\""),
            false => scalar(&tag)?,
        };
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    Some(tags)
}

/// The first record of a CSV file; nothing when a quote in it isn't closed.
fn csv_header(text: &str) -> Option<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut names = vec![String::new()];
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    let mut start = true;
    while let Some(c) = chars.next() {
        let first = std::mem::replace(&mut start, false);
        match c {
            '"' if quoted && chars.next_if_eq(&'"').is_some() => names.last_mut()?.push('"'),
            '"' if quoted => quoted = false,
            '"' if first => quoted = true,
            c if quoted => names.last_mut()?.push(c),
            ',' => {
                names.push(String::new());
                start = true;
            }
            '\n' => break,
            '\r' if chars.peek() == Some(&'\n') => {}
            c => names.last_mut()?.push(c),
        }
    }
    names.retain(|name| !name.is_empty());
    (!quoted).then_some(names)
}

// ---- Callouts ----

/// Turn `<aside>` … `</aside>` into callouts, apart from nested and unclosed ones.
fn callouts(text: &str) -> String {
    if !text.contains("<aside>") {
        return text.to_string();
    }
    let code: Vec<Range<usize>> = Parser::new_ext(text, Options::ENABLE_TABLES)
        .into_offset_iter()
        .filter(|(event, _)| matches!(event, Event::Start(Tag::CodeBlock(_)) | Event::Code(_)))
        .map(|(_, range)| range)
        .collect();
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::with_capacity(text.len());
    // Where the open `<aside>` is in `lines` and `out`, how deep they are nested now, and whether
    // it can still become a callout.
    let mut open: Option<(usize, usize)> = None;
    let mut depth = 0;
    let mut clear = true;
    // Markdown reads no code right after `<aside>`, so look for the fences as well.
    let mut fence: Option<(char, usize)> = None;
    let mut offset = 0;
    let mut in_code = code.iter().peekable();
    for (number, line) in lines.iter().enumerate() {
        let bare = line.trim();
        let start = offset + (line.len() - line.trim_start().len());
        offset += line.len();
        while in_code.next_if(|range| range.end <= start).is_some() {}
        let inside = in_code.peek().is_some_and(|range| range.start <= start);
        let marks = bare
            .chars()
            .next()
            .filter(|c| matches!(c, '`' | '~'))
            .map(|c| (c, bare.chars().take_while(|other| *other == c).count()))
            .filter(|(_, count)| *count >= 3);
        let fenced = fence.is_some() || marks.is_some();
        fence = match (fence, marks) {
            (None, Some((c, count))) if c == '~' || !bare[count..].contains('`') => {
                Some((c, count))
            }
            (Some((c, open)), Some((other, count)))
                if c == other && count >= open && bare.len() == count =>
            {
                None
            }
            (now, _) => now,
        };
        out.push_str(line);
        if inside || fenced {
            continue;
        }
        match bare {
            "<aside>" => {
                if depth == 0 {
                    open = Some((number, out.len() - line.len()));
                    clear = true;
                } else {
                    clear = false;
                }
                depth += 1;
            }
            "</aside>" if depth > 0 => {
                depth -= 1;
                if depth == 0
                    && let Some((first, at)) = open.take()
                    && clear
                    && let Some(callout) = callout(&lines[first..=number], nl)
                {
                    out.truncate(at);
                    // A quote right before or after it would become part of it.
                    if first > 0 && lines[first - 1].trim_start().starts_with('>') {
                        out.push_str(nl);
                    }
                    out.push_str(&callout);
                    if !line.ends_with('\n') {
                        out.truncate(out.len() - nl.len());
                    } else if lines.get(number + 1).is_some_and(|l| !l.trim().is_empty()) {
                        out.push_str(nl);
                    }
                }
            }
            _ if bare.contains("<aside") || bare.contains("</aside") => clear = false,
            _ => {}
        }
    }
    out
}

/// The callout for the lines from `<aside>` up to `</aside>`; nothing when they aren't all
/// indented like it.
fn callout(lines: &[&str], nl: &str) -> Option<String> {
    let indent = &lines[0][..lines[0].len() - lines[0].trim_start().len()];
    let mut inner = lines[1..lines.len() - 1]
        .iter()
        .map(|line| match line.trim_end_matches(['\r', '\n']) {
            line if line.trim().is_empty() => Some(""),
            line => line.strip_prefix(indent),
        })
        .collect::<Option<Vec<_>>>()?;
    while inner.last() == Some(&"") {
        inner.pop();
    }
    let blank = inner.iter().take_while(|line| line.is_empty()).count();
    inner.drain(..blank);

    let mut out = format!("{indent}> [!note]");
    if let Some(first) = inner.first_mut() {
        let (emoji, rest) = first.split_at(leading_emoji(first));
        if !emoji.is_empty() {
            out.push_str(&format!(" {emoji}"));
            *first = rest.trim_start();
            if first.is_empty() {
                inner.remove(0);
            }
        }
    }
    out.push_str(nl);
    for line in inner {
        let space = if line.is_empty() { "" } else { " " };
        out.push_str(&format!("{indent}>{space}{line}{nl}"));
    }
    Some(out)
}

/// How many bytes the emoji at the start of `text` takes; 0 when there is none.
fn leading_emoji(text: &str) -> usize {
    const STYLE: char = '\u{fe0f}';
    let colourful = |c: char| {
        matches!(c, '\u{1f000}'..='\u{1faff}'
            | '⌚' | '⌛' | '⏩'..='⏬' | '⏰' | '⏳' | '◽' | '◾' | '☔' | '☕' | '♈'..='♓' | '♿'
            | '⚓' | '⚡' | '⚪' | '⚫' | '⚽' | '⚾' | '⛄' | '⛅' | '⛎' | '⛔' | '⛪' | '⛲' | '⛳'
            | '⛵' | '⛺' | '⛽' | '✅' | '✊' | '✋' | '✨' | '❌' | '❎' | '❓'..='❕' | '❗'
            | '➕'..='➗' | '➰' | '➿' | '⬛' | '⬜' | '⭐' | '⭕')
    };
    let flag = |c: char| matches!(c, '\u{1f1e6}'..='\u{1f1ff}');
    let mut chars = text.char_indices().peekable();
    loop {
        let Some((at, c)) = chars.next() else {
            return text.len();
        };
        let styled = chars.next_if(|(_, c)| *c == STYLE).is_some();
        let keycap = (c.is_ascii_digit() || matches!(c, '#' | '*'))
            && chars.next_if(|(_, c)| *c == '\u{20e3}').is_some();
        if !(keycap || colourful(c) || styled && !c.is_ascii()) {
            return at;
        }
        if flag(c) {
            chars.next_if(|(_, c)| flag(*c));
        }
        // Skin colours, and the letters in the flags of Scotland and others.
        while chars
            .next_if(|(_, c)| matches!(c, '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}'))
            .is_some()
        {}
        // More of the same picture follows only after a joiner.
        if chars.next_if(|(_, c)| *c == '\u{200d}').is_none() {
            return chars.peek().map_or(text.len(), |(at, _)| *at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::OpenVault;
    use crate::props;
    use std::path::PathBuf;
    use zip::ZipWriter;
    use zip::unstable::write::FileOptionsExt;
    use zip::write::SimpleFileOptions;

    // Ids: `A` is `aaaa…`, and so on.
    fn fill(text: &str) -> String {
        let mut out = text.to_string();
        for letter in "ABCDEF".chars() {
            let id = letter.to_ascii_lowercase().to_string().repeat(32);
            out = out.replace(&format!("@{letter}"), &id);
        }
        out
    }

    /// A folder with a vault (`v`) that has one note, and room for zips.
    fn temp(tag: &str) -> (PathBuf, PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("foxnotes-notion-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let vault = dir.join("v");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join(".obsidian/app.json"), "{}").unwrap();
        fs::write(vault.join("mine.md"), "one").unwrap();
        (dir, vault)
    }

    fn zip_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, bytes) in files {
            let name = fill(name);
            if name.ends_with('/') {
                zip.add_directory(name, SimpleFileOptions::default())
                    .unwrap();
            } else {
                zip.start_file(name, SimpleFileOptions::default()).unwrap();
                zip.write_all(bytes).unwrap();
            }
        }
        zip.finish().unwrap().into_inner()
    }

    fn write_zip(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join("export.zip");
        fs::write(&path, zip_bytes(files)).unwrap();
        path
    }

    /// Every path below `dir` with its content (folders have none), hidden ones too.
    fn tree(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
        let mut all = BTreeMap::new();
        let mut dirs = vec![dir.to_path_buf()];
        while let Some(next) = dirs.pop() {
            for entry in fs::read_dir(next).unwrap() {
                let path = entry.unwrap().path();
                let rel = path.strip_prefix(dir).unwrap().to_str().unwrap();
                let rel = rel.replace('\\', "/");
                if path.is_dir() {
                    all.insert(rel, None);
                    dirs.push(path);
                } else {
                    all.insert(rel, Some(fs::read(&path).unwrap()));
                }
            }
        }
        all
    }

    /// Import the files and return the texts of what arrived, by path; folders have none.
    fn import(tag: &str, files: &[(&str, &str)]) -> BTreeMap<String, Option<String>> {
        let (dir, vault) = temp(tag);
        let files: Vec<(&str, String)> = files.iter().map(|(n, t)| (*n, fill(t))).collect();
        let files: Vec<(&str, &[u8])> = files.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
        let zip = write_zip(&dir, &files);
        let before = fs::read(&zip).unwrap();
        let done = import_notion(&vault, &zip).unwrap();
        assert_eq!(fs::read(&zip).unwrap(), before, "the zip changed");
        let all = tree(&vault.join(&done.folder));
        assert_eq!(
            done.files,
            all.values().filter(|t| t.is_some()).count() as u64
        );
        fs::remove_dir_all(&dir).unwrap();
        all.into_iter()
            .map(|(name, bytes)| (name, bytes.map(|b| String::from_utf8(b).unwrap())))
            .collect()
    }

    fn names(all: &BTreeMap<String, Option<String>>) -> Vec<&str> {
        all.keys().map(String::as_str).collect()
    }

    /// What the page `Page` with this text becomes, next to some other files.
    fn page(tag: &str, text: &str) -> String {
        let all = import(
            tag,
            &[
                ("Page @A.md", text),
                ("Page @A/Žąsys 🦊 @B.md", ""),
                ("Page @A/pic (1) 100%.png", "png"),
                ("Page @A/Table @C.csv", "Name\n"),
                ("Page @A/1) Plan @D.md", ""),
            ],
        );
        all["Page.md"].clone().unwrap()
    }

    #[test]
    fn names_lose_their_ids_and_a_page_keeps_its_folder() {
        let all = import(
            "ids",
            &[
                (
                    "Šuo 🐕 @A.md",
                    "[Sub](%C5%A0uo%20%F0%9F%90%95%20@A/Sub%20@B.md)",
                ),
                (
                    "Šuo 🐕 @A/Sub @B.md",
                    "[Up](../%C5%A0uo%20%F0%9F%90%95%20@A.md)",
                ),
                ("Šuo 🐕 @A/Sub @B/deep.png", "x"),
                // A newer export: no id in the folder's name.
                ("New @C.md", "![](New/pic.png)"),
                ("New/pic.png", "x"),
                ("New/Table @D.csv", "Name\n"),
                ("New/Table/Row @E.md", ""),
                ("Empty @F/", ""),
            ],
        );
        assert_eq!(
            names(&all),
            [
                "Empty",
                "New",
                "New.md",
                "New/Table",
                "New/Table.csv",
                "New/Table/Row.md",
                "New/pic.png",
                "Šuo 🐕",
                "Šuo 🐕.md",
                "Šuo 🐕/Sub",
                "Šuo 🐕/Sub.md",
                "Šuo 🐕/Sub/deep.png",
            ]
        );
        assert_eq!(all["Šuo 🐕.md"].as_deref(), Some("[[Sub]]"));
        assert_eq!(all["Šuo 🐕/Sub.md"].as_deref(), Some("[[Šuo 🐕|Up]]"));
        assert_eq!(all["New.md"].as_deref(), Some("![](New/pic.png)"));
    }

    #[test]
    fn names_that_clash_get_numbers_and_pairs_stay_together() {
        let all = import(
            "clash",
            &[
                ("ŽĄSIS @A.md", "a"),
                ("ŽĄSIS @A/a.png", "a"),
                ("žąsis @B.md", "b"),
                ("žąsis @B/b.png", "b"),
                ("žąsis 2 @C.md", "c"),
                // Fits both pages, so it belongs to neither.
                ("Two @D.md", "d"),
                ("Two @E.md", "e"),
                ("Two/x.png", "x"),
                ("What? @F.md", "f"),
                ("What* @F/f.png", "f"),
            ],
        );
        assert_eq!(all["ŽĄSIS.md"].as_deref(), Some("a"));
        assert_eq!(all["ŽĄSIS/a.png"].as_deref(), Some("a"));
        assert_eq!(all["žąsis 2.md"].as_deref(), Some("c"));
        assert_eq!(all["žąsis 3.md"].as_deref(), Some("b"));
        assert_eq!(all["žąsis 3/b.png"].as_deref(), Some("b"));
        assert_eq!(all["Two.md"].as_deref(), Some("d"));
        assert_eq!(all["Two 2.md"].as_deref(), Some("e"));
        assert_eq!(all["Two/x.png"].as_deref(), Some("x"));
        assert_eq!(all["What-.md"].as_deref(), Some("f"));
        assert_eq!(all["What-/f.png"].as_deref(), Some("f"));
    }

    #[test]
    fn titles_become_safe_names() {
        for (title, name) in [
            (
                "a<b>c:d\"e/f\\g|h?i*j#k^l[m]n",
                "a-b-c-d-e-f-g-h-i-j-k-l-m-n",
            ),
            ("CON", "_CON"),
            ("nul.txt", "_nul.txt"),
            ("Com1", "_Com1"),
            ("lpt²", "_lpt²"),
            ("COM10", "COM10"),
            ("Console", "Console"),
            ("dots... ", "dots"),
            (" .. ", "Untitled"),
            ("..", "Untitled"),
            ("../../x", "-..-x"),
            (".hidden", "hidden"),
            ("", "Untitled"),
            ("a\u{0}\nb", "a  b"),
            ("Ąžuolas 🦊", "Ąžuolas 🦊"),
        ] {
            assert_eq!(clean(title), name, "{title}");
        }
        assert_eq!(clean(&"🦊".repeat(200)).encode_utf16().count(), 200);

        let all = import(
            "titles",
            &[
                (" @A.md", ""),
                ("aux @B.md", ""),
                (".NET @C.md", "kept"),
                ("ab:c @D.md", ""),
            ],
        );
        assert_eq!(names(&all), ["NET.md", "Untitled.md", "_aux.md", "ab-c.md"]);
    }

    #[test]
    fn a_table_is_kept_once_when_both_are_the_same() {
        let all = import(
            "all",
            &[
                ("Same @A.csv", "Name\nx"),
                ("Same @A_all.csv", "Name\nx"),
                ("Other @B.csv", "Name\nx"),
                ("Other @B_all.csv", "Name\nx\ny"),
                ("Alone @C_all.csv", "Name"),
                ("my_all.csv", "Name"),
                (
                    "Links @D.md",
                    "[a](Same%20@A_all.csv) [b](Other%20@B_all.csv) [c](Alone%20@C_all.csv)",
                ),
            ],
        );
        assert_eq!(
            names(&all),
            [
                "Alone.csv",
                "Links.md",
                "Other all.csv",
                "Other.csv",
                "Same.csv",
                "my_all.csv",
            ]
        );
        assert_eq!(all["Other all.csv"].as_deref(), Some("Name\nx\ny"));
        assert_eq!(
            all["Links.md"].as_deref(),
            Some("[a](Same.csv) [b](Other%20all.csv) [c](Alone.csv)")
        );
    }

    #[test]
    fn links_become_wikilinks_or_get_their_new_path() {
        let geese = "Page%20@A/%C5%BD%C4%85sys%20%F0%9F%A6%8A%20@B.md";
        let cases = [
            (format!("[Žąsys 🦊]({geese}) x"), "[[Žąsys 🦊]] x"),
            (format!("a [birds]({geese})."), "a [[Žąsys 🦊|birds]]."),
            (format!("[]({geese})"), "[[Žąsys 🦊]]"),
            (format!("[a \\* b]({geese})"), "[[Žąsys 🦊|a * b]]"),
            (format!("[**b** c]({geese})"), "[[Žąsys 🦊|**b** c]]"),
            (
                format!("[a \\[b\\]]({geese})"),
                "[a \\[b\\]](Page/%C5%BD%C4%85sys%20%F0%9F%A6%8A.md)",
            ),
            (
                format!("[a\nb]({geese})"),
                "[a\nb](Page/%C5%BD%C4%85sys%20%F0%9F%A6%8A.md)",
            ),
            (
                format!("[b]({geese}#part)"),
                "[b](Page/%C5%BD%C4%85sys%20%F0%9F%A6%8A.md#part)",
            ),
            (
                format!("| a |\n| --- |\n| [x]({geese}) [Žąsys 🦊]({geese}) [a\\|b]({geese}) |\n"),
                "| a |\n| --- |\n| [[Žąsys 🦊\\|x]] [[Žąsys 🦊]] [[Žąsys 🦊\\|a\\|b]] |\n",
            ),
            (
                "![p](Page%20@A/pic%20%281%29%20100%25.png) [t](Page%20@A/Table%20@C.csv)"
                    .to_string(),
                "![p](Page/pic%20%281%29%20100%25.png) [t](Page/Table.csv)",
            ),
            (
                "![p](Page%20@A/pic%20(1)%20100%25.png)".to_string(),
                "![p](Page/pic%20%281%29%20100%25.png)",
            ),
            (
                format!("[![p](Page%20@A/pic%20(1)%20100%25.png)]({geese})"),
                "[![p](Page/pic%20%281%29%20100%25.png)](Page/%C5%BD%C4%85sys%20%F0%9F%A6%8A.md)",
            ),
            // Markdown itself would end these addresses at the first `)`.
            (
                "[1) Plan](Page%20@A/1)%20Plan%20@D.md)!".to_string(),
                "[[1) Plan]]!",
            ),
            (
                "[gone](gone) [x](Page%20@A/../Page%20@A.md)".to_string(),
                "[gone](gone) [[Page|x]]",
            ),
        ];
        for (number, (text, expected)) in cases.iter().enumerate() {
            assert_eq!(page(&format!("link{number}"), text), *expected, "{text}");
        }
    }

    #[test]
    fn links_to_notion_lead_to_the_page_when_it_is_there() {
        assert_eq!(
            page(
                "web",
                "[a](https://www.notion.so/me/Birds-@B?pvs=4) [b](https://x.notion.site/@B) \
                 <https://notion.so/@B> [c](https://www.notion.so/@E) \
                 [d](https://notnotion.so/@B) [e](https://example.com/@B) [f](gone%20@F.md)"
            ),
            fill(
                "[[Žąsys 🦊|a]] [[Žąsys 🦊|b]] [[Žąsys 🦊]] [c](https://www.notion.so/@E) \
                 [d](https://notnotion.so/@B) [e](https://example.com/@B) [f](gone%20@F.md)"
            )
        );
    }

    #[test]
    fn code_is_left_alone() {
        let link = "[x](Page%20@A/Table%20@C.csv)";
        for (number, text) in [
            format!("```\n{link}\n<aside>\na\n</aside>\n```\n"),
            format!("~~~md\n{link}\n```\n<aside>\na\n</aside>\n~~~\n"),
            format!("`{link}` and ``{link}``\n"),
            format!("a\n\n    {link}\n    <aside>\n    a\n    </aside>\n"),
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(page(&format!("code{number}"), text), fill(text));
        }
    }

    #[test]
    fn a_name_that_exists_twice_is_linked_by_its_path() {
        let (dir, vault) = temp("twice");
        fs::write(vault.join("ĄŽUOLAS.md"), "mine").unwrap();
        fs::create_dir(vault.join("notion IMPORT")).unwrap();
        let text = fill("[Ąžuolas](%C4%84%C5%BEuolas%20@B.md) [t](D/Row%20@C.md) [r](Row%20@D.md)");
        let zip = write_zip(
            &dir,
            &[
                ("Page @A.md", text.as_bytes()),
                ("Ąžuolas @B.md", b""),
                ("D/Row @C.md", b""),
                ("Row @D.md", b""),
            ],
        );
        assert_eq!(
            import_notion(&vault, &zip).unwrap().folder,
            "Notion import 2"
        );
        assert_eq!(
            fs::read_to_string(vault.join("Notion import 2/Page.md")).unwrap(),
            "[[Notion import 2/Ąžuolas|Ąžuolas]] [[Notion import 2/D/Row|t]] \
             [[Notion import 2/Row|r]]"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    /// What a row of a table with these columns becomes.
    fn row(tag: &str, columns: &str, text: &str) -> String {
        let all = import(
            tag,
            &[
                ("Db @A.csv", columns),
                ("Db @A/Row @B.md", text),
                ("Db @A/Other, one (a) @C.md", ""),
                ("Db @A/Two @D.md", ""),
            ],
        );
        all["Db/Row.md"].clone().unwrap()
    }

    #[test]
    fn row_properties_become_frontmatter_that_reads_back() {
        let columns =
            "\u{feff}Name,Status,\"Due, by\",Tags,\"Say \"\"hi\"\"\",A,B,C,D,E,F,G,H,I\r\n";
        let text = "# Row\n\nStatus: In progress\nDue, by: December 28, 2026 3:05 PM\n\
                    Tags: Two words, žalia, C#, 2024\nSay \"hi\": a: b\nA: 007\nB: No\nC: 12.5\n\
                    D: # \"x\"\nE: Other, one (a) (Other,%20one%20(a)%20@C.md), Two (Two%20@D.md)\n\
                    F: Two (Two%20@D.md), gone (gone.md)\nG: May 3, 2026\nH: it's \"so\"\nI: 2026-01-02\n\
                    \nBody\n";
        let note = row("props", columns, text);
        assert_eq!(
            note,
            fill(
                "---\nStatus: In progress\nDue, by: 2026-12-28T15:05\ntags:\n  - Two-words\n  \
                 - žalia\n  - C-\n  - \"2024\"\nSay \"hi\": \"a: b\"\nA: \"007\"\nB: \"No\"\nC: 12.5\n\
                 D: '# \"x\"'\nE:\n  - \"[[Other, one (a)]]\"\n  - \"[[Two]]\"\n\
                 F: Two (Two%20@D.md), gone (gone.md)\nG: 2026-05-03\nH: it's \"so\"\n\
                 I: \"2026-01-02\"\n---\n# Row\n\nBody\n"
            )
        );
        let read = props::properties(&note);
        for (name, value) in [
            ("Status", "In progress"),
            ("Due, by", "2026-12-28T15:05"),
            ("tags", "Two-words, žalia, C-, 2024"),
            ("Say \"hi\"", "a: b"),
            ("A", "007"),
            ("B", "No"),
            ("C", "12.5"),
            ("D", "# \"x\""),
            ("E", "[[Other, one (a)]], [[Two]]"),
            ("H", "it's \"so\""),
            ("I", "2026-01-02"),
        ] {
            assert_eq!(read[name], value, "{name}");
        }
        // The line endings stay.
        assert_eq!(
            row(
                "crlf",
                "Name,A\r\n",
                "# Row\r\n\r\nA: x\r\n\r\nBody\r\nmore"
            ),
            "---\r\nA: x\r\n---\r\n# Row\r\n\r\nBody\r\nmore"
        );
        assert_eq!(row("only", "A", "# Row\n\nA: x"), "---\nA: x\n---\n# Row\n");
    }

    #[test]
    fn values_read_back_exactly_or_not_at_all() {
        for value in [
            "",
            " x ",
            "- a",
            "[a, b]",
            "{a}",
            "a #b",
            "a:",
            "true",
            "null",
            "~",
            "1_000",
            "0x1F",
            "12:30",
            "-5 °C",
            "+370 600 00000",
            "1e5",
            "'a'",
            "\"a\"",
            "C:\\x \"y\"",
            "@me",
            "Žąsis 🦊",
            "12345678901234567890",
            "3.14",
            "-7",
            "yes",
            "a, b",
            "December 32, 2026",
            "December 1, 2026 13:00 PM",
            "December 1, 2026 → December 2, 2026",
            "2026",
        ] {
            let note = format!("---\nk: {}\n---\n", scalar(value).unwrap());
            assert_eq!(props::properties(&note)["k"], value);
        }
        for text in ["2026-12-28", "007", "No", "1:2", "1.", "0b1", "null", "=1"] {
            let shown = scalar(text).unwrap();
            assert!(shown.starts_with('"') || text == "=1", "{shown}");
        }
        assert_eq!(scalar("12").as_deref(), Some("12"));
        for lost in ["# it's \"so\"", "a\u{7}", "a\u{2028}b"] {
            assert_eq!(scalar(lost), None);
        }
        assert_eq!(date("February 29, 2028").as_deref(), Some("2028-02-29"));
        assert_eq!(
            date("May 1, 2026 12:00 AM").as_deref(),
            Some("2026-05-01T00:00")
        );
        assert_eq!(
            date("May 1, 2026 12:30 PM").as_deref(),
            Some("2026-05-01T12:30")
        );
        for text in [
            "February 29, 2027",
            "May 1, 2026 0:30 AM",
            "1 May 2026",
            "May 1, 2026 1:00 PM (GMT)",
        ] {
            assert_eq!(date(text), None, "{text}");
        }
    }

    #[test]
    fn only_a_clear_property_block_is_changed() {
        for (number, text) in [
            // Not every line is a property.
            "# Row\n\nNote: something\nand more\n",
            "# Row\n\nOther: something\n",
            "# Row\n\nNote:something\n",
            "# Row\nNote: something\n",
            "Row\n\nNote: something\n",
            "---\nx: y\n---\n# Row\n\nNote: something\n",
            "# Row\n\nNote: one\nNote: two\n",
            "# Row\n\nNote: # it's \"so\"\n",
            // props.rs can't read this name back.
            "# Row\n\na:b: x\n",
            "# Row\n\n#x: y\n",
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(
                row(&format!("block{number}"), "Name,Note,a:b,#x\n", text),
                *text
            );
        }
        // An ordinary page, also one with the name of a column.
        assert_eq!(
            page("ordinary", "# Page\n\nNote: something\n"),
            "# Page\n\nNote: something\n"
        );
        let all = import(
            "deep",
            &[
                ("Db @A.csv", "Name,Note"),
                ("Db @A/Row @B/Sub @C.md", "# Sub\n\nNote: x\n"),
                ("Db @A/Row @B.md", "# Row\n\nNote: x\n"),
            ],
        );
        assert_eq!(all["Db/Row/Sub.md"].as_deref(), Some("# Sub\n\nNote: x\n"));
        assert_eq!(
            all["Db/Row.md"].as_deref(),
            Some("---\nNote: x\n---\n# Row\n")
        );
    }

    #[test]
    fn csv_headers() {
        let read = |text: &str| csv_header(text).map(|names| names.join("|"));
        assert_eq!(read("a,b\nc,d").as_deref(), Some("a|b"));
        assert_eq!(
            read("\u{feff}\"a, \"\"b\"\"\",\"c\r\nd\",e\r\nf").as_deref(),
            Some("a, \"b\"|c\r\nd|e")
        );
        assert_eq!(read("a\"b,,c").as_deref(), Some("a\"b|c"));
        assert_eq!(read("").as_deref(), Some(""));
        assert_eq!(read("\"open"), None);
    }

    #[test]
    fn asides_become_callouts() {
        for (text, expected) in [
            (
                "a\n\n<aside>\n💡 Tip\n\n- one\n    - two\n</aside>\n\nb\n",
                "a\n\n> [!note] 💡\n> Tip\n>\n> - one\n>     - two\n\nb\n",
            ),
            ("<aside>\nNo emoji\n</aside>", "> [!note]\n> No emoji"),
            (
                "> quote\n<aside>\nℹ️\n\nx\n</aside>\nnext",
                "> quote\n\n> [!note] ℹ️\n>\n> x\n\nnext",
            ),
            (
                "- a\n\n    <aside>\n    👩🏽‍💻 x\n\n    </aside>\n",
                "- a\n\n    > [!note] 👩🏽‍💻\n    > x\n",
            ),
            ("<aside>\r\n1️⃣ x\r\n</aside>\r\n", "> [!note] 1️⃣\r\n> x\r\n"),
            ("<aside>\n</aside>\n", "> [!note]\n"),
            (
                "<aside>\n```\n</aside>\n```\n</aside>\n",
                "> [!note]\n> ```\n> </aside>\n> ```\n",
            ),
            // The text of a callout is still text.
            ("<aside>\n1 apple\n</aside>\n", "> [!note]\n> 1 apple\n"),
        ] {
            assert_eq!(callouts(text), expected);
        }
        for same in [
            "<aside>\na\n<aside>\nb\n</aside>\nc\n</aside>\n",
            "<aside>\nnever closed\n",
            "</aside>\n",
            "<aside>one line</aside>\n",
            "<aside>\na</aside>\n",
            "    <aside>\n    a\nb\n    </aside>\n",
        ] {
            assert_eq!(callouts(same), same);
        }
        assert_eq!(leading_emoji("🇱🇹 x"), 8);
        assert_eq!(leading_emoji("⭐⭐"), 3);
        assert_eq!(leading_emoji("★ x"), 0);
        assert_eq!(leading_emoji("1 x"), 0);
        // Links in it are found too.
        assert_eq!(
            page(
                "aside",
                "<aside>\n📌 [t](Page%20@A/1)%20Plan%20@D.md)\n\n</aside>\n"
            ),
            "> [!note] 📌\n> [[1) Plan|t]]\n"
        );
    }

    #[test]
    fn zips_in_the_zip_are_merged() {
        let (dir, vault) = temp("parts");
        let one = zip_bytes(&[
            (
                "Page @A.md",
                fill("[Sub](Page%20@A/Sub%20@B.md)").as_bytes(),
            ),
            ("Page @A/notes.zip", b"somebody's zip"),
        ]);
        let two = zip_bytes(&[("Page @A/Sub @B.md", b"two"), ("Page @A/old.md", b"\xfeas")]);
        let zip = write_zip(
            &dir,
            &[("x/Export-Part-1.zip", &one), ("x/Export-Part-2.zip", &two)],
        );
        let done = import_notion(&vault, &zip).unwrap();
        assert_eq!((done.files, done.links), (4, 0));
        let all = tree(&vault.join("Notion import"));
        assert_eq!(
            all.keys().collect::<Vec<_>>(),
            [
                "Page",
                "Page.md",
                "Page/Sub.md",
                "Page/notes.zip",
                "Page/old.md"
            ]
        );
        assert_eq!(all["Page.md"].as_deref(), Some(&b"[[Sub]]"[..]));
        // Not UTF-8, so as it was.
        assert_eq!(all["Page/old.md"].as_deref(), Some(&b"\xfeas"[..]));
        assert_eq!(fs::read_dir(&vault).unwrap().count(), 3);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hidden_files_and_links_are_skipped() {
        let (dir, vault) = temp("hidden");
        let mut zip = ZipWriter::new(io::Cursor::new(Vec::new()));
        let plain = SimpleFileOptions::default();
        for name in ["a.md", ".obsidian/app.json", "b/.x.md", "./c//d.md"] {
            zip.start_file(name, plain).unwrap();
        }
        zip.add_symlink("link.md", "../../mine.md", plain).unwrap();
        let path = dir.join("export.zip");
        fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
        let done = import_notion(&vault, &path).unwrap();
        assert_eq!((done.files, done.links), (2, 1));
        let all = tree(&vault.join("Notion import"));
        assert_eq!(all.keys().collect::<Vec<_>>(), ["a.md", "c", "c/d.md"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The error of an import that must fail and leave the vault as it was.
    fn refused(dir: &Path, vault: &Path, bytes: &[u8], limits: &Limits) -> String {
        let zip = dir.join("export.zip");
        fs::write(&zip, bytes).unwrap();
        let before = tree(vault);
        let e = import_notion_with(vault, &zip, limits, || {}).unwrap_err();
        assert_eq!(tree(vault), before, "{e}");
        assert_eq!(fs::read(&zip).unwrap(), bytes);
        e
    }

    /// `c:evil.md` would be a place on drive C, if the colon got as far as the disk.
    #[test]
    fn a_colon_in_a_title_never_reaches_the_disk() {
        let (dir, vault) = temp("colon");
        let zip = zip_bytes(&[
            ("c:evil.md", b"x"),
            ("D: plans/E: more/f:x.md", b"x"),
            ("a.md:stream", b"x"),
        ]);
        let path = dir.join("export.zip");
        fs::write(&path, zip).unwrap();
        assert_eq!(import_notion(&vault, &path).unwrap().files, 3);
        let files: Vec<String> = tree(&vault.join("Notion import")).into_keys().collect();
        assert_eq!(
            files,
            [
                "D- plans",
                "D- plans/E- more",
                "D- plans/E- more/f-x.md",
                "a.md-stream",
                "c-evil.md"
            ]
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unsafe_and_wrong_zips_are_refused() {
        let (dir, vault) = temp("refused");
        for name in [
            "../evil.md",
            "a/../../evil.md",
            "/evil.md",
            "C:/evil.md",
            "C:/a/evil.md",
            "..\\evil.md",
            "a\\evil.md",
            "\\\\server\\evil.md",
        ] {
            let zip = zip_bytes(&[("a.md", b"x"), (name, b"x")]);
            let e = refused(&dir, &vault, &zip, &LIMITS);
            assert!(e.contains(name), "{e}");
            // The same inside a zip in the zip.
            let outer = zip_bytes(&[("Part-1.zip", &zip)]);
            let e = refused(&dir, &vault, &outer, &LIMITS);
            assert!(e.contains(name), "{e}");
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);

        let good = zip_bytes(&[("a.md", b"0123456789"), ("b.png", b"0123456789")]);
        let few = Limits {
            entries: 1,
            bytes: 100,
        };
        let small = Limits {
            entries: 9,
            bytes: 19,
        };
        for (bytes, limits, message) in [
            (
                zip_bytes(&[("a.html", b"x")]),
                &LIMITS,
                "pick \"Markdown & CSV\"",
            ),
            (
                zip_bytes(&[("a.png", b"x")]),
                &LIMITS,
                "isn't a Notion export",
            ),
            (zip_bytes(&[]), &LIMITS, "isn't a Notion export"),
            (b"not a zip".to_vec(), &LIMITS, "damaged"),
            (good[..good.len() - 30].to_vec(), &LIMITS, "damaged"),
            (
                zip_bytes(&[("Part-1.zip", b"not a zip")]),
                &LIMITS,
                "Part-1.zip is damaged",
            ),
            (good.clone(), &few, "more than 1 files"),
            (good, &small, "too big"),
        ] {
            let e = refused(&dir, &vault, &bytes, limits);
            assert!(e.contains(message), "{message}: {e}");
        }

        let mut locked = ZipWriter::new(io::Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().with_deprecated_encryption(b"x");
        locked.start_file("a.md", options.unwrap()).unwrap();
        locked.write_all(b"secret").unwrap();
        let locked = locked.finish().unwrap().into_inner();
        let e = refused(&dir, &vault, &locked, &LIMITS);
        assert!(e.contains("password"), "{e}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_import_that_fails_halfway_leaves_nothing() {
        let (dir, vault) = temp("half");
        let stored =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut zip = ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, text) in [("a.md", "fine"), ("b/c.png", "PICTURE"), ("z.md", "fine")] {
            zip.start_file(name, stored).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        let good = zip.finish().unwrap().into_inner();
        let at = good.windows(7).position(|part| part == b"PICTURE").unwrap();
        let mut bad = good.clone();
        bad[at] = b'p';
        let e = refused(&dir, &vault, &bad, &LIMITS);
        assert!(e.contains("b/c.png"), "{e}");
        // Says it is shorter than it is, in both places.
        let size = 7u32.to_le_bytes();
        let mut short = good.clone();
        for at in (0..good.len() - 4).filter(|&at| good[at..at + 4] == size) {
            short[at] = 6;
        }
        refused(&dir, &vault, &short, &LIMITS);

        // The name is taken by the end.
        let zip = dir.join("export.zip");
        fs::write(&zip, &good).unwrap();
        let taken = || fs::create_dir(vault.join("notion import")).unwrap();
        let e = import_notion_with(&vault, &zip, &LIMITS, taken).unwrap_err();
        assert!(e.contains("try again"), "{e}");
        assert_eq!(
            fs::read_dir(vault.join("notion import")).unwrap().count(),
            0
        );
        assert_eq!(fs::read_dir(&vault).unwrap().count(), 3);
        assert_eq!(
            import_notion(&vault, &zip).unwrap().folder,
            "Notion import 2"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn imported_pages_are_linked_in_the_index() {
        let (dir, vault) = temp("index");
        let open = OpenVault::default();
        assert_eq!(open.open(&vault, &dir.join("cache")).unwrap().len(), 1);
        // Running as in the app: its look at the new files must not stop the final rename.
        let watcher = crate::watcher::watch_vault(&vault, |_| {}).unwrap();
        let zip = write_zip(
            &dir,
            &[
                (
                    "Šuo @A.md",
                    fill("[Db](%C5%A0uo%20@A/One%20@B.md)").as_bytes(),
                ),
                ("Šuo @A/Db @C.csv", b"Name,Rel,Tags"),
                (
                    "Šuo @A/Db @C/Row @D.md",
                    fill("# Row\n\nRel: One (../One%20@B.md)\nTags: big one\n").as_bytes(),
                ),
                ("Šuo @A/One @B.md", b"burok\xc4\x97liai"),
            ],
        );
        import_notion(&vault, &zip).unwrap();
        let one = "Notion import/Šuo/One.md";
        assert_eq!(open.list().unwrap().len(), 4);
        assert_eq!(open.search("burokėliai").unwrap()[0].path, one);
        assert_eq!(
            open.backlinks(one).unwrap(),
            ["Notion import/Šuo.md", "Notion import/Šuo/Db/Row.md"]
        );
        drop(watcher);
        fs::remove_dir_all(&dir).unwrap();
    }
}
