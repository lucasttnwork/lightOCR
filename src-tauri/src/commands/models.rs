use std::sync::Arc;
use tokio::sync::Mutex;
use serde::Serialize;
use tauri::Emitter;

use crate::config::{AppState, get_catalog, get_catalog_map};
use crate::model_manager;
use crate::binary_manager;

#[derive(Debug, Serialize)]
pub struct ModelStatusResponse {
    pub model_ready: bool,
    pub mmproj_ready: bool,
    pub binary_ready: bool,
    pub model_size: u64,
    pub mmproj_size: u64,
    pub active_model_id: String,
}

#[derive(Debug, Serialize)]
pub struct ModelVariantInfo {
    pub id: String,
    pub family: String,
    pub label: String,
    pub quant: String,
    pub filename: String,
    pub size_bytes: u64,
    pub description: String,
    pub downloaded: bool,
}

#[derive(Debug, Serialize)]
pub struct ModelCatalogResponse {
    pub active_model_id: String,
    pub models: Vec<ModelVariantInfo>,
}

#[tauri::command]
pub async fn get_model_status(
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
) -> Result<ModelStatusResponse, String> {
    let state = state.lock().await;
    let model = state.get_active_model();
    let model_path = state.get_model_path(model);
    let mmproj_path = state.get_mmproj_path(model);

    Ok(ModelStatusResponse {
        model_ready: model_path.exists(),
        mmproj_ready: mmproj_path.exists(),
        binary_ready: state.binary_ready(),
        model_size: model_path.metadata().map(|m| m.len()).unwrap_or(0),
        mmproj_size: mmproj_path.metadata().map(|m| m.len()).unwrap_or(0),
        active_model_id: state.active_model_id.clone(),
    })
}

#[tauri::command]
pub async fn get_model_catalog(
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
) -> Result<ModelCatalogResponse, String> {
    let state = state.lock().await;
    let catalog = get_catalog();

    let models: Vec<ModelVariantInfo> = catalog
        .iter()
        .map(|m| {
            let model_path = state.get_model_path(m);
            let mmproj_path = state.get_mmproj_path(m);
            ModelVariantInfo {
                id: m.id.clone(),
                family: m.family.clone(),
                label: m.label.clone(),
                quant: m.quant.clone(),
                filename: m.filename.clone(),
                size_bytes: m.size_bytes,
                description: m.description.clone(),
                downloaded: model_path.exists() && mmproj_path.exists(),
            }
        })
        .collect();

    Ok(ModelCatalogResponse {
        active_model_id: state.active_model_id.clone(),
        models,
    })
}

#[tauri::command]
pub async fn select_model(
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
    model_id: String,
) -> Result<serde_json::Value, String> {
    let mut state = state.lock().await;
    state
        .set_active_model(&model_id)
        .map_err(|e| e.to_string())?;

    let model = state.get_active_model();
    let ready = state.models_ready(model);

    Ok(serde_json::json!({
        "status": if ready { "ready" } else { "not_downloaded" },
        "model_id": model_id,
    }))
}

#[tauri::command]
pub async fn download_model(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
    model_id: String,
) -> Result<serde_json::Value, String> {
    let catalog_map = get_catalog_map();
    let config_model = catalog_map
        .get(&model_id)
        .ok_or_else(|| format!("Model {} not found in catalog", model_id))?
        .clone();

    // Convert config::ModelVariant → model_manager::ModelVariant
    let model = model_manager::ModelVariant {
        id: config_model.id.clone(),
        family: config_model.family.clone(),
        label: config_model.label.clone(),
        quant: config_model.quant.clone(),
        filename: config_model.filename.clone(),
        repo_id: config_model.repo_id.clone(),
        mmproj_filename: config_model.mmproj_filename.clone(),
        size_bytes: config_model.size_bytes,
        description: config_model.description.clone(),
    };

    let models_dir;
    let legacy_dir;
    let bin_dir;
    let binary_is_ready;
    {
        let state = state.lock().await;
        models_dir = state.models_dir.clone();
        legacy_dir = state.legacy_models_dir.clone();
        bin_dir = state.bin_dir.clone();
        binary_is_ready = state.binary_ready();
    }

    let app_handle = app.clone();

    // Spawn download task in background
    tokio::spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::channel(64);

        // Forward progress events to frontend
        let app_for_events = app_handle.clone();
        tokio::spawn(async move {
            while let Some(progress) = rx.recv().await {
                let _ = app_for_events.emit("download-progress", &progress);
            }
        });

        // Download model
        match model_manager::download_model_variant(&model, &models_dir, &legacy_dir, Some(&tx))
            .await
        {
            Ok(_) => {
                // Download binary if needed
                if !binary_is_ready {
                    if let Err(e) = binary_manager::download_binary(&bin_dir, Some(&tx)).await {
                        let _ = app_handle.emit(
                            "download-progress",
                            &model_manager::DownloadProgress {
                                filename: e.to_string(),
                                downloaded: 0,
                                total: 0,
                                phase: "error".to_string(),
                            },
                        );
                        return;
                    }
                }

                let _ = app_handle.emit(
                    "download-progress",
                    &model_manager::DownloadProgress {
                        filename: String::new(),
                        downloaded: 0,
                        total: 0,
                        phase: "completed".to_string(),
                    },
                );
            }
            Err(e) => {
                let _ = app_handle.emit(
                    "download-progress",
                    &model_manager::DownloadProgress {
                        filename: e.to_string(),
                        downloaded: 0,
                        total: 0,
                        phase: "error".to_string(),
                    },
                );
            }
        }
    });

    Ok(serde_json::json!({
        "status": "downloading",
        "model_id": model_id,
    }))
}

#[tauri::command]
pub async fn delete_model(
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
    model_id: String,
) -> Result<serde_json::Value, String> {
    let catalog_map = get_catalog_map();
    let model = catalog_map
        .get(&model_id)
        .ok_or_else(|| format!("Model {} not found in catalog", model_id))?;

    let state = state.lock().await;
    let mut deleted_files: Vec<String> = Vec::new();

    let dirs = [&state.models_dir, &state.legacy_models_dir];
    for dir in &dirs {
        let model_path = dir.join(&model.filename);
        if model_path.exists() {
            std::fs::remove_file(&model_path).map_err(|e| e.to_string())?;
            deleted_files.push(model_path.to_string_lossy().to_string());
        }

        // Only delete mmproj if no other model in the same repo uses it
        let mmproj_path = dir.join(&model.mmproj_filename);
        if mmproj_path.exists() {
            let catalog = get_catalog();
            let other_uses = catalog.iter().any(|m| {
                m.id != model_id
                    && m.mmproj_filename == model.mmproj_filename
                    && state.models_dir.join(&m.filename).exists()
            });
            if !other_uses {
                std::fs::remove_file(&mmproj_path).map_err(|e| e.to_string())?;
                deleted_files.push(mmproj_path.to_string_lossy().to_string());
            }
        }
    }

    Ok(serde_json::json!({
        "status": "deleted",
        "model_id": model_id,
        "files": deleted_files,
    }))
}
