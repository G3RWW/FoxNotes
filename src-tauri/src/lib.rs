pub mod index;
pub mod storage;
pub mod vault;
#[cfg(desktop)]
pub mod watcher;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("FoxNotes failed to start");
}
