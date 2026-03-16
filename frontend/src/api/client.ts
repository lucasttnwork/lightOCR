import type { HealthStatus, ModelStatus, ModelCatalog, OcrJob } from "../types";

const BASE = "/api";

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, init);
  if (!res.ok) {
    const text = await res.text().catch(() => "Erro desconhecido");
    throw new Error(`${res.status}: ${text}`);
  }
  return res.json();
}

export function fetchHealth(): Promise<HealthStatus> {
  return request("/health");
}

export function fetchModelStatus(): Promise<ModelStatus> {
  return request("/models/status");
}

export function fetchModelCatalog(): Promise<ModelCatalog> {
  return request("/models/catalog");
}

export function startModelDownload(): Promise<{ status: string }> {
  return request("/models/download", { method: "POST" });
}

export function selectModel(
  modelId: string,
): Promise<{ status: string; model_id: string }> {
  return request("/models/select", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ model_id: modelId }),
  });
}

export function downloadModel(
  modelId: string,
): Promise<{ status: string; model_id: string }> {
  return request(`/models/download/${modelId}`, { method: "POST" });
}

export function deleteModel(
  modelId: string,
): Promise<{ status: string; model_id: string }> {
  return request(`/models/${modelId}`, { method: "DELETE" });
}

export async function uploadFile(
  file: File,
  dpi?: number,
  forceCpu?: boolean,
): Promise<OcrJob> {
  const form = new FormData();
  form.append("file", file);
  if (dpi) form.append("dpi", String(dpi));
  if (forceCpu) form.append("force_cpu", "true");
  return request("/ocr", { method: "POST", body: form });
}

export function fetchJob(jobId: string): Promise<OcrJob> {
  return request(`/ocr/${jobId}`);
}

export async function downloadMarkdown(jobId: string): Promise<string> {
  const res = await fetch(`${BASE}/ocr/${jobId}/download`);
  if (!res.ok) throw new Error("Download falhou");
  return res.text();
}

export function getPreviewUrl(jobId: string): string {
  return `${BASE}/ocr/${jobId}/preview`;
}

export function getDocxDownloadUrl(jobId: string): string {
  return `${BASE}/ocr/${jobId}/download/docx`;
}

export function shutdownServer(): Promise<{ status: string }> {
  return request("/shutdown", { method: "POST" });
}
