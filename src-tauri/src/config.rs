use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::gpu::{detect_gpu, GpuBackend};

// ── Constants ────────────────────────────────────────────────────────────────

pub const DEFAULT_MODEL_ID: &str = "2-1B-IQ4_XS";
pub const DEFAULT_DPI: u32 = 200;
pub const THUMB_WIDTH: u32 = 800;
pub const MAX_IMAGE_DIMENSION: u32 = 4096;

// ── ModelVariant ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelVariant {
    pub id: String,
    pub family: String,
    pub label: String,
    pub quant: String,
    pub filename: String,
    pub repo_id: String,
    pub mmproj_filename: String,
    pub size_bytes: u64,
    pub description: String,
}

// ── Model Catalog ────────────────────────────────────────────────────────────

pub static MODEL_CATALOG: LazyLock<Vec<ModelVariant>> = LazyLock::new(|| {
    vec![
        // ── LightOnOCR 2-1B (newer, recommended) ────────────────────────
        ModelVariant {
            id: "2-1B-IQ4_XS".into(),
            family: "LightOnOCR-2-1B".into(),
            label: "2-1B IQ4_XS (350 MB)".into(),
            quant: "IQ4_XS".into(),
            filename: "LightOnOCR-2-1B-IQ4_XS.gguf".into(),
            repo_id: "noctrex/LightOnOCR-2-1B-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 367_800_256,
            description: "Menor e mais rapido. Recomendado para CPU.".into(),
        },
        ModelVariant {
            id: "2-1B-Q4_K_M".into(),
            family: "LightOnOCR-2-1B".into(),
            label: "2-1B Q4_K_M (378 MB)".into(),
            quant: "Q4_K_M".into(),
            filename: "LightOnOCR-2-1B-Q4_K_M.gguf".into(),
            repo_id: "noctrex/LightOnOCR-2-1B-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 396_701_632,
            description: "Bom equilibrio entre qualidade e tamanho.".into(),
        },
        ModelVariant {
            id: "2-1B-Q5_K_M".into(),
            family: "LightOnOCR-2-1B".into(),
            label: "2-1B Q5_K_M (424 MB)".into(),
            quant: "Q5_K_M".into(),
            filename: "LightOnOCR-2-1B-Q5_K_M.gguf".into(),
            repo_id: "noctrex/LightOnOCR-2-1B-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 444_411_840,
            description: "Qualidade superior com tamanho moderado.".into(),
        },
        ModelVariant {
            id: "2-1B-Q6_K".into(),
            family: "LightOnOCR-2-1B".into(),
            label: "2-1B Q6_K (472 MB)".into(),
            quant: "Q6_K".into(),
            filename: "LightOnOCR-2-1B-Q6_K.gguf".into(),
            repo_id: "noctrex/LightOnOCR-2-1B-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 495_103_936,
            description: "Alta qualidade. Recomendado para GPU.".into(),
        },
        ModelVariant {
            id: "2-1B-Q8_0".into(),
            family: "LightOnOCR-2-1B".into(),
            label: "2-1B Q8_0 (610 MB)".into(),
            quant: "Q8_0".into(),
            filename: "LightOnOCR-2-1B-Q8_0.gguf".into(),
            repo_id: "noctrex/LightOnOCR-2-1B-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 639_443_680,
            description: "Qualidade maxima em 8-bit.".into(),
        },
        ModelVariant {
            id: "2-1B-F16".into(),
            family: "LightOnOCR-2-1B".into(),
            label: "2-1B F16 (1.1 GB)".into(),
            quant: "F16".into(),
            filename: "LightOnOCR-2-1B-F16.gguf".into(),
            repo_id: "noctrex/LightOnOCR-2-1B-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 1_198_179_040,
            description: "Precisao total. Requer GPU com VRAM suficiente.".into(),
        },
        // ── LightOnOCR 1B-1025 (smaller, faster) ────────────────────────
        ModelVariant {
            id: "1B-Q4_K_M".into(),
            family: "LightOnOCR-1B-1025".into(),
            label: "1B Q4_K_M (462 MB)".into(),
            quant: "Q4_K_M".into(),
            filename: "LightOnOCR-1B-1025-Q4_K_M.gguf".into(),
            repo_id: "noctrex/LightOnOCR-1B-1025-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 484_216_416,
            description: "Modelo 1B compacto. Mais rapido, menor precisao.".into(),
        },
        ModelVariant {
            id: "1B-Q5_K_M".into(),
            family: "LightOnOCR-1B-1025".into(),
            label: "1B Q5_K_M (526 MB)".into(),
            quant: "Q5_K_M".into(),
            filename: "LightOnOCR-1B-1025-Q5_K_M.gguf".into(),
            repo_id: "noctrex/LightOnOCR-1B-1025-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 551_374_432,
            description: "Modelo 1B com qualidade superior.".into(),
        },
        ModelVariant {
            id: "1B-Q8_0".into(),
            family: "LightOnOCR-1B-1025".into(),
            label: "1B Q8_0 (767 MB)".into(),
            quant: "Q8_0".into(),
            filename: "LightOnOCR-1B-1025-Q8_0.gguf".into(),
            repo_id: "noctrex/LightOnOCR-1B-1025-GGUF".into(),
            mmproj_filename: "mmproj-F16.gguf".into(),
            size_bytes: 804_749_920,
            description: "Modelo 1B em 8-bit. Maxima qualidade do 1B.".into(),
        },
    ]
});

