//! Export as web pages: turns each note into a page that opens from the file system, offline.
//! Notes can hold text clipped from websites, so nothing in a note may run or reach outside:
//! raw HTML is escaped apart from `HARMLESS`, a local address is written only when it leads to
//! an exported file, and every page forbids scripts, frames and forms. Comments, which Obsidian
//! hides, are taken out before any of these checks. The page that is printed as a PDF (pdf.rs)
//! comes from here too.

use crate::props;
use pulldown_cmark::{
    BlockQuoteKind, CowStr, Event, LinkType, Options, Parser, Tag, TagEnd, TextMergeStream, html,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

/// Raw HTML that is kept, only when written without attributes. `br` has no closing tag.
const HARMLESS: &[&str] = &["br", "sub", "sup", "u", "kbd", "mark", "details", "summary"];

/// Raw tags open inside each other past this are dropped: a page never needs them.
const DEEPEST: usize = 200;

/// How often a note is parsed again while its `%%` comments are taken out. After that `%%` counts
/// as a comment in code too, so a note made to be slow hides too much rather than too little.
const ROUNDS: usize = 200;

/// Files a browser shows as a picture. Other embeds become links.
const PICTURES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "svg", "bmp", "ico",
];

/// No scripts, frames or forms. Pictures come from https or the unpacked folder (`'self'` covers
/// it in Chrome and Firefox).
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; \
    img-src 'self' https:; base-uri 'none'; form-action 'none'";

/// The page for a PDF gets pictures only from where it comes from itself: the scheme in pdf.rs.
#[cfg(any(windows, test))]
pub const PRINT_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; \
    img-src 'self'; base-uri 'none'; form-action 'none'";

