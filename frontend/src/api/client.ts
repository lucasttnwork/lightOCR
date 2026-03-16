import { invoke } from "@tauri-apps/api/core";
import type { HealthStatus, ModelStatus, ModelCatalog, OcrJob } from "../types";

export function fetchHealth(): Promise<HealthStatus> {
  return invoke("get_health");
}

export function fetchModelStatus(): Promise<ModelStatus> {
  return invoke("get_model_status");
}

export function fetchModelCatalog(): Promise<ModelCatalog> {
  return invoke("get_model_catalog");
}

export function selectModel(
  modelId: string,
): Promise<{ status: string; model_id: string }> {
  return invoke("select_model", { modelId });
}

export function downloadModel(
  modelId: string,
): Promise<{ status: string; model_id: string }> {
  return invoke("download_model", { modelId });
}

export function deleteModel(
  modelId: string,
): Promise<{ status: string; model_id: string }> {
  return invoke("delete_model", { modelId });
}

export function startOcr(
  filePath: string,
  dpi?: number,
  forceCpu?: boolean,
): Promise<OcrJob> {
  return invoke("start_ocr", {
    filePath,
    dpi: dpi ?? 200,
    forceCpu: forceCpu ?? false,
  });
}

export function fetchJob(jobId: string): Promise<OcrJob> {
  return invoke("get_ocr_status", { jobId });
}

export function downloadMarkdown(jobId: string): Promise<string> {
  return invoke("download_markdown", { jobId });
}

export function downloadDocx(jobId: string): Promise<string> {
  return invoke("download_docx", { jobId });
}

export function getPreviewPath(jobId: string): Promise<string> {
  return invoke("get_preview_path", { jobId });
}
