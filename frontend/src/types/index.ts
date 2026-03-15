export interface OcrJob {
  id: string;
  status: "pending" | "converting" | "processing" | "completed" | "failed";
  filename: string;
  pages: number;
  current_page: number;
  markdown?: string;
  error?: string;
  has_preview?: boolean;
}

export interface ModelStatus {
  model_ready: boolean;
  mmproj_ready: boolean;
  binary_ready: boolean;
  model_size: number;
  mmproj_size: number;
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
}

export interface DownloadProgress {
  filename: string;
  downloaded: number;
  total: number;
  phase: string;
}

export type AppState = "setup" | "upload" | "processing" | "result";
