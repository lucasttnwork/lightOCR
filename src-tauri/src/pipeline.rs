//! pipeline.rs — Orchestrator: convert → thumbnail → OCR loop → markdown.
//!
//! Uses tokio::spawn_blocking for CPU-bound work, tokio::sync::Semaphore for
//! single-job concurrency, and Tauri app.emit() for progress events.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader, RgbImage};
use serde::{Deserialize, Serialize};
use tauri::Emitter;
use tokio::sync::{Mutex, Semaphore};

use crate::config::{AppState, DEFAULT_DPI, THUMB_WIDTH};
use crate::converter;
use crate::gpu::ngl_for_backend;
use crate::markdown_builder;
use crate::ocr_engine;

// ── Single-job concurrency guard ─────────────────────────────────────────────

static SEMAPHORE: Semaphore = Semaphore::const_new(1);

// ── Phase enum ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Metadata,
    Converting,
    Thumbnail,
    Ocr,
    OcrStream,
    OcrPageDone,
    Building,
    Completed,
    Failed,
}

// ── OcrEvent — emitted to frontend via Tauri events ─────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrEvent {
    pub phase: Phase,
    #[serde(default)]
    pub page: usize,
    #[serde(default)]
    pub total_pages: usize,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub elapsed_ms: u64,
    #[serde(default)]
    pub gpu_backend: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub dpi: u32,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub file_size: u64,
}

impl OcrEvent {
    fn new(phase: Phase) -> Self {
        Self {
            phase,
            page: 0,
            total_pages: 0,
            message: String::new(),
            text: String::new(),
            elapsed_ms: 0,
            gpu_backend: String::new(),
            model: String::new(),
            dpi: 0,
            filename: String::new(),
            file_size: 0,
        }
    }
}

// ── OcrJob — in-memory job state ─────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrJob {
    pub id: String,
    pub status: String,
    pub filename: String,
    pub pages: usize,
    pub current_page: usize,
    pub markdown: String,
    pub output_dir: PathBuf,
    pub combined_path: Option<PathBuf>,
    pub error: String,
    pub file_size: u64,
    pub dpi: u32,
    #[serde(skip)]
    pub start_time: Option<Instant>,
    pub elapsed_ms: u64,
}

impl OcrJob {
    pub fn new(id: String, filename: String, output_dir: PathBuf) -> Self {
        Self {
            id,
            status: "pending".into(),
            filename,
            pages: 0,
            current_page: 0,
            markdown: String::new(),
            output_dir,
            combined_path: None,
            error: String::new(),
            file_size: 0,
            dpi: DEFAULT_DPI,
            start_time: None,
            elapsed_ms: 0,
        }
    }

    pub fn has_preview(&self) -> bool {
        self.combined_path
            .as_ref()
            .map(|p| p.exists())
            .unwrap_or(false)
    }
}

// ── JobStore ─────────────────────────────────────────────────────────────────

/// Thread-safe job store: job_id → OcrJob.
pub type JobStore = Arc<Mutex<HashMap<String, OcrJob>>>;

/// Create a new empty JobStore.
pub fn new_job_store() -> JobStore {
    Arc::new(Mutex::new(HashMap::new()))
}

// ── Thumbnail builder ────────────────────────────────────────────────────────

