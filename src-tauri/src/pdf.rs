//! The open note as a PDF, Windows only. The note's page (html.rs) is opened in a hidden window
//! of its own and WebView2 prints it. A note can hold text clipped from websites, so that window
//! gets nothing but the page and its pictures: no scripts, no commands (`from_main_only`, and no
//! capability names it), no network, and nothing it could ask for by path.

use crate::html::{PRINT_POLICY, Site, note_name};
use crate::vault;
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tauri::http::{Response, StatusCode, header};
use tauri::webview::{NewWindowResponse, PageLoadEvent, PlatformWebview};
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_7, ICoreWebView2Environment6, ICoreWebView2PrintSettings,
};
use webview2_com::PrintToPdfCompletedHandler;
use windows::core::{HSTRING, Interface};

/// The scheme the print window gets its page from. WebView2 shows it as
/// `http://foxprint.localhost`, which never reaches the network.
pub const SCHEME: &str = "foxprint";

/// How long loading and printing may take together.
const LIMIT: Duration = Duration::from_secs(60);

/// A4 and its margins in inches, the unit WebView2 takes.
const PAGE: (f64, f64) = (210.0 / 25.4, 297.0 / 25.4);
const MARGIN: f64 = 18.0 / 25.4;

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Saved {
    /// The PDF's file name.
    pub name: String,
    /// Its size in bytes.
    pub size: u64,
}

/// What the print window may load, while there is one.
#[derive(Default)]
pub struct Printer(Mutex<Current>);

#[derive(Default)]
struct Current {
    /// How many jobs there have been, which is also the number of the last one.
    count: u64,
    job: Option<Arc<Job>>,
}

struct Job {
    number: u64,
    page: String,
    /// The pictures the page uses: the path in the vault and on disk. The page asks for them by
    /// their place in this list.
    pictures: Vec<(String, PathBuf)>,
    /// The first picture that couldn't be read.
    problem: Mutex<Option<String>>,
}

impl Job {
    /// Each job has its own window, so a late request of an older one finds nothing.
    fn window(&self) -> String {
        format!("print-{}", self.number)
    }

    fn address(&self) -> String {
        format!("{SCHEME}://localhost/{}/", self.number)
    }
}

impl Printer {
    fn current(&self) -> std::sync::MutexGuard<'_, Current> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, page: String, pictures: Vec<(String, PathBuf)>) -> Arc<Job> {
        let mut current = self.current();
        current.count += 1;
        let job = Arc::new(Job {
            number: current.count,
            page,
            pictures,
            problem: Mutex::default(),
        });
        current.job = Some(job.clone());
        job
    }

    /// Answer a request of the scheme. Only the window of the current job gets its page and the
    /// pictures in its list; the address is compared as a whole and never used as a path.
    /// This can read a big file, so not on the main thread.
    pub fn answer(&self, window: &str, address: &str) -> Response<Vec<u8>> {
        let job = self.current().job.clone();
        let Some(job) = job.filter(|job| job.window() == window) else {
            return refused();
        };
        let Some(asked) = address.strip_prefix(&job.address()) else {
            return refused();
        };
        if asked == "page" {
            return found("text/html; charset=utf-8", job.page.clone().into_bytes());
        }
        let picture = (0..job.pictures.len()).find(|at| at.to_string() == asked);
        let Some((name, path)) = picture.map(|at| &job.pictures[at]) else {
            return refused();
        };
        match fs::read(path) {
            Ok(bytes) => found(content_type(name), bytes),
            Err(e) => {
                let mut problem = job.problem.lock().unwrap_or_else(PoisonError::into_inner);
                problem.get_or_insert(format!("couldn't read {name}: {e}"));
                refused()
            }
        }
    }
}

fn refused() -> Response<Vec<u8>> {
    response(StatusCode::NOT_FOUND, "text/plain", Vec::new())
}

fn found(kind: &'static str, body: Vec<u8>) -> Response<Vec<u8>> {
    response(StatusCode::OK, kind, body)
}

fn response(status: StatusCode, kind: &'static str, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, kind),
        (header::CONTENT_SECURITY_POLICY, PRINT_POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        headers.insert(name, header::HeaderValue::from_static(value));
    }
    response
}

