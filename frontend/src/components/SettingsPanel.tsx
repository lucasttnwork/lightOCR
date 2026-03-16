import { useState } from "react";
import type { DownloadProgress } from "../types";
import ModelSelector from "./ModelSelector";

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(1)} ${units[i]}`;
}

interface SettingsPanelProps {
  dpi: number;
  forceCpu: boolean;
  activeModelId?: string;
  downloading: boolean;
  downloadingModelId: string | null;
  downloadProgress: DownloadProgress | null;
  onDpiChange: (dpi: number) => void;
  onForceCpuChange: (force: boolean) => void;
  onDownloadModel: (modelId: string) => void;
  onModelChanged?: () => void;
}

export default function SettingsPanel({
  dpi,
  forceCpu,
  activeModelId,
  downloading,
  downloadingModelId,
  downloadProgress,
  onDpiChange,
  onForceCpuChange,
  onDownloadModel,
  onModelChanged,
}: SettingsPanelProps) {
  const [showModelSelector, setShowModelSelector] = useState(false);

  const dlPercent =
    downloadProgress && downloadProgress.total > 0
      ? Math.round((downloadProgress.downloaded / downloadProgress.total) * 100)
      : 0;

  return (
    <div className="space-y-4">
      <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
        <h3 className="mb-4 text-sm font-medium text-[#fafafa]">Configurações</h3>

        <div className="space-y-4">
          {/* Active Model */}
          <div className="flex items-center justify-between">
            <label className="text-xs text-[#a3a3a3]">Modelo</label>
            <button
              onClick={() => setShowModelSelector(!showModelSelector)}
              className="cursor-pointer text-xs text-blue-400 transition-colors hover:text-blue-300"
            >
              {activeModelId ?? "..."} {showModelSelector ? "▲" : "▼"}
            </button>
          </div>

          {/* Download progress — always visible here when downloading */}
          {downloading && downloadProgress && downloadProgress.phase === "downloading" && (
            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs text-[#a3a3a3]">
                <span className="flex items-center gap-2">
                  <span className="h-2 w-2 animate-pulse rounded-full bg-blue-500" />
                  Baixando {downloadProgress.filename}...
                </span>
                <span>
                  {dlPercent}%
                  {downloadProgress.total > 0 &&
                    ` (${formatBytes(downloadProgress.downloaded)} / ${formatBytes(downloadProgress.total)})`}
                </span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#262626]">
                <div
                  className="h-full rounded-full bg-blue-500 transition-all duration-300"
                  style={{ width: `${Math.min(100, dlPercent)}%` }}
                />
              </div>
            </div>
          )}

          {downloading && !downloadProgress && (
            <div className="flex items-center gap-2 text-xs text-[#a3a3a3]">
              <span className="h-3 w-3 animate-spin rounded-full border border-[#404040] border-t-blue-500" />
              Iniciando download...
            </div>
          )}

          {/* DPI */}
          <div>
            <div className="mb-1.5 flex items-center justify-between">
              <label className="text-xs text-[#a3a3a3]">DPI</label>
              <span className="text-xs font-mono text-[#fafafa]">{dpi}</span>
            </div>
            <input
              type="range"
              min={100}
              max={400}
              step={50}
              value={dpi}
              onChange={(e) => onDpiChange(Number(e.target.value))}
              className="w-full accent-blue-500"
            />
            <div className="mt-1 flex justify-between text-[10px] text-[#a3a3a3]">
              <span>100</span>
              <span>400</span>
            </div>
          </div>

          {/* Force CPU */}
          <div className="flex items-center justify-between">
            <label className="text-xs text-[#a3a3a3]">Forçar CPU</label>
            <button
              onClick={() => onForceCpuChange(!forceCpu)}
              className={`relative h-5 w-9 cursor-pointer rounded-full transition-colors ${
                forceCpu ? "bg-blue-500" : "bg-[#404040]"
              }`}
            >
              <span
                className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                  forceCpu ? "translate-x-4" : "translate-x-0"
                }`}
              />
            </button>
          </div>
        </div>
      </div>

      {/* Model Selector — expands below */}
      {showModelSelector && (
        <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
          <ModelSelector
            downloading={downloading}
            downloadingModelId={downloadingModelId}
            onDownloadModel={onDownloadModel}
            onModelReady={() => {
              onModelChanged?.();
              setShowModelSelector(false);
            }}
          />
        </div>
      )}
    </div>
  );
}