/// The colours are Nature Fox from DESIGN.md.
const STYLE: &str = "
:root{color-scheme:light dark;--bg:#FBF7F1;--surface:#FFFFFF;--surface-2:#F1EAE0;--text:#1E1A16;--text-muted:#6B6259;--accent:#A84E0E;--border:#E0D6C8}
@media screen and (prefers-color-scheme:dark){:root{--bg:#14110E;--surface:#1E1A16;--surface-2:#2A2420;--text:#F2ECE4;--text-muted:#A89E92;--accent:#F28C3A;--border:#3A322B}}
body{max-width:720px;margin:0 auto;padding:24px 16px 48px;background:var(--bg);color:var(--text);font:16px/1.7 system-ui,sans-serif;overflow-wrap:break-word}
h1,h2,h3,h4,h5,h6{margin:32px 0 8px;line-height:1.3}
a{color:var(--accent)}
nav{font-size:14px}
img{max-width:100%;height:auto}
pre,code,kbd{font-family:ui-monospace,Consolas,monospace;font-size:14px}
code,kbd{padding:0 4px;border-radius:4px;background:var(--surface-2)}
pre{padding:12px 16px;border-radius:8px;background:var(--surface-2);overflow-x:auto}
pre code{padding:0}
table{display:block;max-width:100%;overflow-x:auto;border-collapse:collapse}
th,td{padding:4px 12px;border:1px solid var(--border);text-align:left}
blockquote{margin:16px 0;padding:0 16px;border-left:4px solid var(--border)}
blockquote.markdown-alert-note{padding:4px 16px;border-color:var(--accent);border-radius:8px;background:var(--surface)}
.markdown-alert-note>p:first-child{font-weight:600}
li>input{margin:0 8px 0 0}
hr{border:0;border-top:1px solid var(--border)}
mark{background:var(--surface-2);color:inherit;border-bottom:2px solid var(--accent)}
.missing{color:var(--text-muted);text-decoration:underline dashed}
.properties{font-size:14px;color:var(--text-muted)}
.footnote{font-size:14px}
.footnote>p:first-of-type{display:inline}
@media print{body{max-width:none;padding:0;background:none}nav{display:none}pre{white-space:pre-wrap}pre,blockquote,img,tr{break-inside:avoid}}
";

/// For paper: black on white, the other colours are Nature Fox (light). A picture is never taller
/// than an A4 page, and long words and code lines wrap because paper can't scroll.
/// Only tables with few columns keep short words whole; a wide one must fit first.
#[cfg(any(windows, test))]
const PRINT_STYLE: &str = "
:root{color-scheme:only light;--bg:#FFFFFF;--surface-2:#F1EAE0;--text:#000000;--text-muted:#6B6259;--accent:#A84E0E;--border:#E0D6C8}
body{margin:0;background:var(--bg);color:var(--text);font:11pt/1.5 system-ui,sans-serif;overflow-wrap:anywhere}
h1,h2,h3,h4,h5,h6{margin:16pt 0 6pt;line-height:1.3;break-after:avoid;break-inside:avoid}
h1:first-child{margin-top:0}
a{color:var(--accent)}
img{max-width:100%;max-height:240mm;height:auto;object-fit:contain;object-position:left top;break-inside:avoid}
pre,code,kbd{font-family:ui-monospace,Consolas,monospace;font-size:9.5pt}
code,kbd{padding:0 3pt;border-radius:3pt;background:var(--surface-2)}
pre{padding:8pt 12pt;border-radius:6pt;background:var(--surface-2);white-space:pre-wrap;break-inside:avoid}
pre code{padding:0}
table{max-width:100%;margin:12pt 0;border-collapse:collapse}
tr{break-inside:avoid}
th,td{padding:3pt 9pt;border:1px solid var(--border);text-align:left}
th{background:var(--surface-2)}
table:not(:has(th:nth-child(7))) :is(th,td){min-width:4em}
table:has(th:nth-child(9)){font-size:8pt}
table:has(th:nth-child(9)) :is(th,td){padding:2pt}
blockquote{margin:12pt 0;padding:0 12pt;border-left:3pt solid var(--border)}
blockquote.markdown-alert-note{padding:3pt 12pt;border-color:var(--accent)}
.markdown-alert-note>p:first-child{font-weight:600;break-after:avoid}
li>input{margin:0 6pt 0 0}
hr{border:0;border-top:1px solid var(--border)}
mark{background:var(--surface-2);color:inherit;border-bottom:1.5pt solid var(--accent)}
.missing{color:var(--text-muted);text-decoration:underline dashed}
.properties{font-size:9.5pt;color:var(--text-muted)}
.footnote{font-size:9.5pt}
.footnote>p:first-of-type{display:inline}
";

/// What the export holds: which page each note becomes and where links lead.
pub struct Site {
    title: String,
    index: String,
    /// Exported note to its page, both as paths in the zip.
    pages: BTreeMap<String, String>,
    /// Every note of the vault, by lower-case path without `.md` and by lower-case name. Notes
    /// outside the export are here too, so a link to one never leads to a namesake.
    notes: HashMap<String, String>,
    /// Exported files by lower-case path.
    files: HashMap<String, String>,
    /// Exported files that aren't notes, by lower-case file name, the least deep first.
    names: HashMap<String, Vec<String>>,
}

/// Where a link or embed leads.
enum Place {
    Web(String),
    /// An exported file (by its path in the vault) and the part after `#`.
    File(String, String),
    /// A place in the same note.
    Here(String),
    Missing,
    /// An address that isn't allowed, such as `javascript:`.
    Refused,
}

impl Site {
    /// `vault_notes` are the paths of all notes in the vault, `files` and `folders` those of the
    /// export.
    pub fn new(
        title: &str,
        mut vault_notes: Vec<String>,
        files: &[&str],
        folders: &[&str],
    ) -> Self {
        // The names in use, folders on the way included.
        let mut taken = HashSet::new();
        for path in files.iter().chain(folders) {
            let path = path.to_lowercase();
            taken.extend(path.match_indices('/').map(|(at, _)| path[..at].to_owned()));
            taken.insert(path);
        }
        let mut free = |stem: &str| {
            let mut page = format!("{stem}.html");
            let mut n = 2;
            while !taken.insert(page.to_lowercase()) {
                page = format!("{stem} {n}.html");
                n += 1;
            }
            page
        };
        let index = free("index");
        // Notes that clash wait, so `a 2.md` keeps `a 2.html` when `a.md` needs another name.
        let wanted: HashSet<String> = files
            .iter()
            .filter(|p| without_md(p).is_none())
            .chain(folders)
            .map(|p| p.to_lowercase())
            .chain([index.to_lowercase()])
            .collect();
        let (clashing, clear): (Vec<_>, Vec<_>) = files
            .iter()
            .filter_map(|path| Some((*path, without_md(path)?)))
            .partition(|(_, stem)| wanted.contains(&format!("{stem}.html").to_lowercase()));
        let pages = clear
            .into_iter()
            .chain(clashing)
            .map(|(path, stem)| (path.to_owned(), free(stem)))
            .collect();

        // As in `NoteIndex::graph`: a path wins over a name, and the first note with a name wins.
        vault_notes.sort();
        let mut notes = HashMap::new();
        for path in &vault_notes {
            let key = without_md(path).unwrap_or(path).to_lowercase();
            let name = file_name(&key).to_owned();
            notes.entry(name).or_insert_with(|| path.clone());
        }
        for path in vault_notes {
            let key = without_md(&path).unwrap_or(&path).to_lowercase();
            notes.insert(key, path);
        }

        let mut names: HashMap<String, Vec<String>> = HashMap::new();
        for path in files.iter().filter(|p| without_md(p).is_none()) {
            let name = file_name(path).to_lowercase();
            names.entry(name).or_default().push((*path).to_owned());
        }
        for paths in names.values_mut() {
            paths.sort_by_key(|p| (p.matches('/').count(), p.to_lowercase()));
        }
        Self {
            title: title.to_owned(),
            index,
            pages,
            notes,
            files: files
                .iter()
                .map(|p| (p.to_lowercase(), (*p).to_owned()))
                .collect(),
            names,
        }
    }

    /// The path of the page a note becomes; nothing for other files.
    pub fn page_path(&self, note: &str) -> Option<&str> {
        self.pages.get(note).map(String::as_str)
    }

    /// The path of the page that lists all others.
    pub fn index_path(&self) -> &str {
        &self.index
    }

    pub fn index_page(&self) -> String {
        let mut folders: BTreeMap<Vec<String>, Vec<(&str, &str)>> = BTreeMap::new();
        for (note, page) in &self.pages {
            let folder = folder_of(note);
            let key = folder.split('/').map(str::to_lowercase).collect();
            folders.entry(key).or_default().push((note, page));
        }
        let mut body = format!("<h1>{}</h1>\n", escape(&self.title));
        if folders.is_empty() {
            body.push_str("<p>No notes.</p>\n");
        }
        for mut notes in folders.into_values() {
            notes.sort_by_key(|(note, _)| note.to_lowercase());
            let folder = folder_of(notes[0].0);
            if !folder.is_empty() {
                body.push_str(&format!("<h2>{}</h2>\n", escape(folder)));
            }
            body.push_str("<ul>\n");
            for (note, page) in notes {
                let (link, name) = (encode(page), escape(note_name(note)));
                body.push_str(&format!("<li><a href=\"{link}\">{name}</a></li>\n"));
            }
            body.push_str("</ul>\n");
        }
        document(&self.title, &body, POLICY, STYLE)
    }

    /// The page for the note at `path`, whose text is `text`.
    pub fn note_page(&self, path: &str, text: &str) -> String {
        let nav = format!(
            "<nav><a href=\"{}\">All notes</a></nav>\n",
            relative(path, &self.index)
        );
        let (body, _) = self.body(path, text, None);
        document(note_name(path), &(nav + &body), POLICY, STYLE)
    }

    /// The page for a PDF of the note at `path`, and the files its pictures come from. A
    /// picture's address in the page is its place in that list. Only web links and links inside
    /// the note lead anywhere.
    #[cfg(any(windows, test))]
    pub fn print_page(&self, path: &str, text: &str) -> (String, Vec<String>) {
        let (body, pictures) = self.body(path, text, Some(Vec::new()));
        let page = document(note_name(path), &body, PRINT_POLICY, PRINT_STYLE);
        (page, pictures.unwrap_or_default())
    }

    /// The note's name, properties and text. `print` as in `Page`; it comes back filled.
    fn body(
        &self,
        path: &str,
        text: &str,
        print: Option<Vec<String>>,
    ) -> (String, Option<Vec<String>>) {
        let (properties, note) = split_frontmatter(text.trim_start_matches('\u{feff}'));
        let mut body = format!("<h1>{}</h1>\n", escape(note_name(path)));
        // A nested or block value (`|`, `>-`) has no text of its own (`props::properties`).
        let block = |value: &str| value.len() <= 3 && value.starts_with(['|', '>']);
        let rows: String = properties
            .iter()
            .filter(|(_, value)| !value.is_empty() && !block(value))
            .map(|(key, value)| {
                let (key, value) = (escape(key), escape(value));
                format!("<tr><th scope=\"row\">{key}</th><td>{value}</td></tr>\n")
            })
            .collect();
        if !rows.is_empty() {
            body.push_str(&format!(
                "<table class=\"properties\"><tbody>\n{rows}</tbody></table>\n"
            ));
        }
        let note = without_comments(note);
        let (events, print) = Page::new(self, path, print).events(&note);
        html::push_html(&mut body, events.into_iter());
        (body, print)
    }

    /// The exported file that `target` means in the note at `from`.
    fn find(&self, from: &str, target: &str, wiki: bool, embed: bool) -> Option<&str> {
        let target = target.trim().to_lowercase();
        let near = if target.starts_with('/') {
            None
        } else {
            join(&folder_of(from).to_lowercase(), &target)
        };
        let target = target.trim_start_matches('/');
        let at = |path: &str| self.files.get(path);
        let relative = || {
            let near = near.as_deref()?;
            at(near).or_else(|| (!wiki).then(|| at(&format!("{near}.md")))?)
        };
        // By file name anywhere, with the folders before it when the target gives some.
        let named = || {
            self.names.get(file_name(target))?.iter().find(|path| {
                let path = path.to_lowercase();
                path.strip_suffix(target)
                    .is_some_and(|folder| folder.is_empty() || folder.ends_with('/'))
            })
        };
        let note = || {
            self.notes
                .get(target)
                .or_else(|| self.notes.get(without_md(target)?))
        };
        let found = match (wiki, embed) {
            // A link that means a note outside the export stops there.
            (true, false) => note()
                .or_else(|| at(target))
                .or_else(relative)
                .or_else(named),
            (true, true) => at(target).or_else(relative).or_else(named).or_else(note),
            (false, _) => relative()
                .or_else(|| at(target))
                .or_else(named)
                .or_else(note),
        }?;
        self.files
            .contains_key(&found.to_lowercase())
            .then_some(found.as_str())
    }

    fn place(&self, from: &str, kind: LinkType, address: &str, embed: bool) -> Place {
        let wiki = matches!(kind, LinkType::WikiLink { .. });
        if !wiki {
            let starts = |scheme: &str| {
                address
                    .get(..scheme.len())
                    .is_some_and(|s| s.eq_ignore_ascii_case(scheme))
            };
            if ["http://", "https://", "mailto:"].into_iter().any(starts) {
                return Place::Web(address.to_owned());
            }
            if kind == LinkType::Email {
                return Place::Web(format!("mailto:{address}"));
            }
            let first = address.split(['/', '#', '?']).next().unwrap_or_default();
            if first.contains(':') {
                return Place::Refused;
            }
        }
        // In a table the `|` of a wikilink is written `\|`.
        let address = if wiki {
            address.trim_end_matches('\\')
        } else {
            address
        };
        let (target, part) = address.split_once('#').unwrap_or((address, ""));
        let (target, part) = if wiki {
            (target.to_owned(), part.to_owned())
        } else {
            (decode(target), decode(part))
        };
        if target.trim().is_empty() {
            return match part.is_empty() {
                true => Place::Missing,
                false => Place::Here(part),
            };
        }
        if let Some(path) = self.find(from, &target, wiki, embed) {
            return Place::File(path.to_owned(), part);
        }
        // A name that itself holds `#` or something like `%20`.
        match self.find(from, address, wiki, embed) {
            Some(path) => Place::File(path.to_owned(), String::new()),
            None => Place::Missing,
        }
    }

    /// The address to write for a place, from the note at `from`.
    fn address(&self, from: &str, place: &Place) -> Option<String> {
        let heading = |part: &str| {
            // `#Part#Sub part` means the last one. `#^id` is a block, which has no place to go.
            let last = part.rsplit('#').next().unwrap_or_default().trim();
            let id = heading_id(last);
            (!last.starts_with('^') && !id.is_empty()).then(|| format!("#{}", encode(&id)))
        };
        match place {
            Place::Web(address) => Some(address.clone()),
            Place::Here(part) => Some(heading(part).unwrap_or("#".into())),
            Place::File(path, part) => Some(match self.page_path(path) {
                Some(page) => relative(from, page) + &heading(part).unwrap_or_default(),
                None if part.is_empty() => relative(from, path),
                None => format!("{}#{}", relative(from, path), encode(part)),
            }),
            Place::Missing | Place::Refused => None,
        }
    }
}

/// What is open at a point of the page, so raw tags can be closed where their element ends.
enum Open {
    Element,
    /// A link, and how it ends.
    Link(&'static str),
    Raw(&'static str),
}

/// Rewrites the parser's events for one note into ones that are safe to write.
struct Page<'a> {
    site: &'a Site,
    path: &'a str,
    out: Vec<Event<'a>>,
    open: Vec<Open>,
    in_link: bool,
    footnotes: HashMap<String, usize>,
    /// For a PDF: the picture files used so far. Nothing for the page of an HTML export.
    print: Option<Vec<String>>,
}

impl<'a> Page<'a> {
    fn new(site: &'a Site, path: &'a str, print: Option<Vec<String>>) -> Self {
        Self {
            site,
            path,
            out: Vec::new(),
            open: Vec::new(),
            in_link: false,
            footnotes: HashMap::new(),
            print,
        }
    }

    fn events(mut self, note: &'a str) -> (Vec<Event<'a>>, Option<Vec<String>>) {
        let events = TextMergeStream::new(Parser::new_ext(note, options())).collect();
        let events = callouts(without_html_comments(events));
        let ids = heading_ids(&events);
        let highlights = highlights(&events);
        let mut at = 0;
        while at < events.len() {
            match &events[at] {
                Event::Start(Tag::Image {
                    link_type,
                    dest_url,
                    ..
                }) => {
                    let end = closing(&events, at);
                    let label = plain_text(&events[at + 1..end]);
                    self.embed(*link_type, dest_url, &label);
                    at = end;
                }
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    ..
                }) => self.link(*link_type, dest_url, title),
                Event::Start(Tag::Heading { level, .. }) => {
                    let (id, second) = &ids[&at];
                    self.open.push(Open::Element);
                    self.out.push(Event::Start(Tag::Heading {
                        level: *level,
                        id: Some(id.clone().into()),
                        classes: Vec::new(),
                        attrs: Vec::new(),
                    }));
                    if let Some(second) = second {
                        self.write(format!("<span id=\"{}\"></span>", escape(second)));
                    }
                }
                Event::Start(Tag::FootnoteDefinition(name)) => {
                    let n = self.footnote(name);
                    self.open.push(Open::Element);
                    self.write(format!(
                        "<div class=\"footnote\" id=\"fn:{n}\"><sup>{n}</sup> "
                    ));
                }
                Event::FootnoteReference(name) => {
                    let n = self.footnote(name);
                    self.write(match self.in_link {
                        true => format!("<sup>{n}</sup>"),
                        false => format!("<sup><a href=\"#fn:{n}\">{n}</a></sup>"),
                    });
                }
                Event::Start(Tag::HtmlBlock) => {}
                Event::End(TagEnd::HtmlBlock) => self.close_block_html(),
                Event::Start(tag) => {
                    self.open.push(Open::Element);
                    self.out.push(Event::Start(tag.clone()));
                }
                Event::End(tag) => self.end(*tag),
                Event::Html(text) | Event::InlineHtml(text) => self.raw_html(text),
                Event::Text(text) => {
                    let mut from = 0;
                    for &(mark, closes) in highlights.get(&at).into_iter().flatten() {
                        self.text(&text[from..mark]);
                        self.raw_tag("mark", closes);
                        from = mark + 2;
                    }
                    self.text(&text[from..]);
                }
                Event::InlineMath(text) => self.text(&format!("${text}$")),
                Event::DisplayMath(text) => self.text(&format!("$${text}$$")),
                // Obsidian shows every line of a paragraph on its own line.
                Event::SoftBreak => self.out.push(Event::HardBreak),
                other => self.out.push(other.clone()),
            }
            at += 1;
        }
        self.close_raw(0);
        (self.out, self.print)
    }

    /// The address to write for a place. In a PDF the vault's other files are out of reach.
    fn address(&self, place: &Place) -> Option<String> {
        match place {
            Place::File(path, part) if self.print.is_some() => (path == self.path)
                .then(|| self.site.address(self.path, &Place::Here(part.clone())))
                .flatten(),
            _ => self.site.address(self.path, place),
        }
    }

    /// Add HTML that is already safe.
    fn write(&mut self, html: impl Into<CowStr<'a>>) {
        self.out.push(Event::InlineHtml(html.into()));
    }

    fn text(&mut self, text: &str) {
        self.out.push(Event::Text(text.to_owned().into()));
    }

    /// Close the raw tags opened last, down to `keep` open things.
    fn close_raw(&mut self, keep: usize) {
        while self.open.len() > keep {
            if let Some(Open::Raw(name)) = self.open.pop() {
                self.write(format!("</{name}>"));
            }
        }
    }

    /// Where the raw tags of the innermost element start in `open`.
    fn raw_start(&self) -> usize {
        self.open
            .iter()
            .rposition(|o| !matches!(o, Open::Raw(_)))
            .map_or(0, |at| at + 1)
    }

    fn end(&mut self, tag: TagEnd) {
        self.close_raw(self.raw_start());
        if let Some(Open::Link(close)) = self.open.pop() {
            self.in_link &= close != "</a>";
            self.write(close);
        } else {
            self.out.push(Event::End(tag));
        }
    }

    /// Only `details` may go on past its own HTML block; a forgotten `<u>` may not.
    fn close_block_html(&mut self) {
        let start = self.raw_start();
        let ends = |o: &Open| !matches!(o, Open::Raw("details"));
        if let Some(at) = self.open[start..].iter().position(ends) {
            self.close_raw(start + at);
        }
    }

    fn raw_html(&mut self, html: &str) {
        let mut text = String::new();
        let mut rest = html;
        while let Some(at) = rest.find('<') {
            text.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some((name, closes, after)) = harmless_tag(rest) {
                self.write(escape(&std::mem::take(&mut text)));
                self.raw_tag(name, closes);
                rest = after;
            } else {
                text.push('<');
                rest = &rest[1..];
            }
        }
        text.push_str(rest);
        self.write(escape(&text));
    }

    fn raw_tag(&mut self, name: &'static str, closes: bool) {
        if name == "br" {
            self.write("<br>");
        } else if closes {
            // One that closes nothing here is dropped, as a browser would.
            let start = self.raw_start();
            let is_it = |o: &Open| matches!(o, Open::Raw(n) if *n == name);
            if let Some(at) = self.open[start..].iter().rposition(is_it) {
                self.close_raw(start + at);
            }
        } else if self.open.len() < DEEPEST {
            self.open.push(Open::Raw(name));
            // Paper can't be unfolded.
            self.write(match (name, &self.print) {
                ("details", Some(_)) => "<details open>".into(),
                _ => format!("<{name}>"),
            });
        }
    }

    fn link(&mut self, kind: LinkType, address: &str, title: &str) {
        let (address, title) = (cut_comments(address, false), cut_comments(title, false));
        let place = self.site.place(self.path, kind, &address, false);
        let close = if self.in_link {
            ""
        } else if let Some(address) = self.address(&place) {
            self.in_link = true;
            let title = match title.as_str() {
                "" => String::new(),
                title => format!(" title=\"{}\"", escape(title)),
            };
            self.write(format!("<a href=\"{}\"{title}>", escape(&address)));
            "</a>"
        } else if matches!(place, Place::Missing) && self.print.is_none() {
            self.write("<span class=\"missing\">");
            "</span>"
        } else {
            ""
        };
        self.open.push(Open::Link(close));
    }

    fn embed(&mut self, kind: LinkType, address: &str, label: &str) {
        let address = cut_comments(address, false);
        let place = self.site.place(self.path, kind, &address, true);
        let (label, size) = match kind {
            LinkType::WikiLink { has_pothole: false } => ("", None),
            LinkType::WikiLink { .. } => split_size(label),
            // `![2024](x.png)` is a picture called 2024, not one 2024 wide.
            _ if label.contains('|') => split_size(label),
            _ => (label, None),
        };
        let shown = match label {
            "" => address.trim_end_matches('\\'),
            _ => label,
        };
        let shown = escape(shown);
        let picture = match &place {
            // Printing asks nothing from the web, so there such a picture is a link.
            Place::Web(address) => {
                self.print.is_none()
                    && address
                        .get(..6)
                        .is_some_and(|s| s.eq_ignore_ascii_case("https:"))
            }
            Place::File(path, _) => {
                extension(path).is_some_and(|e| PICTURES.contains(&e.to_ascii_lowercase().as_str()))
            }
            _ => false,
        };
        let address = match (&place, &mut self.print) {
            (Place::File(path, _), Some(pictures)) if picture => {
                let at = pictures.iter().position(|p| p == path);
                Some(at.unwrap_or_else(|| {
                    pictures.push(path.clone());
                    pictures.len() - 1
                }))
                .map(|at| at.to_string())
            }
            _ => self.address(&place),
        };
        let html = match address {
            Some(address) if picture => {
                let size = size.map_or(String::new(), |(width, height)| {
                    let height = height.map_or(String::new(), |h| format!(" height=\"{h}\""));
                    format!(" width=\"{width}\"{height}")
                });
                format!("<img src=\"{}\" alt=\"{shown}\"{size}>", escape(&address))
            }
            Some(_) if self.in_link => shown,
            Some(address) => format!("<a href=\"{}\">{shown}</a>", escape(&address)),
            None if matches!(place, Place::Missing) => {
                format!("<span class=\"missing\">{shown}</span>")
            }
            None => shown,
        };
        self.write(html);
    }

    /// A footnote's number, which is also its id (`fn:1`). No heading has a `:` in its id.
    fn footnote(&mut self, name: &str) -> usize {
        let next = self.footnotes.len() + 1;
        *self.footnotes.entry(name.to_lowercase()).or_insert(next)
    }
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_WIKILINKS
        // Kept as text, but known, so `a_1 + b_1` in a formula isn't read as italics.
        | Options::ENABLE_MATH
}

/// The note without its `%%` comments; one without an end takes the rest of the note. This works
/// on the source, so nothing of a comment reaches the page and all checks see the final text.
fn without_comments(note: &str) -> String {
    let mut text = note.to_owned();
    for round in 0.. {
        if !text.contains("%%") {
            break;
        }
        let kept = if round < ROUNDS {
            not_comments(&text)
        } else {
            Vec::new()
        };
        let mut kept = kept.into_iter().peekable();
        let mut out = String::with_capacity(text.len());
        // `done` is copied or left out already, the search goes on from `at`.
        let (mut done, mut at) = (0, 0);
        while let Some(start) = text[at..].find("%%").map(|i| at + i) {
            while kept.next_if(|range| range.end <= start).is_some() {}
            if let Some(range) = kept.peek().filter(|range| range.start <= start) {
                at = range.end;
                continue;
            }
            out.push_str(&text[done..start]);
            let Some(length) = text[start + 2..].find("%%") else {
                done = text.len();
                break;
            };
            let comment = &text[start + 2..][..length];
            done = start + length + 4;
            let first = out
                .rsplit('\n')
                .next()
                .is_none_or(|line| line.trim().is_empty());
            if first {
                // Spaces after the comment would turn what follows into a code block.
                done += text[done..].len() - text[done..].trim_start_matches([' ', '\t']).len();
            }
            at = done;
            // This can change what is code further on, so look again.
            if first || comment.contains(['`', '~', '<', '\\', '\n']) {
                break;
            }
        }
        if done == 0 {
            break;
        }
        out.push_str(&text[done..]);
        text = out;
    }
    text
}

/// Where `%%` is only text: in code, and in HTML comments, which go later. In order.
fn not_comments(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    // Where the HTML comment that is still open in this block started.
    let mut open: Option<usize> = None;
    for (event, range) in Parser::new_ext(text, options()).into_offset_iter() {
        match event {
            Event::Code(_) | Event::Start(Tag::CodeBlock(_)) => found.push(range),
            Event::Html(_) | Event::InlineHtml(_) => {
                let mut at = range.start;
                while at < range.end {
                    let from = match open {
                        Some(_) => at,
                        None => match text[at..range.end].find("<!--") {
                            Some(i) => {
                                open = Some(at + i);
                                at + i + 2
                            }
                            None => break,
                        },
                    };
                    let Some(i) = text[from..range.end].find("-->") else {
                        break;
                    };
                    at = from + i + 3;
                    found.extend(open.take().map(|start| start..at));
                }
                if matches!(event, Event::InlineHtml(_)) {
                    found.extend(open.take().map(|start| start..range.end));
                }
            }
            Event::End(TagEnd::HtmlBlock) => {
                found.extend(open.take().map(|start| start..range.end));
            }
            _ => {}
        }
    }
    found.sort_by_key(|range| range.start);
    found
}

/// Leave out HTML comments. One without an end goes on to the end of its HTML block.
fn without_html_comments(events: Vec<Event>) -> Vec<Event> {
    let mut out = Vec::with_capacity(events.len());
    // The parser gives an HTML block line by line, but a comment can span lines.
    let mut block: Option<String> = None;
    for event in events {
        match event {
            Event::Start(Tag::HtmlBlock) => {
                block = Some(String::new());
                out.push(event);
            }
            Event::End(TagEnd::HtmlBlock) => {
                let html = block.take().unwrap_or_default();
                out.push(Event::Html(cut_comments(&html, true).into()));
                out.push(event);
            }
            Event::Html(text) => match &mut block {
                Some(block) => block.push_str(&text),
                None => out.push(Event::Html(cut_comments(&text, true).into())),
            },
            Event::InlineHtml(text) => {
                out.push(Event::InlineHtml(cut_comments(&text, true).into()));
            }
            // A wikilink without shown text shows its target as it was typed.
            Event::Text(text)
                if matches!(
                    out.last(),
                    Some(Event::Start(Tag::Link {
                        link_type: LinkType::WikiLink { has_pothole: false },
                        ..
                    }))
                ) =>
            {
                out.push(Event::Text(cut_comments(&text, false).into()));
            }
            other => out.push(other),
        }
    }
    out
}

/// `text` without `<!-- -->`; without the rest too when the last one has no end and `to_end`.
fn cut_comments(text: &str, to_end: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        // `<!-->` is a whole comment.
        let Some(length) = rest[start + 2..].find("-->") else {
            if to_end {
                rest = &rest[..start];
            }
            break;
        };
        out.push_str(&rest[..start]);
        rest = &rest[start + 2 + length + 3..];
    }
    out + rest
}

/// Turn quotes that start with `[!type] Title` into callouts: the title gets its own paragraph.
fn callouts(events: Vec<Event>) -> Vec<Event> {
    let mut out = Vec::with_capacity(events.len());
    // How deep the reader is inside the title's paragraph, while in one.
    let mut title: Option<usize> = None;
    let mut events = events.into_iter().peekable();
    while let Some(event) = events.next() {
        if let Some(depth) = title {
            match &event {
                Event::SoftBreak | Event::HardBreak if depth == 0 => {
                    out.push(Event::End(TagEnd::Paragraph));
                    out.push(Event::Start(Tag::Paragraph));
                    title = None;
                    continue;
                }
                Event::Start(_) => title = Some(depth + 1),
                Event::End(_) => title = depth.checked_sub(1),
                _ => {}
            }
            out.push(event);
            continue;
        }
        let first_words = matches!(
            out[..],
            [
                ..,
                Event::Start(Tag::BlockQuote(_)),
                Event::Start(Tag::Paragraph)
            ]
        );
        if first_words
            && let Event::Text(text) = &event
            && let Some((kind, words)) = callout(text)
        {
            let quote = out.len() - 2;
            // The kind is only a class name here; every callout looks the same.
            out[quote] = Event::Start(Tag::BlockQuote(Some(BlockQuoteKind::Note)));
            // Without a title the kind is shown. The title can also start with a link or bold.
            let ends = matches!(
                events.peek(),
                None | Some(Event::End(_) | Event::SoftBreak | Event::HardBreak)
            );
            let words = if words.is_empty() && ends {
                kind
            } else {
                words.to_owned()
            };
            out.push(Event::Text(words.into()));
            title = Some(0);
            continue;
        }
        out.push(event);
    }
    out
}

/// The type (`Note`) and title of a callout's first line, `[!note]- Title`.
fn callout(text: &str) -> Option<(String, &str)> {
    let (kind, title) = text.strip_prefix("[!")?.split_once(']')?;
    let kind = kind.split('|').next()?.trim();
    let mut letters = kind.chars();
    let first = letters.next()?;
    let title = title.strip_prefix(['+', '-']).unwrap_or(title);
    Some((
        first.to_uppercase().chain(letters).collect(),
        title.trim_start(),
    ))
}

/// Where `==` opens or closes a highlight: event, then place in its text and whether it closes.
/// Both ends must be in the same paragraph or element, next to a word.
fn highlights(events: &[Event]) -> HashMap<usize, Vec<(usize, bool)>> {
    let mut found: HashMap<usize, Vec<(usize, bool)>> = HashMap::new();
    let mut waiting: Vec<Option<(usize, usize)>> = vec![None];
    let mut code = false;
    for (at, event) in events.iter().enumerate() {
        match event {
            Event::Start(tag) => {
                code |= matches!(tag, Tag::CodeBlock(_));
                waiting.push(None);
            }
            Event::End(tag) => {
                code &= *tag != TagEnd::CodeBlock;
                waiting.pop();
            }
            Event::Text(text) if !code => {
                for (mark, _) in text.match_indices("==") {
                    let (before, after) = (&text[..mark], &text[mark + 2..]);
                    if before.ends_with('=') || after.starts_with('=') {
                        continue;
                    }
                    let word = |c: Option<char>, next: Option<&Event>| match c {
                        Some(c) => !c.is_whitespace(),
                        None => !matches!(next, None | Some(Event::SoftBreak | Event::HardBreak)),
                    };
                    let can_close = word(
                        before.chars().next_back(),
                        at.checked_sub(1).map(|i| &events[i]),
                    );
                    let can_open = word(after.chars().next(), events.get(at + 1));
                    let Some(open) = waiting.last_mut() else {
                        continue;
                    };
                    if let (Some((event, start)), true) = (*open, can_close) {
                        found.entry(event).or_default().push((start, false));
                        found.entry(at).or_default().push((mark, true));
                        *open = None;
                    } else if can_open {
                        *open = Some((at, mark));
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// The id of each heading, by event, and a second one as GitHub makes it (`#whats-new` for
/// "What's new?") where that differs and is free.
fn heading_ids(events: &[Event]) -> HashMap<usize, (String, Option<String>)> {
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut ids = HashMap::new();
    let mut second = Vec::new();
    for (at, event) in events.iter().enumerate() {
        if !matches!(event, Event::Start(Tag::Heading { .. })) {
            continue;
        }
        let mut base = heading_id(&plain_text(&events[at + 1..closing(events, at)]));
        if base.is_empty() {
            base = "section".into();
        }
        let mut id = base.clone();
        while used.contains_key(&id) {
            let n = used.entry(base.clone()).or_default();
            *n += 1;
            id = format!("{base}-{n}");
        }
        used.insert(id.clone(), 0);
        second.push((
            at,
            id.replace(|c: char| c.is_ascii_punctuation() && c != '-', ""),
        ));
        ids.insert(at, (id, None));
    }
    for (at, id) in second {
        if !id.is_empty() && !used.contains_key(&id) {
            used.insert(id.clone(), 0);
            if let Some(entry) = ids.get_mut(&at) {
                entry.1 = Some(id);
            }
        }
    }
    ids
}

/// The id for a heading's text, the same for the heading and for a link to it. Obsidian leaves
/// `:#|^[]\` out of its links, and Markdown marks show in a link but not in the heading.
fn heading_id(text: &str) -> String {
    text.replace([':', '#', '|', '^', '[', ']', '\\', '%'], " ")
        .replace(['*', '_', '~', '=', '`'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}

/// Where the element that starts at `start` ends.
fn closing(events: &[Event], start: usize) -> usize {
    let mut depth = 0;
    for (at, event) in events.iter().enumerate().skip(start) {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return at;
        }
    }
    events.len()
}

fn plain_text(events: &[Event]) -> String {
    events
        .iter()
        .map(|event| match event {
            Event::Text(t) | Event::Code(t) | Event::InlineMath(t) | Event::DisplayMath(t) => t,
            Event::SoftBreak | Event::HardBreak => " ",
            _ => "",
        })
        .collect()
}

/// A harmless tag at the start of `html`: its name, whether it closes, and what follows it.
fn harmless_tag(html: &str) -> Option<(&'static str, bool, &str)> {
    let rest = html.strip_prefix('<')?;
    let (closes, rest) = match rest.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric())?;
    let name = HARMLESS
        .iter()
        .find(|name| name.eq_ignore_ascii_case(&rest[..end]))?;
    let rest = rest[end..].trim_start();
    let rest = rest.strip_prefix('/').unwrap_or(rest).strip_prefix('>')?;
    (!closes || *name != "br").then_some((name, closes, rest))
}

/// `caption|300x200` or `300` into the caption, width and height.
fn split_size(label: &str) -> (&str, Option<(u16, Option<u16>)>) {
    let (rest, last) = label.rsplit_once('|').unwrap_or(("", label));
    let (width, height) = match last.trim().split_once('x') {
        Some((width, height)) => (width, Some(height)),
        None => (last.trim(), None),
    };
    let size = match (width.parse(), height.map(str::parse)) {
        (Ok(width), None) => Some((width, None)),
        (Ok(width), Some(Ok(height))) => Some((width, Some(height))),
        _ => None,
    };
    match size {
        Some(_) => (rest, size),
        None => (label, None),
    }
}

/// The properties and the note without its frontmatter. Without a closing `---` it is all note.
fn split_frontmatter(text: &str) -> (BTreeMap<String, String>, &str) {
    let mut lines = text.split_inclusive('\n');
    let is_end = |line: &str| line.trim_end_matches(['\n', '\r']) == "---";
    if let Some(first) = lines.next().filter(|line| is_end(line)) {
        let mut length = first.len();
        for line in lines {
            length += line.len();
            if is_end(line) {
                return (props::properties(&text[..length]), &text[length..]);
            }
        }
    }
    (BTreeMap::new(), text)
}

fn document(title: &str, body: &str, policy: &str, style: &str) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n<style>{style}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escape(title)
    )
}

/// Safe as text and inside a quoted attribute.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Percent-encode a path or fragment. `=` stays, for `file.pdf#page=3`.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'/' | b'-' | b'.' | b'_' | b'~' | b'=' => out.push(byte.into()),
            _ if byte.is_ascii_alphanumeric() => out.push(byte.into()),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Undo percent-encoding; text that isn't encoded properly comes back as it is.
pub fn decode(text: &str) -> String {
    let hex = |byte: &u8| char::from(*byte).to_digit(16);
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.as_bytes();
    while let [first, rest @ ..] = bytes {
        bytes = rest;
        if *first == b'%'
            && let [a, b, after @ ..] = rest
            && let (Some(a), Some(b)) = (hex(a), hex(b))
        {
            out.push((a * 16 + b) as u8);
            bytes = after;
        } else {
            out.push(*first);
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// The encoded address of `to`, seen from the file `from`.
pub fn relative(from: &str, to: &str) -> String {
    let mut from: Vec<&str> = from.split('/').collect();
    from.pop();
    let to: Vec<&str> = to.split('/').collect();
    let shared = from
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    "../".repeat(from.len() - shared) + &encode(&to[shared..].join("/"))
}

/// `target` seen from `folder`; nothing when it leads out of the vault.
pub fn join(folder: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn extension(path: &str) -> Option<&str> {
    file_name(path).rsplit_once('.').map(|(_, ext)| ext)
}

/// The path of a note without its `.md`; nothing for other files.
fn without_md(path: &str) -> Option<&str> {
    let (stem, ext) = path.rsplit_once('.')?;
    ext.eq_ignore_ascii_case("md").then_some(stem)
}

pub fn note_name(path: &str) -> &str {
    file_name(without_md(path).unwrap_or(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: &[&str] = &[
        "Home.md",
        "Projects/Plan.md",
        "Projects/Žąsų ežeras 🦊.md",
        "Projects/100% C# what?.md",
        "Projects/deep/Pic.PNG",
        "Projects/pic 2.png",
        "Projects/talk.pdf",
        "Projects/song.mp3",
    ];

    fn site() -> Site {
        let notes = FILES.iter().filter(|p| p.ends_with(".md"));
        let notes = notes.chain(&["Outside.md", "Other/Secret.md"]);
        Site::new(
            "Notes",
            notes.map(|p| (*p).to_owned()).collect(),
            FILES,
            &["Projects", "Projects/deep"],
        )
    }

    /// The part of the page after the note's name.
    fn body(note: &str) -> String {
        let page = site().note_page("Projects/Plan.md", note);
        let (_, body) = page.split_once("<h1>Plan</h1>\n").unwrap();
        body.strip_suffix("</body>\n</html>\n").unwrap().to_owned()
    }

    fn para(note: &str) -> String {
        let body = body(note);
        let body = body.strip_prefix("<p>").unwrap_or(&body);
        body.strip_suffix("</p>\n").unwrap_or(body).to_owned()
    }

    #[test]
    fn pages_have_names_no_file_uses() {
        let files = [
            "a.md",
            "A.html",
            "a 2.md",
            "index.md",
            "b.md",
            "c.md",
            "x/index.md",
        ];
        let site = Site::new("V", Vec::new(), &files, &["x", "C.HTML"]);
        let page = |note| site.page_path(note).unwrap();
        assert_eq!(site.index_path(), "index.html");
        assert_eq!(page("a 2.md"), "a 2.html");
        assert_eq!(page("a.md"), "a 3.html");
        assert_eq!(page("index.md"), "index 2.html");
        assert_eq!(page("b.md"), "b.html");
        assert_eq!(page("c.md"), "c 2.html");
        assert_eq!(page("x/index.md"), "x/index.html");
        assert_eq!(site.page_path("A.html"), None);

        // A real file keeps its name, so the list of pages gives way.
        let site = Site::new("V", Vec::new(), &["Index.html", "index.md"], &[]);
        assert_eq!(site.index_path(), "index 2.html");
        assert_eq!(site.page_path("index.md"), Some("index 3.html"));
        assert!(
            site.note_page("index.md", "")
                .contains("<a href=\"index%202.html\">")
        );
    }

    #[test]
    fn the_index_groups_pages_by_folder() {
        let files = [
            "b.md",
            "A.md",
            "x/<i>.md",
            "X y/c.md",
            "x/sub/d.md",
            "pic.png",
        ];
        let page = Site::new("My <notes>", Vec::new(), &files, &[]).index_page();
        assert!(page.contains("<title>My &lt;notes&gt;</title>"));
        let (_, body) = page.split_once("<body>\n").unwrap();
        assert_eq!(
            body,
            "<h1>My &lt;notes&gt;</h1>\n<ul>\n<li><a href=\"A.html\">A</a></li>\n\
             <li><a href=\"b.html\">b</a></li>\n</ul>\n\
             <h2>x</h2>\n<ul>\n<li><a href=\"x/%3Ci%3E.html\">&lt;i&gt;</a></li>\n</ul>\n\
             <h2>x/sub</h2>\n<ul>\n<li><a href=\"x/sub/d.html\">d</a></li>\n</ul>\n\
             <h2>X y</h2>\n<ul>\n<li><a href=\"X%20y/c.html\">c</a></li>\n</ul>\n\
             </body>\n</html>\n"
        );
    }

    #[test]
    fn wikilinks_lead_to_pages_or_are_marked_missing() {
        for (note, html) in [
            ("[[Home]]", "<a href=\"../Home.html\">Home</a>"),
            (
                "[[home|my *home*]]",
                "<a href=\"../Home.html\">my <em>home</em></a>",
            ),
            (
                "[[projects/PLAN.md]]",
                "<a href=\"Plan.html\">projects/PLAN.md</a>",
            ),
            (
                "[[ŽĄSŲ EŽERAS 🦊#Vieta čia|x]]",
                "<a href=\"%C5%BD%C4%85s%C5%B3%20e%C5%BEeras%20%F0%9F%A6%8A.html#vieta-%C4%8Dia\">x</a>",
            ),
            (
                "[[100% C# what?]]",
                "<a href=\"100%25%20C%23%20what%3F.html\">100% C# what?</a>",
            ),
            ("[[#A: b]]", "<a href=\"#a-b\">#A: b</a>"),
            (
                "[[Home#One#Two **x**|x]]",
                "<a href=\"../Home.html#two-x\">x</a>",
            ),
            ("[[Home#^block|x]]", "<a href=\"../Home.html\">x</a>"),
            ("[[talk.pdf]]", "<a href=\"talk.pdf\">talk.pdf</a>"),
            ("[[Nowhere|x]]", "<span class=\"missing\">x</span>"),
            ("[[Outside]]", "<span class=\"missing\">Outside</span>"),
            (
                "[[Other/Secret]]",
                "<span class=\"missing\">Other/Secret</span>",
            ),
            ("[[Pic.PNG]]", "<a href=\"deep/Pic.PNG\">Pic.PNG</a>"),
            ("`[[Home]]`", "<code>[[Home]]</code>"),
        ] {
            assert_eq!(para(note), html, "{note}");
        }
        assert!(body("|a|\n|-|\n|[[Home\\|x]]|").contains("<a href=\"../Home.html\">x</a>"));
    }

    /// A name outside the export must not lead to a namesake inside it.
    #[test]
    fn a_link_out_of_the_folder_does_not_find_a_namesake() {
        let vault = vec![
            "Plan.md".into(),
            "Projects/Plan.md".into(),
            "Projects/a.md".into(),
        ];
        let site = Site::new(
            "P",
            vault,
            &["Projects/Plan.md", "Projects/a.md"],
            &["Projects"],
        );
        let page = site.note_page(
            "Projects/a.md",
            "[[Plan]] [[Projects/Plan]] [x](../Plan.md)",
        );
        assert!(page.contains(
            "<p><span class=\"missing\">Plan</span> <a href=\"Plan.html\">Projects/Plan</a> \
             <span class=\"missing\">x</span></p>"
        ));
    }

    #[test]
    fn markdown_links_start_in_the_notes_folder() {
        for (note, html) in [
            ("[x](Plan.md)", "<a href=\"Plan.html\">x</a>"),
            (
                "[x](../Home.md#Some%20part)",
                "<a href=\"../Home.html#some-part\">x</a>",
            ),
            ("[x](Home.md)", "<a href=\"../Home.html\">x</a>"),
            ("[x](/Projects/plan)", "<a href=\"Plan.html\">x</a>"),
            (
                "[x](100%25%20C%23%20what%3F.md)",
                "<a href=\"100%25%20C%23%20what%3F.html\">x</a>",
            ),
            ("[x](pic%202.png)", "<a href=\"pic%202.png\">x</a>"),
            ("[x](talk.pdf#page=3)", "<a href=\"talk.pdf#page=3\">x</a>"),
            ("[x](#whats-new)", "<a href=\"#whats-new\">x</a>"),
            ("[x](../../Home.md)", "<span class=\"missing\">x</span>"),
            ("[x](../Outside.md)", "<span class=\"missing\">x</span>"),
            ("[x](//evil.example/a)", "<span class=\"missing\">x</span>"),
            (
                "[x](HTTPS://e.example/?a=1&b=\"2 \"t<\")",
                "<a href=\"HTTPS://e.example/?a=1&amp;b=&quot;2\" title=\"t&lt;\">x</a>",
            ),
            (
                "<me@e.example> [m](mailto:me@e.example)",
                "<a href=\"mailto:me@e.example\">me@e.example</a> \
                 <a href=\"mailto:me@e.example\">m</a>",
            ),
        ] {
            assert_eq!(para(note), html, "{note}");
        }
    }

    #[test]
    fn embeds_become_pictures_links_or_missing() {
        for (note, html) in [
            ("![[pic.png]]", "<img src=\"deep/Pic.PNG\" alt=\"pic.png\">"),
            (
                "![[deep/pic.png|300]]",
                "<img src=\"deep/Pic.PNG\" alt=\"deep/pic.png\" width=\"300\">",
            ),
            (
                "![[pic 2.png|A \"fox\"|300x200]]",
                "<img src=\"pic%202.png\" alt=\"A &quot;fox&quot;\" width=\"300\" height=\"200\">",
            ),
            (
                "![2024](pic%202.png)",
                "<img src=\"pic%202.png\" alt=\"2024\">",
            ),
            ("![](Pic.PNG)", "<img src=\"deep/Pic.PNG\" alt=\"Pic.PNG\">"),
            (
                "![a](https://e.example/a.png)",
                "<img src=\"https://e.example/a.png\" alt=\"a\">",
            ),
            // The page's policy would block it.
            (
                "![a](http://e.example/a.png)",
                "<a href=\"http://e.example/a.png\">a</a>",
            ),
            (
                "[![a](pic%202.png)](https://e.example)",
                "<a href=\"https://e.example\"><img src=\"pic%202.png\" alt=\"a\"></a>",
            ),
            (
                "[![a](song.mp3)](https://e.example)",
                "<a href=\"https://e.example\">a</a>",
            ),
            ("![[Home]]", "<a href=\"../Home.html\">Home</a>"),
            ("![[Home#Part|x]]", "<a href=\"../Home.html#part\">x</a>"),
            ("![[song.mp3]]", "<a href=\"song.mp3\">song.mp3</a>"),
            (
                "![[talk.pdf#page=2]]",
                "<a href=\"talk.pdf#page=2\">talk.pdf#page=2</a>",
            ),
            (
                "![[gone.png|300]]",
                "<span class=\"missing\">gone.png</span>",
            ),
            (
                "![[other/pic.png]]",
                "<span class=\"missing\">other/pic.png</span>",
            ),
            ("![[Outside]]", "<span class=\"missing\">Outside</span>"),
        ] {
            assert_eq!(para(note), html, "{note}");
        }
    }

    /// The printed page after the note's name, and its pictures.
    fn printed(note: &str) -> (String, Vec<String>) {
        let (page, pictures) = site().print_page("Projects/Plan.md", note);
        let (_, body) = page.split_once("<body>\n<h1>Plan</h1>\n").unwrap();
        let body = body.strip_suffix("</body>\n</html>\n").unwrap();
        (body.to_owned(), pictures)
    }

    fn printed_para(note: &str) -> String {
        let (body, _) = printed(note);
        let body = body.strip_prefix("<p>").unwrap_or(&body);
        body.strip_suffix("</p>\n").unwrap_or(body).to_owned()
    }

    #[test]
    fn a_printed_page_links_only_to_the_web_and_itself() {
        for note in [
            "[[Home|x]]",
            "[[Outside|x]]",
            "[[Nowhere|x]]",
            "[x](../Home.md)",
            "[x](gone.md)",
            "[[talk.pdf|x]]",
            "[x](talk.pdf#page=3)",
            "![[Home|x]]",
            "![[talk.pdf|x]]",
            "[x](javascript:alert(1))",
            "[x](file:///C:/x)",
        ] {
            assert_eq!(printed_para(note), "x", "{note}");
        }
        assert_eq!(
            printed_para("[x](https://a.org/?q=1&r=2) [y](mailto:a@b.org)"),
            "<a href=\"https://a.org/?q=1&amp;r=2\">x</a> <a href=\"mailto:a@b.org\">y</a>"
        );
        for note in [
            "[[#Big part|x]]",
            "[[Plan#Big part|x]]",
            "[x](Plan.md#big-part)",
        ] {
            assert_eq!(printed_para(note), "<a href=\"#big-part\">x</a>", "{note}");
        }
    }

    #[test]
    fn printed_pictures_are_listed_once_and_web_ones_are_links() {
        let (body, pictures) = printed(
            "![[Pic.PNG]] ![[pic 2.png|cap|300x200]] ![again](deep/Pic.PNG) ![[gone.png]] ![w](https://a.org/b.png)",
        );
        assert_eq!(pictures, ["Projects/deep/Pic.PNG", "Projects/pic 2.png"]);
        assert_eq!(
            body,
            "<p><img src=\"0\" alt=\"Pic.PNG\"> \
             <img src=\"1\" alt=\"cap\" width=\"300\" height=\"200\"> \
             <img src=\"0\" alt=\"again\"> <span class=\"missing\">gone.png</span> \
             <a href=\"https://a.org/b.png\">w</a></p>\n"
        );
        // One in a link to another note stays, without the link.
        assert_eq!(
            printed_para("[![fox](deep/Pic.PNG)](../Home.md)"),
            "<img src=\"0\" alt=\"fox\">"
        );
    }

    #[test]
    fn a_printed_page_is_as_safe_as_an_exported_one() {
        let (page, pictures) = site().print_page(
            "Projects/Plan.md",
            "a %%secret%% <!-- hidden --> <script>alert(1)</script>\n\n\
             <img src=x onerror=alert(1)>\n\n<iframe src=\"https://a.org\"></iframe>\n\n\
             <details>\n<summary>More</summary>\n\ninside\n\n</details>",
        );
        assert!(pictures.is_empty());
        assert!(!page.contains("secret") && !page.contains("hidden"));
        assert!(!page.contains("<script") && !page.contains("<img") && !page.contains("<iframe"));
        assert!(!page.contains("All notes") && !page.contains("prefers-color-scheme"));
        assert!(page.contains(&format!("content=\"{PRINT_POLICY}\"")));
        assert!(page.contains("<details open>"));
        assert!(!PRINT_POLICY.contains("http") && !PRINT_POLICY.contains("script"));
    }

    #[test]
    fn unsafe_addresses_become_text() {
        for address in [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "java&#115;cript:alert(1)",
            "javascript&colon;alert(1)",
            "&#1;javascript:alert(1)",
            "<java&Tab;script:alert(1)>",
            "< javascript:alert(1)>",
            "<java&NewLine;script:alert(1)>",
            "vbscript:x",
            "data:text/html;base64,PHNjcmlwdD4=",
            "file:///C:/Windows/win.ini",
            "https:javascript",
            "obsidian://open",
        ] {
            assert_eq!(para(&format!("[x]({address})")), "x", "{address}");
            assert_eq!(para(&format!("![x]({address})")), "x", "{address}");
            let reference = body(&format!("[x][r]\n\n[r]: {address}"));
            assert!(!reference.contains("href"), "{address}: {reference}");
        }
        // Encoded ones and network folders are only names that no file has.
        for address in ["javascript%3Aalert(1)", "\\\\evil\\share", "//evil/share"] {
            let html = "<span class=\"missing\">x</span>";
            assert_eq!(para(&format!("[x]({address})")), html, "{address}");
            assert_eq!(para(&format!("![x]({address})")), html, "{address}");
        }
        assert_eq!(para("<javascript:alert(1)>"), "javascript:alert(1)");
        assert!(!body("[[javascript:alert(1)]] ![[data:text/html,x]]").contains("href"));
    }

    #[test]
    fn raw_html_is_escaped_apart_from_harmless_tags() {
        for (note, html) in [
            (
                "a <img src=x onerror=alert(1)> b",
                "a &lt;img src=x onerror=alert(1)&gt; b",
            ),
            (
                "a<br>b<BR/>c H<sub>2</sub>O <KBD>x</KBD>",
                "a<br>b<br>c H<sub>2</sub>O <kbd>x</kbd>",
            ),
            ("<u onclick=\"x\">a</u>", "&lt;u onclick=&quot;x&quot;&gt;a"),
            // Tags are closed where their element ends, and in order.
            ("a <u>b *c <sup>d*", "a <u>b <em>c <sup>d</sup></em></u>"),
            ("<u>a <sub>b</u> c</sub>", "<u>a <sub>b</sub></u> c"),
        ] {
            assert_eq!(para(note), html, "{note}");
        }
        let script = body(
            "<script>alert(1)</script>\n\n<style>*{}</style>\n\n<iframe src=x>\n\n</main></body>",
        );
        assert!(!script.contains('<'), "{script}");
        let form = body("<form action=x><input></form>\n\n<!-- <script> -->");
        assert!(!form.contains('<'), "{form}");

        let details = body("<details>\n<summary>More</summary>\n\n[[Home]]\n\n</details>\n\nend");
        assert!(
            details.contains("<details>\n<summary>More</summary>\n"),
            "{details}"
        );
        assert!(details.contains("<p><a href=\"../Home.html\">Home</a></p>\n</details>\n"));
        assert!(details.ends_with("<p>end</p>\n"), "{details}");
        // A forgotten end doesn't reach the rest of the note.
        assert!(body("<u>\n\nplain").contains("</u>"));
        assert!(body("<details>\n\nplain").ends_with("</details>"));
        let deep = body(&"<u>".repeat(5000));
        assert_eq!(deep.matches("<u>").count(), deep.matches("</u>").count());
        assert!(deep.matches("<u>").count() <= DEEPEST);
    }

    #[test]
    fn names_and_properties_are_escaped() {
        let path = "<script>\"&'.md";
        let site = Site::new("V", vec![path.into()], &[path], &[]);
        let note = "\u{feff}---\r\n\"<b>\": <script>\r\ntags: [a, b]\r\nempty:\r\ntext: |\r\n  x\r\n---\r\nHi\r\n";
        let page = site.note_page(path, note);
        assert!(!page.contains("<script"), "{page}");
        assert!(page.contains("<title>&lt;script&gt;&quot;&amp;&#39;</title>"));
        assert!(page.contains("<h1>&lt;script&gt;&quot;&amp;&#39;</h1>"));
        assert!(
            page.contains("&lt;b&gt;&quot;</th><td>&lt;script&gt;</td>"),
            "{page}"
        );
        assert!(page.contains("<th scope=\"row\">tags</th><td>a, b</td>"));
        assert!(
            !page.contains("empty") && !page.contains(">text<"),
            "{page}"
        );
        assert!(
            page.ends_with("</table>\n<p>Hi</p>\n</body>\n</html>\n"),
            "{page}"
        );

        // Without an end it isn't frontmatter.
        let page = site.note_page(path, "---\na: 1\n");
        assert!(!page.contains("<table"), "{page}");
        assert!(page.contains("a: 1"), "{page}");
    }

    #[test]
    fn every_page_forbids_scripts() {
        for page in [site().index_page(), site().note_page("Home.md", "x")] {
            let head = page.split("<title>").next().unwrap();
            assert!(page.starts_with("<!doctype html>"));
            assert!(head.contains("<meta charset=\"utf-8\">"));
            assert!(head.contains("content=\"default-src 'none'; style-src 'unsafe-inline'; img-src 'self' https:; base-uri 'none'; form-action 'none'\""));
            assert!(page.contains("index.html") || page.contains("<h2>Projects</h2>"));
        }
    }

    #[test]
    fn markdown_that_obsidian_knows() {
        assert!(body("|a|\n|-|\n|b|").contains("<td>b</td>"));
        assert_eq!(para("~~a~~"), "<del>a</del>");
        let tasks = body("- [ ] a\n- [x] b");
        assert_eq!(tasks.matches("type=\"checkbox\"").count(), 2);
        assert_eq!(tasks.matches("checked").count(), 1);
        assert_eq!(para("one\ntwo"), "one<br />\ntwo");
        assert_eq!(para("$a_1 + b_1$ ^id"), "$a_1 + b_1$ ^id");

        let notes = body("a[^1] b[^X y] c[^x]\n\n[^x]: <b>\n[^1]: one");
        assert!(
            notes.contains("a<sup><a href=\"#fn:1\">1</a></sup>"),
            "{notes}"
        );
        assert!(
            notes.contains("c<sup><a href=\"#fn:2\">2</a></sup>"),
            "{notes}"
        );
        assert!(
            notes.contains("<div class=\"footnote\" id=\"fn:2\"><sup>2</sup> "),
            "{notes}"
        );
    }

    #[test]
    fn highlights_stay_out_of_code() {
        for (note, html) in [
            ("a ==b *c* d== e", "a <mark>b <em>c</em> d</mark> e"),
            ("==**a**== x", "<mark><strong>a</strong></mark> x"),
            ("==a== and ==b==", "<mark>a</mark> and <mark>b</mark>"),
            ("a == b == c", "a == b == c"),
            ("a ==b", "a ==b"),
            ("a ===b=== c", "a ===b=== c"),
            ("*a ==b* c==", "<em>a ==b</em> c=="),
            ("`==a==`", "<code>==a==</code>"),
            ("==a <u>b== c</u>", "<mark>a <u>b</u></mark> c"),
        ] {
            assert_eq!(para(note), html, "{note}");
        }
        assert!(body("```\n==a==\n```").contains("<code>==a==\n</code>"));
    }

    #[test]
    fn callouts_are_quotes_with_a_title() {
        let quote = "<blockquote class=\"markdown-alert-note\">\n";
        for (note, html) in [
            (
                "> [!tip]- My *title*\n> text",
                "<p>My <em>title</em></p>\n<p>text</p>\n",
            ),
            (
                "> [!warning]\n> text\n> more",
                "<p>Warning</p>\n<p>text<br />\nmore</p>\n",
            ),
            ("> [!note] **Bold**", "<p><strong>Bold</strong></p>\n"),
            ("> [!note]", "<p>Note</p>\n"),
        ] {
            assert_eq!(
                body(note).trim_start(),
                format!("{quote}{html}</blockquote>\n"),
                "{note}"
            );
        }
        assert_eq!(
            body("> [a] b").trim_start(),
            "<blockquote>\n<p>[a] b</p>\n</blockquote>\n"
        );
    }

    #[test]
    fn headings_can_be_linked_to() {
        let html =
            body("# What's *new*?\n## Step 1: `x`\n## Same\n## Same\n## Same 1\n## 🦊\n## ***");
        for id in [
            "<h1 id=\"what&#39;s-new?\"><span id=\"whats-new\"></span>",
            "<h2 id=\"step-1-x\">",
            "<h2 id=\"same\">",
            "<h2 id=\"same-1\">",
            "<h2 id=\"same-1-1\">",
            "<h2 id=\"🦊\">",
        ] {
            assert!(html.contains(id), "{id} in {html}");
        }
        assert_eq!(heading_id("What's *new*?"), "what's-new?");
        assert_eq!(heading_id("Step 1 x"), heading_id("Step 1: `x`"));
    }

    #[test]
    fn comments_are_left_out() {
        for (note, text) in [
            ("a %%secret%% b", "a  b"),
            ("a%%secret%%b%%secret%%", "ab"),
            ("%%secret%%    a", "a"),
            ("a **b %%secret** c%% d**", "a <strong>b  d</strong>"),
            ("a %%secret", "a "),
            ("a %%secret `x`\n\nsecret\n\n- secret", "a "),
            ("a 100% %%secret%%% b", "a 100% % b"),
            // The next `%%` ends a comment, also when the comment holds a backtick.
            ("%%it`s secret%%a `b %% c` d", "a <code>b %% c</code> d"),
            (
                "`%%a%%` %%secret%% `%%`",
                "<code>%%a%%</code>  <code>%%</code>",
            ),
            ("a <!-- secret --> b", "a  b"),
            ("a <!-- secret\r\nsecret --> b", "a  b"),
            ("a <!-- secret %% --> b %%secret", "a  b "),
            (
                "a <!-- <u> --> `<!-- b -->`",
                "a  <code>&lt;!-- b --&gt;</code>",
            ),
            ("%%<!--%% a", "a"),
        ] {
            assert_eq!(para(note).trim_end(), text.trim_end(), "{note}");
        }
        for (note, html) in [
            (
                "a\n\n%%\nsecret\n\n- secret\n\n# secret\n\n%%\n\nb",
                "<p>a</p>\n<p>b</p>\n",
            ),
            (
                "- a %%secret\n- secret%%\n- b",
                "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n",
            ),
            (
                "> a\n> %%\n> secret\n> %%",
                "<blockquote>\n<p>a</p>\n</blockquote>\n",
            ),
            (
                "%%secret%%\n\n```\n%% a\n```\n\n%%secret%%\n\n    %% b\n\n%%secret",
                "<pre><code>%% a\n</code></pre>\n<pre><code>%% b\n</code></pre>\n",
            ),
            (
                "%%\n```\nsecret\n%%\n\na\n\n~~~\n%% b %%\n~~~",
                "<p>a</p>\n<pre><code>%% b %%\n</code></pre>\n",
            ),
            ("<!-- secret\n\n# secret\n-->\n\na", "<p>a</p>\n"),
            ("<!-- secret\r\n\r\nsecret -->\r\n\r\na", "<p>a</p>\n"),
            ("a\n\n<!-- secret\n\n%%secret", "<p>a</p>\n"),
            (
                "> <!-- secret\n\na",
                "<blockquote>\n</blockquote>\n<p>a</p>\n",
            ),
            (
                "<div>\n<!-- secret\nsecret --> <b>\n\na",
                "&lt;div&gt;\n &lt;b&gt;\n<p>a</p>\n",
            ),
            ("<!-- secret --> **a** <i>", " **a** &lt;i&gt;"),
            ("<!-- secret --> a %%secret%%\n", " a \n"),
            ("<!-- secret %% -->\n\na", "<p>a</p>\n"),
        ] {
            let body = body(note);
            let short = |html: &str| html.trim().replace("\n\n", "\n");
            assert_eq!(short(&body), short(html), "{note}");
        }
    }

    #[test]
    fn comments_leave_no_trace_elsewhere() {
        for comment in ["%%secret%%", "<!--secret-->"] {
            for (note, html) in [
                ("# A C", "<h1 id=\"a-b\">A  B</h1>"),
                (
                    "[x](Plan.md \"tC\")",
                    "<a href=\"Plan.html\" title=\"t\">x</a>",
                ),
                ("![aC](pic%202.png)", "<img src=\"pic%202.png\" alt=\"a\">"),
                ("![[pic 2.png|aC]]", "<img src=\"pic%202.png\" alt=\"a\">"),
                ("[[HomeC]]", "<a href=\"../Home.html\">Home</a>"),
                ("![[goneC]]", "<span class=\"missing\">gone</span>"),
                (
                    "[x](https://e.example/C)",
                    "<a href=\"https://e.example/\">x</a>",
                ),
                ("> [!note] TC", "<p>T</p>"),
            ] {
                let note = note.replace("A C", "A C B").replace('C', comment);
                let page = body(&note);
                assert!(page.contains(html), "{note}: {page}");
                assert!(!page.contains("secret"), "{note}: {page}");
            }
            let page = body(&format!("a[^1C]\n\n[^1C]: b {comment}").replace('C', "%%secret%%"));
            assert!(page.contains("id=\"fn:1\""), "{page}");
            assert!(!page.contains("secret"), "{page}");
            assert!(!body(&format!("a[^x]\n\n[^x]: b {comment}")).contains("secret"));
        }
        // A footnote's name isn't shown, whatever is in it.
        assert!(!body("a[^<!--secret-->]\n\n[^<!--secret-->]: b").contains("secret"));
    }

    /// The checks see what is left, so a comment can't hide a tag or address from them.
    #[test]
    fn text_around_a_comment_is_still_checked() {
        for comment in ["%%x%%", "<!-- x -->", "%%<!--%%", "%%\n%%"] {
            for note in [
                "<scrCipt>alert(1)</scrCipt>",
                "a <scrCipt>alert(1)</scrCipt>",
                "<C/script><Cscript>alert(1)</script>",
                "<div>\n<scrCipt>alert(1)</scrCipt>\n</div>",
                "a <imCg src=x onerror=alert(1)>",
                "a <uC onclick=alert(1)>b</u>",
                "<details C open ontoggle=alert(1)>",
            ] {
                let note = note.replace('C', comment);
                let left = body(&note).replace("<p>", "").replace("</p>", "");
                let left = left.replace("<br />", "");
                assert!(!left.contains('<'), "{note}: {left}");
            }
            for note in [
                "[x](javaCscript:alert(1))",
                "[x](<javaCscript:alert(1)>)",
                "[x](<Cjavascript:alert(1)>)",
                "[x](<javascriptC:alert(1)>)",
                "![x](<javaCscript:alert(1)>)",
                "![x](<datCa:text/html,x>)",
                "[x][r]\n\n[r]: <javaCscript:alert(1)>",
                "<javaCscript:alert(1)>",
                "[[javaCscript:alert(1)]]",
            ] {
                let note = note.replace('C', comment);
                let page = body(&note);
                assert!(
                    !page.contains("href") && !page.contains("src="),
                    "{note}: {page}"
                );
            }
        }
        assert_eq!(para("[x](java%%x%%script:alert(1))"), "x");
        assert_eq!(para("[x](java<!--x-->script:alert(1))"), "x");
        // An address that is fine once the comment is gone is a link.
        let link = "<a href=\"https://e.example\">x</a>";
        assert_eq!(para("[x](htt%%x%%ps://e.example)"), link);
    }

    /// Past the last round nothing is spared, so no comment is shown.
    #[test]
    fn a_note_full_of_comments_ends() {
        let note = "%%`secret%%a\n".repeat(ROUNDS * 2);
        assert!(!body(&note).contains("secret"));
        assert_eq!(body(&note).matches('a').count(), ROUNDS * 2);
    }
}
