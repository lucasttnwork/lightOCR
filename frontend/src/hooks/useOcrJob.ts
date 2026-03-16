import { useState, useCallback, useRef } from "react";
import type { OcrJob, OcrProgress, JobMetadata } from "../types";
import { startOcr, fetchJob } from "../api/client";
import { useTauriEvent } from "../api/websocket";

export function useOcrJob() {
  const [job, setJob] = useState<OcrJob | null>(null);
  const [jobId, setJobId] = useState<string | null>(null);
  const [progress, setProgress] = useState<OcrProgress | null>(null);
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [metadata, setMetadata] = useState<JobMetadata | null>(null);
  const [streamText, setStreamText] = useState<string>("");
  const [currentPageText, setCurrentPageText] = useState<string>("");
  const streamTextRef = useRef<string>("");

  const { close: closeEvent } = useTauriEvent<OcrProgress>(
    jobId && job?.status !== "completed" && job?.status !== "failed"
      ? "ocr-progress"
      : null,
    (data) => {
      if (data.phase === "keepalive") return;

      setProgress(data);

      if (data.phase === "metadata") {
        setMetadata({
          gpu_backend: data.gpu_backend ?? "",
          model: data.model ?? "",
          dpi: data.dpi ?? 200,
          filename: data.filename ?? "",
          file_size: data.file_size ?? 0,
        });
      }

      if (data.phase === "ocr_stream" && data.text) {
        streamTextRef.current += data.text;
        setStreamText(streamTextRef.current);
      }

      if (data.phase === "ocr") {
        // New page starting — reset current page stream
        streamTextRef.current = "";
        setStreamText("");
        setCurrentPageText("");
      }

      if (data.phase === "ocr_page_done") {
        // Store completed page text
        if (data.text) {
          setCurrentPageText((prev) => prev + (prev ? "\n\n---\n\n" : "") + data.text);
        }
        streamTextRef.current = "";
        setStreamText("");
      }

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
        setError(j.error || "Processamento falhou");
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Falha ao obter status do trabalho");
    }
  }, []);

  const upload = useCallback(
    async (filePath: string, dpi?: number, forceCpu?: boolean) => {
      try {
        setUploading(true);
        setError(null);
        setProgress(null);
        setJob(null);
        setMetadata(null);
        setStreamText("");
        setCurrentPageText("");
        streamTextRef.current = "";

        const jobResponse = await startOcr(filePath, dpi, forceCpu);
        setJobId(jobResponse.id);
        setJob(jobResponse);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Falha ao iniciar OCR");
      } finally {
        setUploading(false);
      }
    },
    [],
  );

  const reset = useCallback(() => {
    closeEvent();
    setJob(null);
    setJobId(null);
    setProgress(null);
    setError(null);
    setUploading(false);
    setMetadata(null);
    setStreamText("");
    setCurrentPageText("");
    streamTextRef.current = "";
  }, [closeEvent]);

  return {
    job,
    jobId,
    progress,
    uploading,
    error,
    metadata,
    streamText,
    currentPageText,
    upload,
    reset,
  };
}
