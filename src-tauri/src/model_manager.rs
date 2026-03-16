//! model_manager.rs — Download GGUF models from Hugging Face Hub.
//!
//! Supports downloading any model variant from the catalog.
//! Uses streaming HTTP for real-time progress reporting.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

pub use crate::config::ModelVariant;

pub const CHUNK_SIZE: usize = 8 * 1024 * 1024; // 8 MB

// ── Types ────────────────────────────────────────────────────────────────────

/// Progress event emitted during file downloads.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub filename: String,
    pub downloaded: u64,
    pub total: u64,
    pub phase: String,
}

/// Status of a model variant's files on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDownloadStatus {
    pub model_ready: bool,
    pub mmproj_ready: bool,
    pub model_size: u64,
    pub mmproj_size: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Model not found in catalog: {0}")]
    NotFound(String),
}

// ── Public API ───────────────────────────────────────────────────────────────

/// Build the HuggingFace download URL for a file in a repository.
pub fn hf_url(repo_id: &str, filename: &str) -> String {
    format!(
        "https://huggingface.co/{}/resolve/main/{}",
        repo_id, filename
    )
}

/// Download a single file from HuggingFace with streaming progress.
///
/// Writes to a `.part` temporary file first, then renames atomically.
/// Skips download if the destination file already exists.
pub async fn download_file(
    repo_id: &str,
    filename: &str,
    target_dir: &Path,
    progress_tx: Option<&tokio::sync::mpsc::Sender<DownloadProgress>>,
) -> Result<PathBuf, DownloadError> {
    tokio::fs::create_dir_all(target_dir).await?;

    let dest = target_dir.join(filename);
    if dest.exists() {
        return Ok(dest);
    }

    let url = hf_url(repo_id, filename);
    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .timeout(std::time::Duration::from_secs(300))
        .send()
        .await?
        .error_for_status()?;

    let total = resp.content_length().unwrap_or(0);
    let mut downloaded: u64 = 0;

    let tmp = PathBuf::from(format!("{}.part", dest.display()));

    let mut file = tokio::fs::File::create(&tmp).await?;
    let mut stream = resp.bytes_stream();

    let result: Result<(), DownloadError> = async {
        while let Some(chunk_result) = stream.next().await {
            let chunk = chunk_result?;
            file.write_all(&chunk).await?;
            downloaded += chunk.len() as u64;

            if let Some(tx) = &progress_tx {
                let _ = tx
                    .send(DownloadProgress {
                        filename: filename.to_string(),
                        downloaded,
                        total,
                        phase: "downloading".to_string(),
                    })
                    .await;
            }
        }
        file.flush().await?;
        Ok(())
    }
    .await;

    if let Err(e) = result {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(e);
    }

    tokio::fs::rename(&tmp, &dest).await?;
    Ok(dest)
}

/// Download both model and mmproj files for a specific variant.
///
/// Checks `legacy_dir` (e.g. `~/lightocr/`) before downloading.
/// Returns a map of filename -> resolved path.
pub async fn download_model_variant(
    model: &ModelVariant,
    models_dir: &Path,
    legacy_dir: &Path,
    progress_tx: Option<&tokio::sync::mpsc::Sender<DownloadProgress>>,
) -> Result<HashMap<String, PathBuf>, DownloadError> {
    let mut results: HashMap<String, PathBuf> = HashMap::new();

    // ── Main model ───────────────────────────────────────────────────────
    let model_path = models_dir.join(&model.filename);
    if model_path.exists() {
        results.insert(model.filename.clone(), model_path);
    } else {
        let legacy = legacy_dir.join(&model.filename);
        if legacy.exists() {
            results.insert(model.filename.clone(), legacy);
        } else {
            let path =
                download_file(&model.repo_id, &model.filename, models_dir, progress_tx).await?;
            results.insert(model.filename.clone(), path);
        }
    }

    // ── mmproj ───────────────────────────────────────────────────────────
    let mmproj_path = models_dir.join(&model.mmproj_filename);
    if mmproj_path.exists() {
        results.insert(model.mmproj_filename.clone(), mmproj_path);
    } else {
        let legacy = legacy_dir.join(&model.mmproj_filename);
        if legacy.exists() {
            results.insert(model.mmproj_filename.clone(), legacy);
        } else {
            let path = download_file(
                &model.repo_id,
                &model.mmproj_filename,
                models_dir,
                progress_tx,
            )
            .await?;
            results.insert(model.mmproj_filename.clone(), path);
        }
    }

    Ok(results)
}