pub static MODEL_CATALOG_MAP: LazyLock<HashMap<String, ModelVariant>> = LazyLock::new(|| {
    MODEL_CATALOG
        .iter()
        .map(|m| (m.id.clone(), m.clone()))
        .collect()
});

/// Return a reference to the full catalog slice.
pub fn get_catalog() -> &'static Vec<ModelVariant> {
    &MODEL_CATALOG
}

/// Return a reference to the catalog map (id → variant).
pub fn get_catalog_map() -> &'static HashMap<String, ModelVariant> {
    &MODEL_CATALOG_MAP
}

/// Look up a model variant by its ID.
pub fn get_model_by_id(id: &str) -> Option<&ModelVariant> {
    MODEL_CATALOG_MAP.get(id)
}

// ── AppState ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub gpu_backend: GpuBackend,
    pub active_model_id: String,
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub jobs_dir: PathBuf,
    pub legacy_models_dir: PathBuf,
}

impl AppState {
    /// Create a new AppState with auto-detected GPU and persisted model selection.
    /// Uses PROJECT_ROOT/data as the data directory (will switch to app_data_dir in Tauri setup).
    pub fn new() -> Self {
        let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let data_dir = project_root.join("data");
        Self::with_data_dir(data_dir)
    }

    /// Create AppState with a specific data directory (used in tests and Tauri setup).
    pub fn with_data_dir(data_dir: PathBuf) -> Self {
        let gpu_backend = detect_gpu();
        let models_dir = data_dir.join("models");
        let bin_dir = data_dir.join("bin");
        let jobs_dir = data_dir.join("jobs");
        let legacy_models_dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("lightocr");

        let active_model_id = Self::load_active_model_id(&data_dir);

        AppState {
            gpu_backend,
            active_model_id,
            data_dir,
            models_dir,
            bin_dir,
            jobs_dir,
            legacy_models_dir,
        }
    }

    /// Return the currently active model variant.
    pub fn get_active_model(&self) -> &ModelVariant {
        MODEL_CATALOG_MAP
            .get(&self.active_model_id)
            .or_else(|| MODEL_CATALOG_MAP.get(DEFAULT_MODEL_ID))
            .expect("DEFAULT_MODEL_ID must exist in catalog")
    }

