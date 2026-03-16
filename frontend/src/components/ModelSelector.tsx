import { useState, useEffect, useCallback } from "react";
import type { ModelVariantInfo, ModelCatalog } from "../types";
import { fetchModelCatalog, selectModel, deleteModel } from "../api/client";

interface ModelSelectorProps {
  downloading: boolean;
  downloadingModelId: string | null;
  onDownloadModel: (modelId: string) => void;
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

export default function ModelSelector({
  downloading,
  downloadingModelId,
  onDownloadModel,
  onModelReady,
}: ModelSelectorProps) {
  const [catalog, setCatalog] = useState<ModelCatalog | null>(null);
  const [loading, setLoading] = useState(true);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [actionLoading, setActionLoading] = useState(false);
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

  // Reload catalog when download completes
  useEffect(() => {
    if (!downloading && downloadingModelId === null) {
      loadCatalog();
    }
  }, [downloading, downloadingModelId, loadCatalog]);

  const handleToggle = (modelId: string) => {
    setExpanded(expanded === modelId ? null : modelId);
  };

  const handleDownload = useCallback(async (model: ModelVariantInfo) => {
    try {
      setError(null);
      setActionLoading(true);
      // Select as active, then trigger download via parent
      await selectModel(model.id);
      onDownloadModel(model.id);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Falha ao iniciar download");
    } finally {
      setActionLoading(false);
    }
  }, [onDownloadModel]);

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

      {Array.from(families.entries()).map(([family, models]) => (
        <div key={family} className="space-y-3">
          <h3 className="text-sm font-medium text-[#d4d4d4]">{family}</h3>
          <div className="grid gap-2">
            {models.map((m) => {
              const isActive = m.id === catalog.active_model_id;
              const isExpanded = expanded === m.id;
              const isThisDownloading = downloadingModelId === m.id;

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
                  {/* Card header */}
                  <button
                    onClick={() => handleToggle(m.id)}
                    disabled={downloading}
                    className={`flex w-full cursor-pointer items-center justify-between p-3 text-left transition-colors hover:bg-[#1f1f1f] ${
                      downloading && !isThisDownloading ? "opacity-60" : ""
                    }`}
                  >
                    <div className="flex items-center gap-3">
                      <div className="flex flex-col items-center gap-0.5">
                        {isThisDownloading ? (
                          <span className="h-2 w-2 animate-pulse rounded-full bg-blue-500" />
                        ) : m.downloaded ? (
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
                          {isThisDownloading && (
                            <span className="rounded bg-blue-500/20 px-1.5 py-0.5 text-[10px] font-medium text-blue-400">
                              BAIXANDO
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
                  {isExpanded && !isThisDownloading && (
                    <div className="flex items-center gap-2 border-t border-[#262626] px-3 py-2.5">
                      {m.downloaded ? (
                        <>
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
                        <button
                          onClick={() => handleDownload(m)}
                          disabled={actionLoading || downloading}
                          className="cursor-pointer rounded bg-blue-500 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-blue-600 disabled:opacity-60"
                        >
                          Baixar ({formatBytes(m.size_bytes)})
                        </button>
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
