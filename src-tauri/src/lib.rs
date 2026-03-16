mod commands;
mod config;
mod converter;
mod gpu;
mod model_manager;
mod binary_manager;
mod markdown_builder;
mod docx_builder;
mod ocr_engine;
mod pipeline;

use std::sync::Arc;
use tokio::sync::Mutex;

pub use config::AppState;
pub use pipeline::JobStore;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::new();
    let job_store = pipeline::new_job_store();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(Arc::new(Mutex::new(app_state)))
        .manage(job_store)
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::health::get_health,
            commands::models::get_model_status,
            commands::models::get_model_catalog,
            commands::models::select_model,
            commands::models::download_model,
            commands::models::delete_model,
            commands::ocr::start_ocr,
            commands::ocr::get_ocr_status,
            commands::ocr::download_markdown,
            commands::ocr::download_docx,
            commands::ocr::get_preview_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
