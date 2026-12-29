#[cfg(desktop)]
pub mod calendars;
pub mod canvas;
#[cfg(desktop)]
pub mod clip;
pub mod commands;
pub mod dates;
#[cfg(desktop)]
pub mod export;
#[cfg(desktop)]
mod html;
#[cfg(desktop)]
pub mod ics;
#[cfg(desktop)]
pub mod import;
pub mod index;
pub mod links;
#[cfg(desktop)]
pub mod meeting;
#[cfg(desktop)]
pub mod notion;
pub mod old_dates;
#[cfg(windows)]
pub mod pdf;
pub mod picture;
pub mod props;
pub mod safe;
pub mod search;
#[cfg(windows)]
pub mod snip;
pub mod storage;
pub mod tags;
pub mod tasks;
pub mod vault;
#[cfg(desktop)]
pub mod watcher;

/// Bring the FoxNotes window to the front, also from the taskbar.
#[cfg(desktop)]
fn bring_forward(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// FoxNotes was started again while it runs: only show the window. A `foxnotes://` link is left
/// to `listen_for_clips`, so a bad one from a website doesn't even do that.
#[cfg(desktop)]
fn started_again(app: &tauri::AppHandle, args: Vec<String>, _folder: String) {
    let is_link = |arg: &String| tauri::Url::parse(arg).is_ok_and(|u| u.scheme() == clip::SCHEME);
    if !args.iter().skip(1).any(is_link) {
        bring_forward(app);
    }
}

/// Keep each page sent by the web clipper until the front end takes it. This does not register
/// the link with the system; the installer and "Turn on" in Settings do.
#[cfg(desktop)]
fn listen_for_clips(app: &tauri::App) {
    use tauri::{Emitter, Manager};
    use tauri_plugin_deep_link::DeepLinkExt;

    // Added here, not on the builder: there, a failing plugin would stop the app from starting.
    if app.handle().plugin(tauri_plugin_deep_link::init()).is_err() {
        return;
    }
    let handle = app.handle().clone();
    app.deep_link().on_open_url(move |event| {
        if let Some(clip) = event.urls().iter().find_map(clip::parse) {
            handle.state::<clip::PendingClip>().put(clip);
            bring_forward(&handle);
            // Nobody listens yet while the app is starting; the front end asks once it is ready.
            let _ = handle.emit_to("main", "clip", ());
        }
    });
    // The link that started the app.
    if let Ok(Some(urls)) = app.deep_link().get_current()
        && let Some(clip) = urls.iter().find_map(clip::parse)
    {
        app.state::<clip::PendingClip>().put(clip);
    }
}

/// Win+Alt+N from any program: bring FoxNotes forward and tell the front end to open quick
/// capture. Returns whether the key was free; the app works without it.
#[cfg(desktop)]
fn register_capture_shortcut(app: &tauri::App) -> bool {
    use tauri::Emitter;
    use tauri_plugin_global_shortcut::{
        Builder, Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
    };

    // Added here, not on the builder: there, a failing plugin would stop the app from starting.
    if app.handle().plugin(Builder::new().build()).is_err() {
        return false;
    }
    let key = Shortcut::new(Some(Modifiers::SUPER | Modifiers::ALT), Code::KeyN);
    app.global_shortcut()
        .on_shortcut(key, |app, _, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            bring_forward(app);
            // Nobody listens yet while the app is starting; then only the window comes forward.
            let _ = app.emit_to("main", "quick-capture", ());
        })
        .is_ok()
}

/// Only the main window may use the app's commands. Capabilities don't see to that: Tauri lets
/// every window whose page comes from the app call them, and the print window (pdf.rs) shows
/// notes that can hold text from websites.
pub fn from_main_only<R: tauri::Runtime>(
    commands: impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        if invoke.message.webview_ref().label() == "main" {
            return commands(invoke);
        }
        invoke.resolver.reject("not allowed in this window");
        true
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Must be the first plugin: a second FoxNotes stops here, before it starts anything else.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(started_again));
    let builder = builder
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .manage(commands::OpenVault::default())
        .manage(commands::CaptureShortcut::default())
        .manage(commands::OldDates::default());
    #[cfg(desktop)]
    let builder = builder
        .manage(commands::Watching::default())
        .manage(clip::PendingClip::default())
        .manage(export::Transfer::default())
        .manage(commands::CalendarList::default())
        .setup(|app| {
            use tauri::Manager;
            let registered = register_capture_shortcut(app);
            app.state::<commands::CaptureShortcut>().set(registered);
            listen_for_clips(app);
            Ok(())
        });
    #[cfg(windows)]
    let builder = pdf::register(builder);
    builder
        .invoke_handler(from_main_only(tauri::generate_handler![
            commands::open_vault,
            commands::last_vault,
            commands::list_notes,
            commands::note_order,
            commands::backlinks,
            commands::search_notes,
            commands::read_note,
            commands::note_dates,
            commands::create_note,
            commands::rename_note,
            commands::rename_preview,
            commands::undo_rename,
            commands::list_tags,
            commands::tagged_notes,
            commands::open_tasks,
            commands::note_properties,
            commands::link_graph,
            commands::list_canvases,
            commands::save_base,
            commands::list_bases,
            commands::set_property,
            commands::read_image,
            commands::save_drawing,
            commands::list_drawings,
            commands::read_drawing,
            commands::drawing_stat,
            commands::replace_drawing,
            commands::complete_task,
            commands::delete_note,
            commands::write_note,
            commands::save_note,
            commands::record_dates,
            commands::set_record_dates,
            commands::date_names,
            commands::set_date_name,
            commands::preview_old_dates,
            commands::add_old_dates,
            commands::undo_old_dates,
            commands::old_dates_added,
            commands::daily_note,
            commands::append_daily,
            commands::capture_note,
            commands::capture_shortcut,
            commands::read_clipboard,
            commands::paste_picture,
            #[cfg(windows)]
            commands::take_screenshot,
            #[cfg(desktop)]
            commands::take_clip,
            #[cfg(desktop)]
            commands::clip_link_on,
            #[cfg(desktop)]
            commands::turn_on_clip_link,
            commands::list_folders,
            #[cfg(desktop)]
            commands::export_zip,
            #[cfg(windows)]
            commands::export_pdf,
            #[cfg(desktop)]
            commands::import_folder,
            #[cfg(desktop)]
            commands::import_texts,
            #[cfg(desktop)]
            commands::import_notion,
            #[cfg(desktop)]
            commands::add_calendar_file,
            #[cfg(desktop)]
            commands::calendar_files,
            #[cfg(desktop)]
            commands::remove_calendar_file,
            #[cfg(desktop)]
            commands::calendar_events,
            #[cfg(desktop)]
            commands::meeting_note,
        ]))
        .run(tauri::generate_context!())
        .expect("FoxNotes failed to start");
}
