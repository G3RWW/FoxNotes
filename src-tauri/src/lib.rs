pub mod commands;
pub mod index;
pub mod storage;
pub mod vault;
#[cfg(desktop)]
pub mod watcher;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(commands::OpenVault::default())
        .invoke_handler(tauri::generate_handler![
            commands::open_vault,
            commands::list_notes,
            commands::read_note,
            commands::write_note,
        ])
        .run(tauri::generate_context!())
        .expect("FoxNotes failed to start");
}