/// Stack all page images vertically into a single thumbnail PNG.
fn build_combined(image_paths: &[PathBuf], out_path: &Path, thumb_w: u32) -> Result<(), String> {
    const GAP: u32 = 8;

    if image_paths.is_empty() {
        return Err("No images to combine".into());
    }

    let imgs: Vec<DynamicImage> = image_paths
        .iter()
        .map(|p| {
            ImageReader::open(p)
                .map_err(|e| e.to_string())?
                .with_guessed_format()
                .map_err(|e| e.to_string())?
                .decode()
                .map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;

    let max_w = imgs.iter().map(|img| img.width()).max().unwrap_or(1);
    let scale = thumb_w as f64 / max_w as f64;

    let resized: Vec<DynamicImage> = imgs
        .into_iter()
        .map(|img| {
            let (_w, h) = img.dimensions();
            let new_h = (h as f64 * scale).round() as u32;
            img.resize_exact(thumb_w, new_h, image::imageops::FilterType::Lanczos3)
        })
        .collect();

    let total_h: u32 = resized.iter().map(|r| r.height()).sum::<u32>()
        + GAP * (resized.len() as u32).saturating_sub(1);

    let mut canvas = RgbImage::from_pixel(thumb_w, total_h, image::Rgb([240, 240, 240]));

    let mut y: u32 = 0;
    for r in &resized {
        let rgb = r.to_rgb8();
        for (px, py, pixel) in rgb.enumerate_pixels() {
            if px < thumb_w && (y + py) < total_h {
                canvas.put_pixel(px, y + py, *pixel);
            }
        }
        y += r.height() + GAP;
    }

    DynamicImage::ImageRgb8(canvas)
        .save_with_format(out_path, ImageFormat::Png)
        .map_err(|e| e.to_string())?;

    Ok(())
}

// ── Elapsed helper ───────────────────────────────────────────────────────────

fn elapsed_ms(start: &Instant) -> u64 {
    start.elapsed().as_millis() as u64
}

// ── Process file — main pipeline ─────────────────────────────────────────────

/// Full OCR pipeline: convert → thumbnail → OCR → markdown.
///
/// Progress events are emitted to the frontend via `app.emit("ocr-progress", ...)`.
/// The pipeline acquires the global semaphore to ensure only one job runs at a time.
pub async fn process_file(
    job_store: JobStore,
    job_id: String,
    file_path: PathBuf,
    output_dir: PathBuf,
    dpi: u32,
    force_cpu: bool,
    app: tauri::AppHandle,
    state: Arc<Mutex<AppState>>,
) {
    let start = Instant::now();

    let file_size = std::fs::metadata(&file_path)
        .map(|m| m.len())
        .unwrap_or(0);

    // Read state we need before the semaphore
    let (gpu_backend_str, model_filename, cli_path, model_path, mmproj_path, ngl) = {
        let s = state.lock().await;
        let model = s.get_active_model();
        let gpu = s.gpu_backend;
        (
            gpu.as_str().to_string(),
            model.filename.clone(),
            s.find_llama_cli(),
            s.get_model_path(model),
            s.get_mmproj_path(model),
            ngl_for_backend(gpu, force_cpu),
        )
    };

    // Update job state
    {
        let mut store = job_store.lock().await;
        if let Some(job) = store.get_mut(&job_id) {
            job.dpi = dpi;
            job.file_size = file_size;
            job.status = "processing".into();
            job.start_time = Some(start);
        }
    }

    let _permit = match SEMAPHORE.acquire().await {
        Ok(p) => p,
        Err(_) => return,
    };

    let source_name = file_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    // Emit metadata
    let _ = app.emit("ocr-progress", &OcrEvent {
        phase: Phase::Metadata,
        gpu_backend: gpu_backend_str,
        model: model_filename.clone(),
        dpi,
        filename: source_name.clone(),
        file_size,
        ..OcrEvent::new(Phase::Metadata)
    });

    // ── Phase 1: Convert to images ───────────────────────────────────────
    let _ = app.emit("ocr-progress", &OcrEvent {
        elapsed_ms: elapsed_ms(&start),
        ..OcrEvent::new(Phase::Converting)
    });

    let pages_dir = output_dir.join("pages");
    let fp = file_path.clone();
    let pd = pages_dir.clone();
    let image_paths = match tokio::task::spawn_blocking(move || {
        converter::convert_to_images(&fp, &pd, dpi)
    })
    .await
    {
        Ok(Ok(paths)) => paths,
        Ok(Err(e)) => {
            fail_job(&job_store, &job_id, &app, &start, &e.to_string()).await;
            return;
        }
        Err(e) => {
            fail_job(&job_store, &job_id, &app, &start, &e.to_string()).await;
            return;
        }
    };

    let total_pages = image_paths.len();
    {
        let mut store = job_store.lock().await;
        if let Some(job) = store.get_mut(&job_id) {
            job.pages = total_pages;
        }
    }

    // ── Phase 2: Generate combined thumbnail ─────────────────────────────
    let _ = app.emit("ocr-progress", &OcrEvent {
        total_pages,
        elapsed_ms: elapsed_ms(&start),
        ..OcrEvent::new(Phase::Thumbnail)
    });

    let combined_path = pages_dir.join("combined.png");
    {
        let paths_clone = image_paths.clone();
        let cp = combined_path.clone();
        let tw = THUMB_WIDTH;
        let thumb_result = tokio::task::spawn_blocking(move || {
            build_combined(&paths_clone, &cp, tw)
        })
        .await;

        if let Ok(Ok(())) = thumb_result {
            let mut store = job_store.lock().await;
            if let Some(job) = store.get_mut(&job_id) {
                job.combined_path = Some(combined_path);
            }
        }
        // Thumbnail failure is non-critical.
    }

    // ── Phase 3: OCR each page with streaming ────────────────────────────
    let cli_path = match cli_path {
        Some(p) => p,
        None => {
            fail_job(&job_store, &job_id, &app, &start, "llama-mtmd-cli not found").await;
            return;
        }
    };

    let active_proc: Arc<Mutex<Option<tokio::process::Child>>> = Arc::new(Mutex::new(None));
    let mut sections: Vec<String> = Vec::with_capacity(total_pages);

    for (i, img_path) in image_paths.iter().enumerate() {
        let page_num = i + 1;

        {
            let mut store = job_store.lock().await;
            if let Some(job) = store.get_mut(&job_id) {
                job.current_page = page_num;
            }
        }

        let _ = app.emit("ocr-progress", &OcrEvent {
            page: page_num,
            total_pages,
            elapsed_ms: elapsed_ms(&start),
            ..OcrEvent::new(Phase::Ocr)
        });

        let (chunk_tx, mut chunk_rx) = tokio::sync::mpsc::channel::<String>(64);

        // Forward OCR stream chunks as events
        let app_stream = app.clone();
        let start_copy = start;
        let stream_handle = tokio::spawn(async move {
            while let Some(chunk) = chunk_rx.recv().await {
                let _ = app_stream.emit("ocr-progress", &OcrEvent {
                    page: page_num,
                    total_pages,
                    text: chunk,
                    elapsed_ms: elapsed_ms(&start_copy),
                    ..OcrEvent::new(Phase::OcrStream)
                });
            }
        });

        let result = ocr_engine::run_ocr_streaming(
            &cli_path,
            &model_path,
            &mmproj_path,
            img_path,
            ngl,
            chunk_tx,
            active_proc.clone(),
        )
        .await;

        let _ = stream_handle.await;

        match result {
            Ok(text) => {
                sections.push(markdown_builder::build_page_section(page_num, &text));
                let _ = app.emit("ocr-progress", &OcrEvent {
                    page: page_num,
                    total_pages,
                    text,
                    elapsed_ms: elapsed_ms(&start),
                    ..OcrEvent::new(Phase::OcrPageDone)
                });
            }
            Err(e) => {
                let err_msg = e.to_string();
                sections.push(markdown_builder::build_page_error_section(page_num, &err_msg));
                let _ = app.emit("ocr-progress", &OcrEvent {
                    page: page_num,
                    total_pages,
                    message: format!("Error: {}", err_msg),
                    elapsed_ms: elapsed_ms(&start),
                    ..OcrEvent::new(Phase::OcrPageDone)
                });
            }
        }
    }

    // ── Phase 4: Build markdown ──────────────────────────────────────────
    let _ = app.emit("ocr-progress", &OcrEvent {
        page: total_pages,
        total_pages,
        elapsed_ms: elapsed_ms(&start),
        ..OcrEvent::new(Phase::Building)
    });

    let model_label = model_filename.replace(".gguf", "");
    let md_content =
        markdown_builder::build_markdown(&source_name, total_pages, &sections, &model_label);

    let md_path = output_dir.join(format!(
        "{}.md",
        file_path.file_stem().unwrap_or_default().to_string_lossy()
    ));
    let _ = markdown_builder::write_markdown(
        &md_path,
        &source_name,
        total_pages,
        &sections,
        &model_label,
    );

    // ── Complete ─────────────────────────────────────────────────────────
    let final_elapsed = elapsed_ms(&start);
    {
        let mut store = job_store.lock().await;
        if let Some(job) = store.get_mut(&job_id) {
            job.markdown = md_content;
            job.status = "completed".into();
            job.elapsed_ms = final_elapsed;
        }
    }

    let _ = app.emit("ocr-progress", &OcrEvent {
        page: total_pages,
        total_pages,
        elapsed_ms: final_elapsed,
        ..OcrEvent::new(Phase::Completed)
    });
}

/// Mark job as failed and emit the failure event.
async fn fail_job(
    job_store: &JobStore,
    job_id: &str,
    app: &tauri::AppHandle,
    start: &Instant,
    error: &str,
) {
    let el = elapsed_ms(start);
    {
        let mut store = job_store.lock().await;
        if let Some(job) = store.get_mut(job_id) {
            job.status = "failed".into();
            job.error = error.to_string();
            job.elapsed_ms = el;
        }
    }
    let _ = app.emit("ocr-progress", &OcrEvent {
        message: error.to_string(),
        elapsed_ms: el,
        ..OcrEvent::new(Phase::Failed)
    });
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_event_new_defaults() {
        let evt = OcrEvent::new(Phase::Converting);
        assert_eq!(evt.phase, Phase::Converting);
        assert_eq!(evt.elapsed_ms, 0);
        assert_eq!(evt.page, 0);
        assert_eq!(evt.total_pages, 0);
        assert!(evt.text.is_empty());
        assert!(evt.message.is_empty());
    }

    #[test]
    fn ocr_job_new_defaults() {
        let job = OcrJob::new("j1".into(), "test.pdf".into(), PathBuf::from("/tmp/out"));
        assert_eq!(job.id, "j1");
        assert_eq!(job.status, "pending");
        assert_eq!(job.pages, 0);
        assert_eq!(job.dpi, DEFAULT_DPI);
        assert!(!job.has_preview());
    }

    #[test]
    fn ocr_job_has_preview_false_when_none() {
        let job = OcrJob::new("j2".into(), "f.pdf".into(), PathBuf::from("/tmp"));
        assert!(!job.has_preview());
    }

    #[test]
    fn ocr_job_has_preview_false_when_path_missing() {
        let mut job = OcrJob::new("j3".into(), "f.pdf".into(), PathBuf::from("/tmp"));
        job.combined_path = Some(PathBuf::from("/nonexistent/combined.png"));
        assert!(!job.has_preview());
    }

    #[test]
    fn job_store_insert_and_get() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async {
            let store = new_job_store();
            let job = OcrJob::new("test-1".into(), "doc.pdf".into(), PathBuf::from("/tmp"));
            {
                let mut s = store.lock().await;
                s.insert(job.id.clone(), job);
            }
            let s = store.lock().await;
            assert!(s.get("test-1").is_some());
            assert!(s.get("nonexistent").is_none());
        });
    }

    #[test]
    fn job_store_get_mut_updates_job() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async {
            let store = new_job_store();
            {
                let mut s = store.lock().await;
                s.insert(
                    "test-2".into(),
                    OcrJob::new("test-2".into(), "doc.pdf".into(), PathBuf::from("/tmp")),
                );
            }
            {
                let mut s = store.lock().await;
                if let Some(job) = s.get_mut("test-2") {
                    job.status = "processing".into();
                    job.pages = 5;
                }
            }
            let s = store.lock().await;
            let job = s.get("test-2").unwrap();
            assert_eq!(job.status, "processing");
            assert_eq!(job.pages, 5);
        });
    }

    #[test]
    fn phase_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&Phase::OcrStream).unwrap(),
            "\"ocr_stream\""
        );
        assert_eq!(
            serde_json::to_string(&Phase::OcrPageDone).unwrap(),
            "\"ocr_page_done\""
        );
        assert_eq!(
            serde_json::to_string(&Phase::Metadata).unwrap(),
            "\"metadata\""
        );
        assert_eq!(
            serde_json::to_string(&Phase::Completed).unwrap(),
            "\"completed\""
        );
        assert_eq!(
            serde_json::to_string(&Phase::Failed).unwrap(),
            "\"failed\""
        );
    }

    #[test]
    fn ocr_event_serializes_correctly() {
        let evt = OcrEvent {
            page: 2,
            total_pages: 5,
            elapsed_ms: 1234,
            ..OcrEvent::new(Phase::Ocr)
        };
        let json = serde_json::to_value(&evt).unwrap();
        assert_eq!(json["phase"], "ocr");
        assert_eq!(json["page"], 2);
        assert_eq!(json["total_pages"], 5);
        assert_eq!(json["elapsed_ms"], 1234);
    }

    #[test]
    fn build_combined_empty_input_returns_error() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("combined.png");
        let result = build_combined(&[], &out, 800);
        assert!(result.is_err());
    }

    #[test]
    fn build_combined_with_real_images() {
        let tmp = tempfile::tempdir().unwrap();

        let img1_path = tmp.path().join("page_001.png");
        let img2_path = tmp.path().join("page_002.png");
        let img1 = image::RgbImage::from_pixel(200, 100, image::Rgb([255, 0, 0]));
        let img2 = image::RgbImage::from_pixel(200, 150, image::Rgb([0, 0, 255]));
        img1.save(&img1_path).unwrap();
        img2.save(&img2_path).unwrap();

        let out = tmp.path().join("combined.png");
        build_combined(&[img1_path, img2_path], &out, 400).unwrap();

        assert!(out.exists());
        let combined = ImageReader::open(&out)
            .unwrap()
            .with_guessed_format()
            .unwrap()
            .decode()
            .unwrap();
        assert_eq!(combined.width(), 400);
        // scale = 400/200 = 2.0 → heights: 200 + 300 + 8 gap = 508
        assert_eq!(combined.height(), 508);
    }

    #[test]
    fn ocr_job_serializes_to_json() {
        let job = OcrJob::new("j1".into(), "test.pdf".into(), PathBuf::from("/tmp/out"));
        let json = serde_json::to_value(&job).unwrap();
        assert_eq!(json["id"], "j1");
        assert_eq!(json["status"], "pending");
        assert_eq!(json["dpi"], DEFAULT_DPI);
        // start_time is skipped in serialization
        assert!(json.get("start_time").is_none());
    }
}