/// The type of each kind of file that html.rs shows as a picture.
fn content_type(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Add the scheme to the app. Every window can ask, but only the print window gets an answer.
pub fn register<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(Printer::default())
        .register_asynchronous_uri_scheme_protocol(SCHEME, |context, request, responder| {
            let app = context.app_handle().clone();
            let window = context.webview_label().to_owned();
            tauri::async_runtime::spawn_blocking(move || {
                let address = request.uri().to_string();
                responder.respond(app.state::<Printer>().answer(&window, &address));
            });
        })
}

/// The file name to offer for a note.
pub fn suggested_name(note: &str) -> String {
    format!("{}.pdf", note_name(note))
}

/// Print the note at `note` to `target`. This waits for the window, so never on the main thread.
pub fn export<R: Runtime>(
    app: &AppHandle<R>,
    vault: &Path,
    note: &str,
    target: &Path,
) -> Result<Saved, String> {
    let text = vault::read_note(vault, note)?;
    save(vault, target, |tmp| {
        let (page, pictures) = page(vault, note, &text)?;
        print(app, page, pictures, tmp)
    })
}

/// The note's page and where its pictures are on disk.
fn page(vault: &Path, note: &str, text: &str) -> Result<(String, Vec<(String, PathBuf)>), String> {
    let files: Vec<String> = vault::list_all(vault)?
        .into_iter()
        .map(|f| f.path)
        .collect();
    let is_note = |path: &&String| path.to_lowercase().ends_with(".md");
    let notes = files.iter().filter(is_note).cloned().collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let (page, pictures) = Site::new("", notes, &files, &[]).print_page(note, text);
    let on_disk = |name: String| {
        let path = vault.join(&name);
        (name, path)
    };
    Ok((page, pictures.into_iter().map(on_disk).collect()))
}

fn cant_write(e: impl std::fmt::Display) -> String {
    format!("couldn't write the PDF: {e}")
}

/// Let `print` make a PDF in a hidden file next to `target`, then put it there. An older PDF is
/// replaced only by a complete new one.
fn save(
    vault: &Path,
    target: &Path,
    print: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Saved, String> {
    let root = fs::canonicalize(vault).map_err(|e| format!("couldn't read the vault: {e}"))?;
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the PDF needs a file name")?;
    // Also keeps a note from being replaced by a PDF.
    if !name.to_lowercase().ends_with(".pdf") {
        return Err("the file name must end in .pdf".into());
    }
    // WebView2 gets the folder as it was picked: it may not know the `\\?\` of a canonical path.
    let dir = target.parent().filter(|d| d.is_absolute());
    let dir = dir.ok_or("the folder for the PDF doesn't exist")?;
    let real = fs::canonicalize(dir).map_err(|_| "the folder for the PDF doesn't exist")?;
    if let Ok(rel) = real.strip_prefix(&root)
        && rel.iter().any(vault::is_hidden)
    {
        return Err("the PDF can't go into a hidden folder of the vault".into());
    }
    match fs::metadata(target) {
        Ok(meta) if meta.is_dir() => return Err(format!("{name} is a folder")),
        // Something else that is only called .pdf stays.
        Ok(meta) if meta.len() > 0 => {
            let file = fs::File::open(target);
            if !file
                .and_then(|f| is_pdf(&f))
                .map_err(|e| format!("couldn't replace {name}: {e}"))?
            {
                return Err(format!("{name} isn't a PDF, so it wasn't replaced"));
            }
        }
        _ => {}
    }

    let tmp = dir.join(format!(".{name}.foxnotes.tmp"));
    // Made here first, because the system's own words say best why a folder can't be written to.
    let saved = fs::File::create(&tmp)
        .map_err(cant_write)
        .and_then(|file| {
            // Closed first: WebView2 wants the file for itself.
            drop(file);
            print(&tmp)
        })
        .and_then(|()| {
            // Opened for writing, which Windows wants before it flushes a file to disk.
            let file = fs::File::options().read(true).write(true).open(&tmp);
            let file = file.map_err(cant_write)?;
            if !is_pdf(&file).map_err(cant_write)? {
                return Err("Windows didn't make a valid PDF".into());
            }
            file.sync_all().map_err(cant_write)?;
            let size = file.metadata().map_err(cant_write)?.len();
            drop(file);
            fs::rename(&tmp, target).map_err(cant_write)?;
            Ok(Saved {
                name: name.to_owned(),
                size,
            })
        });
    if saved.is_err() {
        remove(&tmp);
    }
    saved
}

fn is_pdf(mut file: &fs::File) -> std::io::Result<bool> {
    let mut start = Vec::new();
    Read::by_ref(&mut file).take(4).read_to_end(&mut start)?;
    Ok(start == b"%PDF")
}

/// A print that was stopped can hold its file a moment longer.
fn remove(tmp: &Path) {
    for _ in 0..30 {
        match fs::remove_file(tmp) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => return,
        }
    }
}