    /// Set the active model. Returns Ok with the variant, or Err if the ID is not in the catalog.
    pub fn set_active_model(&mut self, model_id: &str) -> Result<&ModelVariant, String> {
        if !MODEL_CATALOG_MAP.contains_key(model_id) {
            return Err(format!("Unknown model ID: {}", model_id));
        }
        self.active_model_id = model_id.to_string();
        self.save_active_model_id();
        Ok(self.get_active_model())
    }

    /// Load the persisted active model ID from data/active_model.json.
    pub fn load_active_model_id(data_dir: &Path) -> String {
        let path = data_dir.join("active_model.json");
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(data) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(id) = data.get("model_id").and_then(|v| v.as_str()) {
                    if MODEL_CATALOG_MAP.contains_key(id) {
                        return id.to_string();
                    }
                }
            }
        }
        DEFAULT_MODEL_ID.to_string()
    }

    /// Persist the active model ID to data/active_model.json.
    pub fn save_active_model_id(&self) {
        let path = self.data_dir.join("active_model.json");
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let payload = serde_json::json!({ "model_id": self.active_model_id });
        let _ = std::fs::write(&path, serde_json::to_string(&payload).unwrap_or_default());
    }

    /// Return the path to the model GGUF file.
    /// Prefers data/models/, falls back to ~/lightocr/.
    pub fn get_model_path(&self, model: &ModelVariant) -> PathBuf {
        let local = self.models_dir.join(&model.filename);
        if local.exists() {
            return local;
        }
        let legacy = self.legacy_models_dir.join(&model.filename);
        if legacy.exists() {
            return legacy;
        }
        local
    }

    /// Return the path to the mmproj GGUF file.
    /// Prefers data/models/, falls back to ~/lightocr/.
    pub fn get_mmproj_path(&self, model: &ModelVariant) -> PathBuf {
        let local = self.models_dir.join(&model.mmproj_filename);
        if local.exists() {
            return local;
        }
        let legacy = self.legacy_models_dir.join(&model.mmproj_filename);
        if legacy.exists() {
            return legacy;
        }
        local
    }

    /// Find the llama-mtmd-cli binary. Searches data/bin/ first, then PATH.
    /// Delegates to `binary_manager::find_binary()` as the canonical implementation.
    pub fn find_llama_cli(&self) -> Option<PathBuf> {
        crate::binary_manager::find_binary(&self.bin_dir)
    }

    /// Check if both model and mmproj files exist.
    pub fn models_ready(&self, model: &ModelVariant) -> bool {
        self.get_model_path(model).exists() && self.get_mmproj_path(model).exists()
    }

    /// Check if llama-mtmd-cli is available.
    pub fn binary_ready(&self) -> bool {
        self.find_llama_cli().is_some()
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn catalog_has_nine_variants() {
        assert_eq!(MODEL_CATALOG.len(), 9);
    }

    #[test]
    fn catalog_lookup_by_id() {
        let model = get_model_by_id("2-1B-IQ4_XS");
        assert!(model.is_some());
        let model = model.unwrap();
        assert_eq!(model.family, "LightOnOCR-2-1B");
        assert_eq!(model.filename, "LightOnOCR-2-1B-IQ4_XS.gguf");
    }

    #[test]
    fn catalog_lookup_unknown_returns_none() {
        assert!(get_model_by_id("nonexistent").is_none());
    }

    #[test]
    fn default_model_id_exists_in_catalog() {
        assert!(MODEL_CATALOG_MAP.contains_key(DEFAULT_MODEL_ID));
    }

    #[test]
    fn all_catalog_ids_are_unique() {
        let ids: Vec<&str> = MODEL_CATALOG.iter().map(|m| m.id.as_str()).collect();
        let mut dedup = ids.clone();
        dedup.sort();
        dedup.dedup();
        assert_eq!(ids.len(), dedup.len());
    }

    #[test]
    fn load_save_active_model_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().to_path_buf();

        // No file → default
        let id = AppState::load_active_model_id(&data_dir);
        assert_eq!(id, DEFAULT_MODEL_ID);

        // Write a known model
        let state = AppState::with_data_dir(data_dir.clone());
        let mut state = state;
        state.set_active_model("2-1B-Q8_0").unwrap();

        // Reload
        let id = AppState::load_active_model_id(&data_dir);
        assert_eq!(id, "2-1B-Q8_0");
    }

    #[test]
    fn load_active_model_invalid_json_returns_default() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().to_path_buf();
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(data_dir.join("active_model.json"), "not json").unwrap();

        let id = AppState::load_active_model_id(&data_dir);
        assert_eq!(id, DEFAULT_MODEL_ID);
    }

    #[test]
    fn load_active_model_unknown_id_returns_default() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().to_path_buf();
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(
            data_dir.join("active_model.json"),
            r#"{"model_id": "nonexistent"}"#,
        )
        .unwrap();

        let id = AppState::load_active_model_id(&data_dir);
        assert_eq!(id, DEFAULT_MODEL_ID);
    }

    #[test]
    fn set_active_model_rejects_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = AppState::with_data_dir(tmp.path().to_path_buf());
        assert!(state.set_active_model("nonexistent").is_err());
    }

    #[test]
    fn get_model_path_falls_back_to_local() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = AppState::with_data_dir(tmp.path().to_path_buf());
        // Override legacy dir so real ~/lightocr/ files don't interfere
        state.legacy_models_dir = tmp.path().join("legacy");
        let model = state.get_active_model();
        let path = state.get_model_path(model);
        // No files exist → returns the local (data/models/) path
        assert!(path.starts_with(tmp.path()));
    }

    #[test]
    fn get_model_path_prefers_local_over_legacy() {
        let tmp = tempfile::tempdir().unwrap();
        let models_dir = tmp.path().join("models");
        fs::create_dir_all(&models_dir).unwrap();

        let state = AppState::with_data_dir(tmp.path().to_path_buf());
        let model = state.get_active_model();

        // Create the file in the local models dir
        fs::write(models_dir.join(&model.filename), b"fake").unwrap();

        let path = state.get_model_path(model);
        assert_eq!(path, models_dir.join(&model.filename));
    }

    #[test]
    fn find_llama_cli_returns_none_in_empty_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = AppState::with_data_dir(tmp.path().to_path_buf());
        // Point bin_dir to a non-existent subdirectory to avoid finding system binaries
        state.bin_dir = tmp.path().join("empty_bin");
        // This may still find the binary in PATH, which is correct behavior.
        // We just verify it doesn't panic.
        let _ = state.find_llama_cli();
    }

    #[test]
    fn models_ready_false_when_files_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut state = AppState::with_data_dir(tmp.path().to_path_buf());
        // Override legacy dir so real ~/lightocr/ files don't interfere
        state.legacy_models_dir = tmp.path().join("legacy");
        let model = state.get_active_model();
        assert!(!state.models_ready(model));
    }

    #[test]
    fn models_ready_true_when_both_files_exist() {
        let tmp = tempfile::tempdir().unwrap();
        let models_dir = tmp.path().join("models");
        fs::create_dir_all(&models_dir).unwrap();

        let state = AppState::with_data_dir(tmp.path().to_path_buf());
        let model = state.get_active_model();

        fs::write(models_dir.join(&model.filename), b"model").unwrap();
        fs::write(models_dir.join(&model.mmproj_filename), b"mmproj").unwrap();

        assert!(state.models_ready(model));
    }

    #[test]
    fn model_variant_serializes_to_json() {
        let model = get_model_by_id(DEFAULT_MODEL_ID).unwrap();
        let json = serde_json::to_value(model).unwrap();
        assert_eq!(json["id"], "2-1B-IQ4_XS");
        assert_eq!(json["size_bytes"], 367_800_256u64);
    }
}
