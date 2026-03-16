import { useState, useEffect, useCallback, useRef } from "react";
import type { ModelStatus, DownloadProgress } from "../types";
import { fetchModelStatus, downloadModel } from "../api/client";
import { useTauriEvent } from "../api/websocket";

export function useModelStatus() {
  const [status, setStatus] = useState<ModelStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [downloading, setDownloading] = useState(false);
  const [downloadingModelId, setDownloadingModelId] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] =
    useState<DownloadProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const intervalRef = useRef<ReturnType<typeof setInterval>>(undefined);

  const isReady =
    status?.model_ready && status?.mmproj_ready && status?.binary_ready;

  const poll = useCallback(async () => {
    try {
      const s = await fetchModelStatus();
      setStatus(s);
      setError(null);
      if (s.model_ready && s.mmproj_ready && s.binary_ready) {
        setDownloading(false);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Falha ao obter status dos modelos");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    poll();
    intervalRef.current = setInterval(poll, 3000);
    return () => clearInterval(intervalRef.current);
  }, [poll]);

  useTauriEvent<DownloadProgress>(
    downloading ? "download-progress" : null,
    (data) => {
      if (data.phase === "keepalive" || data.phase === "idle") return;
      setDownloadProgress(data);
      if (data.phase === "completed") {
        setDownloading(false);
        setDownloadingModelId(null);
        setDownloadProgress(null);
        poll();
      }
      if (data.phase === "error") {
        setDownloading(false);
        setDownloadingModelId(null);
        setDownloadProgress(null);
        setError(`Erro no download: ${data.filename}`);
        poll();
      }
    },
  );

  const startDownload = useCallback(async () => {
    try {
      setDownloading(true);
      setError(null);
      const activeId = status?.active_model_id;
      if (activeId) {
        await downloadModel(activeId);
      }
    } catch (e) {
      setDownloading(false);
      setError(
        e instanceof Error ? e.message : "Falha ao iniciar download dos modelos",
      );
    }
  }, [status?.active_model_id]);

  const downloadSpecificModel = useCallback(async (modelId: string) => {
    try {
      setDownloading(true);
      setDownloadingModelId(modelId);
      setDownloadProgress(null);
      setError(null);
      await downloadModel(modelId);
    } catch (e) {
      setDownloading(false);
      setDownloadingModelId(null);
      setError(
        e instanceof Error ? e.message : "Falha ao iniciar download",
      );
    }
  }, []);

  return {
    status,
    loading,
    isReady,
    downloading,
    downloadingModelId,
    downloadProgress,
    error,
    startDownload,
    downloadSpecificModel,
    refresh: poll,
  };
}