/// Ends the job and closes its window however printing ends.
struct Printing<'a, R: Runtime> {
    app: &'a AppHandle<R>,
    job: Arc<Job>,
}

impl<R: Runtime> Drop for Printing<'_, R> {
    fn drop(&mut self) {
        self.app.state::<Printer>().current().job = None;
        if let Some(window) = self.app.get_webview_window(&self.job.window()) {
            let _ = window.destroy();
        }
    }
}

/// Open `page` in a hidden window and print it to `target`.
fn print<R: Runtime>(
    app: &AppHandle<R>,
    page: String,
    pictures: Vec<(String, PathBuf)>,
    target: &Path,
) -> Result<(), String> {
    let job = app.state::<Printer>().start(page, pictures);
    let printing = Printing { app, job };
    let job = &printing.job;
    let end = Instant::now() + LIMIT;

    let (loaded, wait_loaded) = channel();
    let window = open(app, job, loaded).map_err(|e| format!("couldn't start printing: {e}"))?;
    // Comes after the pictures too.
    wait(&wait_loaded, end)?;
    let problem = job.problem.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(problem) = problem.clone() {
        return Err(problem);
    }
    drop(problem);

    let (done, wait_done) = channel();
    let path = HSTRING::from(target.as_os_str());
    window
        .with_webview(move |view| {
            let failed = done.clone();
            if let Err(e) = print_to_pdf(&view, &path, done) {
                let _ = failed.send(Err(e));
            }
        })
        .map_err(|e| format!("couldn't start printing: {e}"))?;
    wait(&wait_done, end)?.map_err(|e| format!("couldn't print: {e}"))
}

fn wait<T>(result: &Receiver<T>, end: Instant) -> Result<T, String> {
    result
        .recv_timeout(end.saturating_duration_since(Instant::now()))
        .map_err(|e| match e {
            RecvTimeoutError::Timeout => format!(
                "printing wasn't done after {} seconds, so it was stopped",
                LIMIT.as_secs()
            ),
            RecvTimeoutError::Disconnected => "the print window closed too early".into(),
        })
}

/// The hidden window, which can show the job's page and nothing else.
fn open<R: Runtime>(
    app: &AppHandle<R>,
    job: &Job,
    loaded: Sender<()>,
) -> Result<WebviewWindow<R>, String> {
    let page = format!("{}page", job.address());
    let url = tauri::Url::parse(&page).map_err(|e| e.to_string())?;
    // As WebView2 names it.
    let shown = page.replacen("://", ".", 1);
    let shown = format!("http://{shown}");
    WebviewWindowBuilder::new(app, job.window(), WebviewUrl::CustomProtocol(url))
        .title("FoxNotes")
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .incognito(true)
        .devtools(false)
        .disable_javascript()
        .on_navigation(move |url| url.as_str() == shown)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .on_page_load(move |_, load| {
            if load.event() == PageLoadEvent::Finished {
                let _ = loaded.send(());
            }
        })
        .build()
        .map_err(|e| e.to_string())
}

type Printed = Result<(), windows::core::Error>;

/// Start printing; `done` hears how it ended. Runs on the main thread, which it doesn't hold up.
fn print_to_pdf(view: &PlatformWebview, path: &HSTRING, done: Sender<Printed>) -> Printed {
    // SAFETY: these are WebView2's own objects, used on the thread they belong to.
    unsafe {
        let environment: ICoreWebView2Environment6 = view.environment().cast()?;
        let webview: ICoreWebView2_7 = view.controller().CoreWebView2()?.cast()?;
        let settings = environment.CreatePrintSettings()?;
        set_up(&settings)?;
        let handler = PrintToPdfCompletedHandler::create(Box::new(move |result, printed| {
            // A failure can also come without an error code.
            let failed = || windows::core::Error::from(windows::Win32::Foundation::E_FAIL);
            let _ = done.send(result.and_then(|()| printed.then_some(()).ok_or_else(failed)));
            Ok(())
        }));
        webview.PrintToPdf(path, &settings, &handler)
    }
}

