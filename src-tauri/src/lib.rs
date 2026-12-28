pub mod canvas;
pub mod commands;
pub mod index;
pub mod links;
pub mod props;
pub mod search;
pub mod storage;
pub mod tags;
pub mod tasks;
pub mod vault;
#[cfg(desktop)]
pub mod watcher;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .manage(commands::OpenVault::default());
    #[cfg(desktop)]
    let builder = builder.manage(commands::Watching::default());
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
        ])
        .run(tauri::generate_context!())
        .expect("FoxNotes failed to start");
}
