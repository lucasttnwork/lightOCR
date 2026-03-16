import { useState, useEffect, useCallback } from "react";
import type { ModelVariantInfo, ModelCatalog, DownloadProgress } from "../types";
import { fetchModelCatalog, selectModel, downloadModel, deleteModel } from "../api/client";
import { useWebSocket } from "../api/websocket";

interface ModelSelectorProps {
  onModelReady: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(1)} ${units[i]}`;
}

function quantBadgeColor(quant: string): string {
  if (quant.startsWith("IQ4") || quant.startsWith("Q4")) return "bg-green-500/20 text-green-400 border-green-500/30";
  if (quant.startsWith("Q5")) return "bg-blue-500/20 text-blue-400 border-blue-500/30";
  if (quant.startsWith("Q6")) return "bg-purple-500/20 text-purple-400 border-purple-500/30";
  if (quant.startsWith("Q8")) return "bg-orange-500/20 text-orange-400 border-orange-500/30";
  if (quant === "F16" || quant === "BF16") return "bg-red-500/20 text-red-400 border-red-500/30";
  return "bg-[#262626] text-[#a3a3a3] border-[#404040]";
}

export default function ModelSelector({ onModelReady }: ModelSelectorProps) {
  const [catalog, setCatalog] = useState<ModelCatalog | null>(null);
  const [loading, setLoading] = useState(true);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [actionLoading, setActionLoading] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [downloadingModelId, setDownloadingModelId] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<DownloadProgress | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadCatalog = useCallback(async () => {
    try {
      const data = await fetchModelCatalog();
      setCatalog(data);
      setError(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Falha ao carregar catálogo");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadCatalog();
  }, [loadCatalog]);

  useWebSocket<DownloadProgress>(
    downloading ? "/ws/models/download" : null,
    (data) => {
      if (data.phase === "keepalive") return;
      setDownloadProgress(data);
      if (data.phase === "completed") {
        setDownloading(false);
        setDownloadingModelId(null);
        setDownloadProgress(null);
        loadCatalog();
      }
      if (data.phase === "error") {
        setDownloading(false);
        setDownloadingModelId(null);
        setError(`Erro no download: ${data.filename}`);
      }
    },
  );

  const handleToggle = (modelId: string) => {
    setExpanded(expanded === modelId ? null : modelId);
  };

  const handleDownload = useCallback(async (model: ModelVariantInfo) => {
    try {
      setError(null);
      setActionLoading(true);
      setDownloadingModelId(model.id);

      // First select it as active
      await selectModel(model.id);

      // Then trigger download
      await downloadModel(model.id);
      setDownloading(true);
    } catch (e) {
      setDownloadingModelId(null);
      setError(e instanceof Error ? e.message : "Falha ao iniciar download");
    } finally {
      setActionLoading(false);
    }
  }, []);

  const handleActivate = useCallback(async (model: ModelVariantInfo) => {
    try {
      setError(null);
      setActionLoading(true);
      await selectModel(model.id);
      await loadCatalog();
      onModelReady();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Falha ao ativar modelo");
    } finally {
      setActionLoading(false);
    }
  }, [loadCatalog, onModelReady]);

  const handleDelete = useCallback(async (model: ModelVariantInfo) => {
    try {
      setError(null);
      setActionLoading(true);
      await deleteModel(model.id);
      await loadCatalog();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Falha ao excluir modelo");
    } finally {
      setActionLoading(false);
    }
  }, [loadCatalog]);

  if (loading) {
    return (
      <div className="flex flex-col items-center gap-4 py-12">
        <div className="h-5 w-5 animate-spin rounded-full border-2 border-[#262626] border-t-blue-500" />
        <p className="text-xs text-[#a3a3a3]">Carregando catálogo...</p>
      </div>
    );
  }

  if (!catalog) return null;

  // Group models by family
  const families = new Map<string, ModelVariantInfo[]>();
  for (const m of catalog.models) {
    const list = families.get(m.family) || [];
    list.push(m);
    families.set(m.family, list);
  }

  const dlPercent =
    downloadProgress && downloadProgress.total > 0
      ? Math.round((downloadProgress.downloaded / downloadProgress.total) * 100)
      : 0;

  return (
    <div className="space-y-6">
      <div className="text-center">
        <h2 className="mb-1 text-xl font-semibold text-[#fafafa]">
          Selecionar Modelo
        </h2>
        <p className="text-xs text-[#a3a3a3]">
          Escolha um modelo e quantização. Clique para ver as opções.
        </p>
      </div>

      {error && (
        <div className="rounded-lg border border-red-500/30 bg-red-500/10 p-3">
          <p className="text-xs text-red-400">{error}</p>
        </div>
      )}

      {/* Download progress */}
      {downloading && downloadProgress && downloadProgress.phase === "downloading" && (
        <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
          <div className="mb-2 flex items-center justify-between text-xs text-[#a3a3a3]">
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

      {Array.from(families.entries()).map(([family, models]) => (
        <div key={family} className="space-y-3">
          <h3 className="text-sm font-medium text-[#d4d4d4]">{family}</h3>
          <div className="grid gap-2">
            {models.map((m) => {
              const isActive = m.id === catalog.active_model_id;
              const isExpanded = expanded === m.id;
              const isDownloading = downloadingModelId === m.id;

              return (
                <div
                  key={m.id}
                  className={`overflow-hidden rounded-lg border transition-all ${
                    isActive
                      ? "border-blue-500/50 bg-blue-500/10"
                      : isExpanded
                        ? "border-[#404040] bg-[#1a1a1a]"
                        : "border-[#262626] bg-[#171717]"
                  }`}
                >
                  {/* Card header — clickable to expand */}
                  <button
                    onClick={() => handleToggle(m.id)}
                    disabled={downloading}
                    className={`flex w-full cursor-pointer items-center justify-between p-3 text-left transition-colors hover:bg-[#1f1f1f] ${
                      downloading ? "opacity-60" : ""
                    }`}
                  >
                    <div className="flex items-center gap-3">
                      <div className="flex flex-col items-center gap-0.5">
                        {m.downloaded ? (
                          <span className="h-2 w-2 rounded-full bg-green-500" />
                        ) : (
                          <span className="h-2 w-2 rounded-full bg-[#404040]" />
                        )}
                      </div>
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-sm text-[#fafafa]">{m.label}</span>
                          <span className={`rounded border px-1.5 py-0.5 text-[10px] font-medium ${quantBadgeColor(m.quant)}`}>
                            {m.quant}
                          </span>
                          {isActive && (
                            <span className="rounded bg-blue-500/20 px-1.5 py-0.5 text-[10px] font-medium text-blue-400">
                              ATIVO
                            </span>
                          )}
                        </div>
                        <p className="mt-0.5 text-xs text-[#737373]">{m.description}</p>
                      </div>
                    </div>
                    <div className="flex items-center gap-3 text-xs text-[#a3a3a3]">
                      <span>{formatBytes(m.size_bytes)}</span>
                      <span className="text-[10px] text-[#737373]">{isExpanded ? "▲" : "▼"}</span>
                    </div>
                  </button>

                  {/* Expanded actions */}
                  {isExpanded && (
                    <div className="flex items-center gap-2 border-t border-[#262626] px-3 py-2.5">
                      {m.downloaded ? (
                        <>
                          {/* Activate button — only if not already active */}
                          {!isActive && (
                            <button
                              onClick={() => handleActivate(m)}
                              disabled={actionLoading}
                              className="cursor-pointer rounded bg-blue-500 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-blue-600 disabled:opacity-60"
                            >
                              Ativar
                            </button>
                          )}
                          {isActive && (
                            <span className="px-3 py-1.5 text-xs text-blue-400">
                              Modelo ativo
                            </span>
                          )}
                          {/* Delete button */}
                          <button
                            onClick={() => handleDelete(m)}
                            disabled={actionLoading || isActive}
                            className="cursor-pointer rounded border border-red-500/30 px-3 py-1.5 text-xs font-medium text-red-400 transition-colors hover:bg-red-500/10 disabled:cursor-not-allowed disabled:opacity-40"
                            title={isActive ? "Não é possível excluir o modelo ativo" : ""}
                          >
                            Excluir
                          </button>
                        </>
                      ) : (
                        <>
                          {/* Download button */}
                          <button
                            onClick={() => handleDownload(m)}
                            disabled={actionLoading || downloading}
                            className="flex cursor-pointer items-center gap-2 rounded bg-blue-500 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-blue-600 disabled:opacity-60"
                          >
                            {isDownloading ? (
                              <>
                                <span className="h-3 w-3 animate-spin rounded-full border border-white/30 border-t-white" />
                                Baixando...
                              </>
                            ) : (
                              <>Baixar ({formatBytes(m.size_bytes)})</>
                            )}
                          </button>
                        </>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      ))}
    </div>
  );
}
