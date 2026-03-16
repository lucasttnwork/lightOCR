import { useState, useCallback, useEffect } from "react";
import type { AppState } from "./types";
import { useModelStatus } from "./hooks/useModelStatus";
import { useOcrJob } from "./hooks/useOcrJob";
import Layout from "./components/Layout";
import ModelSetup from "./components/ModelSetup";
import FileDropZone from "./components/FileDropZone";
import ProcessingView from "./components/ProcessingView";
import MarkdownPreview from "./components/MarkdownPreview";
import OutputActions from "./components/OutputActions";
import SettingsPanel from "./components/SettingsPanel";

export default function App() {
  const [appState, setAppState] = useState<AppState>("setup");
  const [dpi, setDpi] = useState(200);
  const [forceCpu, setForceCpu] = useState(false);
  const [showSettings, setShowSettings] = useState(false);

  const model = useModelStatus();
  const ocr = useOcrJob();

  // Transition to upload once models are ready
  useEffect(() => {
    if (model.isReady && appState === "setup") {
      setAppState("upload");
    }
  }, [model.isReady, appState]);

  // Transition to result when job completes
  useEffect(() => {
    if (ocr.job?.status === "completed" && appState === "processing") {
      setAppState("result");
    }
  }, [ocr.job?.status, appState]);

  const handleFile = useCallback(
    (filePath: string) => {
      setAppState("processing");
      ocr.upload(filePath, dpi, forceCpu);
    },
    [ocr, dpi, forceCpu],
  );

  const handleProcessAnother = useCallback(() => {
    ocr.reset();
    setAppState("upload");
  }, [ocr]);

  return (
    <Layout>
      {/* Settings toggle — visible in upload state */}
      {appState === "upload" && (
        <div className="mb-4 flex items-center justify-end gap-3">
          {model.downloading && !showSettings && (
            <span className="flex items-center gap-2 text-xs text-blue-400">
              <span className="h-2 w-2 animate-pulse rounded-full bg-blue-500" />
              Baixando modelo...
            </span>
          )}
          <button
            onClick={() => setShowSettings(!showSettings)}
            className="cursor-pointer text-xs text-[#a3a3a3] transition-colors hover:text-[#fafafa]"
          >
            {showSettings ? "Ocultar Configurações" : "Configurações"}
          </button>
        </div>
      )}

      {appState === "upload" && showSettings && (
        <div className="mx-auto mb-6 max-w-lg">
          <SettingsPanel
            dpi={dpi}
            forceCpu={forceCpu}
            activeModelId={model.status?.active_model_id}
            downloading={model.downloading}
            downloadingModelId={model.downloadingModelId}
            downloadProgress={model.downloadProgress}
            onDpiChange={setDpi}
            onForceCpuChange={setForceCpu}
            onDownloadModel={model.downloadSpecificModel}
            onModelChanged={model.refresh}
          />
        </div>
      )}

      {/* State machine views */}
      {appState === "setup" && (
        <ModelSetup
          status={model.status}
          loading={model.loading}
          downloading={model.downloading}
          downloadingModelId={model.downloadingModelId}
          downloadProgress={model.downloadProgress}
          error={model.error}
          onStartDownload={model.startDownload}
          onDownloadModel={model.downloadSpecificModel}
          onModelsReady={() => {
            model.refresh();
            setAppState("upload");
          }}
        />
      )}

      {appState === "upload" && (
        <FileDropZone onFile={handleFile} uploading={ocr.uploading} />
      )}

      {appState === "processing" && ocr.job && (
        <ProcessingView
          job={ocr.job}
          progress={ocr.progress}
          metadata={ocr.metadata}
          streamText={ocr.streamText}
          currentPageText={ocr.currentPageText}
        />
      )}

      {appState === "processing" && !ocr.job && !ocr.error && (
        <div className="flex flex-col items-center gap-4 py-20">
          <div className="h-6 w-6 animate-spin rounded-full border-2 border-[#262626] border-t-blue-500" />
          <p className="text-sm text-[#a3a3a3]">Preparando...</p>
        </div>
      )}

      {appState === "result" && ocr.job && (
        <div className="space-y-6">
          <div className="flex items-center justify-between">
            <div>
              <h2 className="text-2xl font-semibold text-[#fafafa]">Resultado</h2>
              <p className="text-sm text-[#a3a3a3]">
                {ocr.job.filename} — {ocr.job.pages} página
                {ocr.job.pages !== 1 ? "s" : ""}
                {ocr.job.elapsed_ms
                  ? ` — ${Math.round(ocr.job.elapsed_ms / 1000)}s`
                  : ""}
              </p>
            </div>
            <OutputActions
              jobId={ocr.job.id}
              markdown={ocr.job.markdown ?? ""}
              filename={ocr.job.filename}
              onProcessAnother={handleProcessAnother}
            />
          </div>
          <MarkdownPreview markdown={ocr.job.markdown ?? ""} />
        </div>
      )}

      {/* Error display */}
      {ocr.error && appState === "processing" && (
        <div className="mx-auto max-w-lg py-8">
          <div className="rounded-lg border border-red-500/30 bg-red-500/10 p-4">
            <p className="mb-3 text-sm text-red-400">{ocr.error}</p>
            <button
              onClick={handleProcessAnother}
              className="cursor-pointer text-sm text-blue-400 transition-colors hover:text-blue-300"
            >
              Tentar novamente
            </button>
          </div>
        </div>
      )}
    </Layout>
  );
}
