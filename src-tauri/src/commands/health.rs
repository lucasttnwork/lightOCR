use std::sync::Arc;
use tokio::sync::Mutex;
use serde::Serialize;

use crate::config::AppState;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub gpu_backend: String,
    pub model_ready: bool,
    pub mmproj_ready: bool,
    pub binary_ready: bool,
}

#[tauri::command]
pub async fn get_health(
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
) -> Result<HealthResponse, String> {
    let state = state.lock().await;
    let model = state.get_active_model();

    Ok(HealthResponse {
        status: "ok".to_string(),
        gpu_backend: state.gpu_backend.as_str().to_string(),
        model_ready: state.get_model_path(model).exists(),
        mmproj_ready: state.get_mmproj_path(model).exists(),
        binary_ready: state.binary_ready(),
    })
}
