mod commands;
mod packer;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::pack_images,
            commands::preview_bounds,
            commands::list_images
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
