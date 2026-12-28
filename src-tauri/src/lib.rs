pub mod canvas;
pub mod commands;
pub mod index;
pub mod links;
pub mod picture;
pub mod props;
pub mod search;
#[cfg(windows)]
pub mod snip;
pub mod storage;
pub mod tags;
pub mod tasks;
pub mod vault;
#[cfg(desktop)]
pub mod watcher;

/// Win+Alt+N from any program: bring FoxNotes forward and tell the front end to open quick
/// capture. Returns whether the key was free; the app works without it.
#[cfg(desktop)]
fn register_capture_shortcut(app: &tauri::App) -> bool {
    use tauri::{Emitter, Manager};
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
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
                // Nobody listens yet while the app is starting; then only the window comes forward.
                let _ = app.emit_to("main", "quick-capture", ());
            }
        })
        .is_ok()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .manage(commands::OpenVault::default())
        .manage(commands::CaptureShortcut::default());
    #[cfg(desktop)]
    let builder = builder.manage(commands::Watching::default()).setup(|app| {
        use tauri::Manager;
        let registered = register_capture_shortcut(app);
        app.state::<commands::CaptureShortcut>().set(registered);
        Ok(())
    });
    builder
        .invoke_handler(tauri::generate_handler![
            commands::open_vault,
            commands::last_vault,
            commands::list_notes,
            commands::backlinks,
            commands::search_notes,
            commands::read_note,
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
            commands::complete_task,
            commands::delete_note,
            commands::write_note,
            commands::daily_note,
            commands::append_daily,
            commands::capture_note,
            commands::capture_shortcut,
            commands::read_clipboard,
            commands::paste_picture,
            #[cfg(windows)]
            commands::take_screenshot,
        ])
        .run(tauri::generate_context!())
        .expect("FoxNotes failed to start");
}
