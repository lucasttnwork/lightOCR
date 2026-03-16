export interface OcrJob {
  id: string;
  status: "pending" | "converting" | "processing" | "completed" | "failed";
  filename: string;
  pages: number;
  current_page: number;
  markdown?: string;
  error?: string;
  has_preview?: boolean;
  file_size?: number;
  dpi?: number;
  elapsed_ms?: number;
}

export interface ModelStatus {
  model_ready: boolean;
  mmproj_ready: boolean;
  binary_ready: boolean;
  model_size: number;
  mmproj_size: number;
  active_model_id: string;
}

export interface HealthStatus {
  status: string;
  gpu_backend: string;
  model_ready: boolean;
  mmproj_ready: boolean;
  binary_ready: boolean;
}

export interface OcrProgress {
  phase: string;
  page?: number;
  total_pages?: number;
  message?: string;
  text?: string;
  elapsed_ms?: number;
  // metadata fields
  gpu_backend?: string;
  model?: string;
  dpi?: number;
  filename?: string;
  file_size?: number;
}

export interface DownloadProgress {
  filename: string;
  downloaded: number;
  total: number;
  phase: string;
}

export interface JobMetadata {
  gpu_backend: string;
  model: string;
  dpi: number;
  filename: string;
  file_size: number;
}

export interface ModelVariantInfo {
  id: string;
  family: string;
  label: string;
  quant: string;
  filename: string;
  size_bytes: number;
  description: string;
  downloaded: boolean;
}

export interface ModelCatalog {
  active_model_id: string;
  models: ModelVariantInfo[];
}

export type AppState = "setup" | "upload" | "processing" | "result";
