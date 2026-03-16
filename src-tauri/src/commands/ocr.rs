use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tokio::sync::Mutex;

use crate::config::{AppState, DEFAULT_DPI};
use crate::docx_builder;
use crate::pipeline::{self, JobStore, OcrJob};

// ── Response type ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct OcrJobResponse {
    pub id: String,
    pub status: String,
    pub filename: String,
    pub pages: usize,
    pub current_page: usize,
    pub markdown: String,
    pub error: String,
    pub has_preview: bool,
    pub file_size: u64,
    pub dpi: u32,
    pub elapsed_ms: u64,
}

impl From<&OcrJob> for OcrJobResponse {
    fn from(job: &OcrJob) -> Self {
        Self {
            id: job.id.clone(),
            status: job.status.clone(),
            filename: job.filename.clone(),
            pages: job.pages,
            current_page: job.current_page,
            markdown: job.markdown.clone(),
            error: job.error.clone(),
            has_preview: job.has_preview(),
            file_size: job.file_size,
            dpi: job.dpi,
            elapsed_ms: job.elapsed_ms,
        }
    }
}

// ── Commands ────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn start_ocr(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
    job_store: tauri::State<'_, JobStore>,
    file_path: String,
    dpi: Option<u32>,
    force_cpu: Option<bool>,
) -> Result<OcrJobResponse, String> {
    let dpi = dpi.unwrap_or(DEFAULT_DPI);
    let force_cpu = force_cpu.unwrap_or(false);

    let file_path = PathBuf::from(&file_path);
    if !file_path.exists() {
        return Err(format!("File not found: {}", file_path.display()));
    }

    let filename = file_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".into());

    // Generate a short job ID.
    let job_id: String = uuid::Uuid::new_v4().to_string().replace('-', "")[..12].to_string();

    // Create job directory.
    let jobs_dir = {
        let s = state.lock().await;
        s.jobs_dir.clone()
    };
    let job_dir = jobs_dir.join(&job_id);
    std::fs::create_dir_all(&job_dir).map_err(|e| format!("Failed to create job dir: {}", e))?;

    // Copy the uploaded file into the job directory.
    let dest_path = job_dir.join(&filename);
    std::fs::copy(&file_path, &dest_path)
        .map_err(|e| format!("Failed to copy file: {}", e))?;

    // Get file size.
    let file_size = dest_path.metadata().map(|m| m.len()).unwrap_or(0);

    // Create job and register it.
    let mut job = OcrJob::new(job_id.clone(), filename, job_dir.clone());
    job.dpi = dpi;
    job.file_size = file_size;

    let response = OcrJobResponse::from(&job);

    {
        let mut store = job_store.lock().await;
        store.insert(job_id.clone(), job);
    }

    // Spawn background processing.
    let store_clone = job_store.inner().clone();
    let state_clone = state.inner().clone();
    tokio::spawn(pipeline::process_file(
        store_clone,
        job_id,
        dest_path,
        job_dir,
        dpi,
        force_cpu,
        app,
        state_clone,
    ));

    Ok(response)
}

#[tauri::command]
pub async fn get_ocr_status(
    job_store: tauri::State<'_, JobStore>,
    job_id: String,
) -> Result<OcrJobResponse, String> {
    let store = job_store.lock().await;
    let job = store
        .get(&job_id)
        .ok_or_else(|| format!("Job {} not found", job_id))?;
    Ok(OcrJobResponse::from(job))
}

#[tauri::command]
pub async fn download_markdown(
    job_store: tauri::State<'_, JobStore>,
    job_id: String,
) -> Result<String, String> {
    let store = job_store.lock().await;
    let job = store
        .get(&job_id)
        .ok_or_else(|| format!("Job {} not found", job_id))?;

    if job.status != "completed" {
        return Err(format!("Job not completed (status: {})", job.status));
    }

    // Return the in-memory markdown content if available.
    if !job.markdown.is_empty() {
        return Ok(job.markdown.clone());
    }

    // Fall back to reading the .md file from disk.
    let md_files: Vec<_> = std::fs::read_dir(&job.output_dir)
        .map_err(|e| format!("Failed to read output dir: {}", e))?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .map(|ext| ext == "md")
                .unwrap_or(false)
        })
        .collect();

    let md_path = md_files
        .first()
        .ok_or_else(|| "Markdown file not found".to_string())?
        .path();

    std::fs::read_to_string(&md_path).map_err(|e| format!("Failed to read markdown: {}", e))
}

#[tauri::command]
pub async fn download_docx(
    job_store: tauri::State<'_, JobStore>,
    job_id: String,
) -> Result<String, String> {
    let store = job_store.lock().await;
    let job = store
        .get(&job_id)
        .ok_or_else(|| format!("Job {} not found", job_id))?;

    if job.status != "completed" {
        return Err(format!("Job not completed (status: {})", job.status));
    }

    // Get markdown content.
    let md_content = if !job.markdown.is_empty() {
        job.markdown.clone()
    } else {
        // Read from disk.
        let md_files: Vec<_> = std::fs::read_dir(&job.output_dir)
            .map_err(|e| format!("Failed to read output dir: {}", e))?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|ext| ext == "md")
                    .unwrap_or(false)
            })
            .collect();

        let md_path = md_files
            .first()
            .ok_or_else(|| "Markdown file not found".to_string())?
            .path();

        std::fs::read_to_string(&md_path)
            .map_err(|e| format!("Failed to read markdown: {}", e))?
    };

    // Strip frontmatter before conversion.
    let clean_md = docx_builder::strip_frontmatter(&md_content);

    // Build DOCX filename from the job filename.
    let stem = PathBuf::from(&job.filename)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let docx_path = job.output_dir.join(format!("{}.docx", stem));

    docx_builder::markdown_to_docx(clean_md, &docx_path)
        .map_err(|e| format!("DOCX generation failed: {}", e))?;

    Ok(docx_path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn get_preview_path(
    job_store: tauri::State<'_, JobStore>,
    job_id: String,
) -> Result<String, String> {
    let store = job_store.lock().await;
    let job = store
        .get(&job_id)
        .ok_or_else(|| format!("Job {} not found", job_id))?;

    // Check for combined.png in the output directory.
    let combined = job.output_dir.join("pages").join("combined.png");
    if combined.exists() {
        return Ok(combined.to_string_lossy().to_string());
    }

    // Check the stored combined_path.
    if let Some(ref path) = job.combined_path {
        if path.exists() {
            return Ok(path.to_string_lossy().to_string());
        }
    }

    Err("Preview not available".into())
}