unsafe fn set_up(settings: &ICoreWebView2PrintSettings) -> Printed {
    // SAFETY: as in `print_to_pdf`.
    unsafe {
        settings.SetPageWidth(PAGE.0)?;
        settings.SetPageHeight(PAGE.1)?;
        settings.SetMarginTop(MARGIN)?;
        settings.SetMarginBottom(MARGIN)?;
        settings.SetMarginLeft(MARGIN)?;
        settings.SetMarginRight(MARGIN)?;
        settings.SetShouldPrintBackgrounds(true)?;
        // No address, title or date.
        settings.SetShouldPrintHeaderAndFooter(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder holding a vault (`v`) with a note and two pictures, and room outside it.
    fn temp_vault(tag: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("foxnotes-pdf-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let vault = dir.join("v");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::create_dir_all(vault.join("Projects/pics")).unwrap();
        fs::write(vault.join("Projects/plan.md"), "two").unwrap();
        fs::write(vault.join("Projects/pics/lapė 1.png"), "fox").unwrap();
        fs::write(vault.join("other.png"), "other").unwrap();
        (dir, vault)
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
    fn a_page_lists_only_the_pictures_it_shows() {
        let (dir, vault) = temp_vault("page");
        let text = "![[lapė 1.png]] ![[../../secret.png]] ![](file:///C:/x.png)";
        let (page, pictures) = page(&vault, "Projects/plan.md", text).unwrap();
        let name = "Projects/pics/lapė 1.png".to_owned();
        assert_eq!(pictures, [(name.clone(), vault.join(name))]);
        assert!(page.contains("<img src=\"0\""));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_current_window_gets_its_page_and_listed_pictures() {
        let (dir, vault) = temp_vault("scheme");
        let name = "Projects/pics/lapė 1.png".to_owned();
        let pictures = vec![
            (name.clone(), vault.join(name)),
            ("gone.png".into(), vault.join("gone.png")),
        ];
        let printer = Printer::default();
        assert_eq!(
            printer
                .answer("print-1", "foxprint://localhost/1/page")
                .status(),
            StatusCode::NOT_FOUND
        );
        let job = printer.start("<p>page</p>".into(), pictures.clone());
        let get = |window: &str, path: &str| {
            let answer = printer.answer(window, &format!("foxprint://localhost{path}"));
            let policy = &answer.headers()[header::CONTENT_SECURITY_POLICY];
            assert_eq!(policy, PRINT_POLICY);
            (answer.status() == StatusCode::OK).then(|| answer.into_body())
        };
        assert_eq!(get("print-1", "/1/page").unwrap(), b"<p>page</p>");
        assert_eq!(get("print-1", "/1/0").unwrap(), b"fox");
        let kind = printer.answer("print-1", "foxprint://localhost/1/0");
        assert_eq!(kind.headers()[header::CONTENT_TYPE], "image/png");
        for window in ["main", "print-2", "print-", ""] {
            assert_eq!(get(window, "/1/page"), None, "{window}");
            assert_eq!(get(window, "/1/0"), None, "{window}");
        }
        for path in [
            "",
            "/",
            "/1/",
            "/1/2",
            "/1/00",
            "/1/+0",
            "/1/0?x",
            "/1/%30",
            "/1/page/",
            "/2/page",
            "/1/../1/0",
            "/1/0/../0",
            "/1/other.png",
            "/1/../../other.png",
            "/1/%2e%2e/other.png",
            "/1/..%5Cother.png",
            "/1/Projects/pics/lap%C4%97%201.png",
            "/other.png",
        ] {
            assert_eq!(get("print-1", path), None, "{path}");
        }
        for address in ["foxprint://evil/1/page", "tauri://localhost/1/page"] {
            let answer = printer.answer("print-1", address);
            assert_eq!(answer.status(), StatusCode::NOT_FOUND, "{address}");
        }
        assert_eq!(*job.problem.lock().unwrap(), None);
        // A picture that can't be read is remembered, because it would be missing in the PDF.
        assert_eq!(get("print-1", "/1/1"), None);
        let problem = job.problem.lock().unwrap().clone().unwrap();
        assert!(problem.starts_with("couldn't read gone.png: "), "{problem}");

        // The next job ends this one.
        printer.start("new".into(), pictures);
        assert_eq!(get("print-1", "/1/page"), None);
        assert_eq!(get("print-1", "/2/page"), None);
        assert_eq!(get("print-2", "/1/0"), None);
        assert_eq!(get("print-2", "/2/page").unwrap(), b"new");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_pdf_replaces_only_a_pdf_and_stays_out_of_hidden_folders() {
        let (dir, vault) = temp_vault("target");
        let write = |tmp: &Path| fs::write(tmp, "%PDF-1.7 new").map_err(|e| e.to_string());
        let never = |_: &Path| -> Result<(), String> { panic!("printed") };
        let refused = |target: &str| save(&vault, &dir.join(target), never).unwrap_err();

        for target in ["v/Projects/plan.md", "out", "out.pdf.zip"] {
            assert_eq!(refused(target), "the file name must end in .pdf");
        }
        assert!(refused("v/.obsidian/out.pdf").contains("hidden folder"));
        assert!(refused("none/out.pdf").contains("doesn't exist"));
        assert!(save(&vault, Path::new("out.pdf"), never).is_err());
        fs::create_dir(dir.join("folder.pdf")).unwrap();
        assert_eq!(refused("folder.pdf"), "folder.pdf is a folder");
        fs::write(dir.join("notes.pdf"), "my notes").unwrap();
        assert!(refused("notes.pdf").contains("isn't a PDF"));
        assert_eq!(fs::read(dir.join("notes.pdf")).unwrap(), b"my notes");

        fs::write(dir.join("empty.pdf"), "").unwrap();
        for target in ["Žąsys 🦊.PDF", "empty.pdf", "v/Projects/in vault.pdf"] {
            let target = dir.join(target);
            // The second time it replaces its own PDF.
            for _ in 0..2 {
                let saved = save(&vault, &target, write).unwrap();
                assert_eq!(saved.size, 12);
                assert_eq!(Some(saved.name.as_ref()), target.file_name());
                assert_eq!(fs::read(&target).unwrap(), b"%PDF-1.7 new");
            }
        }
        assert_eq!(
            file_names(&dir),
            ["empty.pdf", "folder.pdf", "notes.pdf", "v", "Žąsys 🦊.PDF"]
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_print_keeps_the_older_pdf_and_leaves_nothing() {
        let (dir, vault) = temp_vault("failed");
        let target = dir.join("out.pdf");
        fs::write(&target, "%PDF old").unwrap();
        type Print = fn(&Path) -> Result<(), String>;
        let prints: [(Print, &str); 4] = [
            (|_| Err("stopped".into()), "stopped"),
            (|_| Ok(()), "valid PDF"),
            (
                |tmp| fs::write(tmp, "<html>").map_err(|e| e.to_string()),
                "valid PDF",
            ),
            (
                |tmp| fs::remove_file(tmp).map_err(|e| e.to_string()),
                "couldn't write the PDF",
            ),
        ];
        for (print, message) in prints {
            let error = save(&vault, &target, print).unwrap_err();
            assert!(error.contains(message), "{error}");
            assert_eq!(fs::read(&target).unwrap(), b"%PDF old");
            assert_eq!(file_names(&dir), ["out.pdf", "v"]);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_name_comes_from_the_note() {
        assert_eq!(suggested_name("Projects/Plan 1.2.md"), "Plan 1.2.pdf");
    }

    #[test]
    fn waiting_ends_with_a_clear_message() {
        let (sender, receiver) = channel::<()>();
        let error = wait(&receiver, Instant::now()).unwrap_err();
        assert!(error.contains("60 seconds"), "{error}");
        drop(sender);
        let error = wait(&receiver, Instant::now() + LIMIT).unwrap_err();
        assert!(error.contains("closed"), "{error}");
    }

    /// The windows a capability names may use plugins and Tauri's own commands.
    #[test]
    fn no_capability_names_the_print_window() {
        for file in fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities")).unwrap() {
            let text = fs::read_to_string(file.unwrap().path()).unwrap();
            let capability: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(capability["windows"], serde_json::json!(["main"]));
            assert_eq!(capability.get("webviews"), None);
        }
    }
}
