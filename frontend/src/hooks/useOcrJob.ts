import { useState, useCallback } from "react";
import type { OcrJob, OcrProgress } from "../types";
import { uploadFile, fetchJob } from "../api/client";
import { useWebSocket } from "../api/websocket";

export function useOcrJob() {
  const [job, setJob] = useState<OcrJob | null>(null);
  const [jobId, setJobId] = useState<string | null>(null);
  const [progress, setProgress] = useState<OcrProgress | null>(null);
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const { close: closeWs } = useWebSocket<OcrProgress>(
    jobId && job?.status !== "completed" && job?.status !== "failed"
      ? `/ws/ocr/${jobId}`
      : null,
    (data) => {
      if (data.phase === "keepalive") return;
      setProgress(data);
      if (data.phase === "completed" || data.phase === "failed") {
        pollJob(jobId!);
      }
    },
  );

  const pollJob = useCallback(async (id: string) => {
    try {
      const j = await fetchJob(id);
      setJob(j);
      if (j.status === "failed") {
        setError(j.error || "Processing failed");
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Failed to fetch job status");
    }
  }, []);

  const upload = useCallback(
    async (file: File, dpi?: number, forceCpu?: boolean) => {
      try {
        setUploading(true);
        setError(null);
        setProgress(null);
        setJob(null);

        const jobResponse = await uploadFile(file, dpi, forceCpu);
        setJobId(jobResponse.id);
        setJob(jobResponse);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Upload failed");
      } finally {
        setUploading(false);
      }
    },
    [],
  );

  const reset = useCallback(() => {
    closeWs();
    setJob(null);
    setJobId(null);
    setProgress(null);
    setError(null);
    setUploading(false);
  }, [closeWs]);

  return { job, jobId, progress, uploading, error, upload, reset };
}
