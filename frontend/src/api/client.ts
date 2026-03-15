import type { HealthStatus, ModelStatus, OcrJob } from "../types";

const BASE = "/api";

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, init);
  if (!res.ok) {
    const text = await res.text().catch(() => "Unknown error");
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

export function startModelDownload(): Promise<{ status: string }> {
  return request("/models/download", { method: "POST" });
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
  if (!res.ok) throw new Error("Download failed");
  return res.text();
}

export function getPreviewUrl(jobId: string): string {
  return `${BASE}/ocr/${jobId}/preview`;
}