/// Check whether model files are present on disk.
///
/// Checks `models_dir` first, then `legacy_dir` for each file.
pub fn get_model_download_status(
    model: &ModelVariant,
    models_dir: &Path,
    legacy_dir: &Path,
) -> ModelDownloadStatus {
    let model_path = resolve_path(models_dir, legacy_dir, &model.filename);
    let mmproj_path = resolve_path(models_dir, legacy_dir, &model.mmproj_filename);

    let model_ready = model_path.exists();
    let mmproj_ready = mmproj_path.exists();

    ModelDownloadStatus {
        model_ready,
        mmproj_ready,
        model_size: if model_ready {
            std::fs::metadata(&model_path)
                .map(|m| m.len())
                .unwrap_or(0)
        } else {
            0
        },
        mmproj_size: if mmproj_ready {
            std::fs::metadata(&mmproj_path)
                .map(|m| m.len())
                .unwrap_or(0)
        } else {
            0
        },
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

/// Resolve a filename: prefer `primary_dir`, fall back to `fallback_dir`.
/// Returns the primary path if neither exists.
fn resolve_path(primary_dir: &Path, fallback_dir: &Path, filename: &str) -> PathBuf {
    let primary = primary_dir.join(filename);
    if primary.exists() {
        return primary;
    }
    let fallback = fallback_dir.join(filename);
    if fallback.exists() {
        return fallback;
    }
    primary
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn test_variant() -> ModelVariant {
        ModelVariant {
            id: "test".to_string(),
            family: "test".to_string(),
            label: "test".to_string(),
            quant: "Q4".to_string(),
            filename: "model.gguf".to_string(),
            repo_id: "repo/test".to_string(),
            mmproj_filename: "mmproj.gguf".to_string(),
            size_bytes: 100,
            description: "test".to_string(),
        }
    }

    #[test]
    fn hf_url_constructs_correct_url() {
        let url = hf_url("noctrex/LightOnOCR-2-1B-GGUF", "LightOnOCR-2-1B-IQ4_XS.gguf");
        assert_eq!(
            url,
            "https://huggingface.co/noctrex/LightOnOCR-2-1B-GGUF/resolve/main/LightOnOCR-2-1B-IQ4_XS.gguf"
        );
    }

    #[test]
    fn download_progress_serializes() {
        let p = DownloadProgress {
            filename: "model.gguf".to_string(),
            downloaded: 1024,
            total: 4096,
            phase: "downloading".to_string(),
        };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"filename\":\"model.gguf\""));
        assert!(json.contains("\"downloaded\":1024"));
        assert!(json.contains("\"total\":4096"));
        assert!(json.contains("\"phase\":\"downloading\""));
    }

    #[test]
    fn model_download_status_serializes() {
        let s = ModelDownloadStatus {
            model_ready: true,
            mmproj_ready: false,
            model_size: 368_000_000,
            mmproj_size: 0,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"model_ready\":true"));
        assert!(json.contains("\"mmproj_ready\":false"));
    }

    #[test]
    fn resolve_path_prefers_primary_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let models = tmp.path().join("models");
        let legacy = tmp.path().join("legacy");

        std::fs::create_dir_all(&models).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();

        let fname = "test_model.gguf";
        std::fs::write(models.join(fname), b"models").unwrap();
        std::fs::write(legacy.join(fname), b"legacy").unwrap();

        let resolved = resolve_path(&models, &legacy, fname);
        assert_eq!(resolved, models.join(fname));
    }

    #[test]
    fn resolve_path_falls_back_to_legacy() {
        let tmp = tempfile::tempdir().unwrap();
        let models = tmp.path().join("models");
        let legacy = tmp.path().join("legacy");

        std::fs::create_dir_all(&models).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();

        let fname = "legacy_only.gguf";
        std::fs::write(legacy.join(fname), b"data").unwrap();

        let resolved = resolve_path(&models, &legacy, fname);
        assert_eq!(resolved, legacy.join(fname));
    }

    #[test]
    fn resolve_path_returns_primary_when_neither_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let models = tmp.path().join("models");
        let legacy = tmp.path().join("legacy");
        let resolved = resolve_path(&models, &legacy, "missing.gguf");
        assert_eq!(resolved, models.join("missing.gguf"));
    }

    #[test]
    fn get_model_download_status_reports_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let models = tmp.path().join("models");
        let legacy = tmp.path().join("legacy");
        let variant = test_variant();
        let status = get_model_download_status(&variant, &models, &legacy);
        assert!(!status.model_ready);
        assert!(!status.mmproj_ready);
        assert_eq!(status.model_size, 0);
        assert_eq!(status.mmproj_size, 0);
    }

    #[test]
    fn get_model_download_status_detects_existing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let models = tmp.path().join("models");
        let legacy = tmp.path().join("legacy");

        std::fs::create_dir_all(&models).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();

        let model_data = vec![0u8; 1024];
        let mmproj_data = vec![0u8; 2048];
        std::fs::write(models.join("model.gguf"), &model_data).unwrap();
        std::fs::write(models.join("mmproj.gguf"), &mmproj_data).unwrap();

        let variant = test_variant();
        let status = get_model_download_status(&variant, &models, &legacy);
        assert!(status.model_ready);
        assert!(status.mmproj_ready);
        assert_eq!(status.model_size, 1024);
        assert_eq!(status.mmproj_size, 2048);
    }

    #[tokio::test]
    async fn download_file_skips_existing() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("existing.gguf"), b"already here").unwrap();

        let result = download_file("repo/id", "existing.gguf", tmp.path(), None).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), tmp.path().join("existing.gguf"));
    }

    #[test]
    fn part_file_path_is_correct() {
        let dest = PathBuf::from("/data/models/model.gguf");
        let tmp = PathBuf::from(format!("{}.part", dest.display()));
        assert_eq!(tmp, PathBuf::from("/data/models/model.gguf.part"));
    }
}
