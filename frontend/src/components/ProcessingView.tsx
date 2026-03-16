import { useEffect, useRef } from "react";
import type { OcrJob, OcrProgress, JobMetadata } from "../types";

interface ProcessingViewProps {
  job: OcrJob;
  progress: OcrProgress | null;
  metadata: JobMetadata | null;
  streamText: string;
  currentPageText: string;
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(1)} ${units[i]}`;
}

function formatTime(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${m}m ${rem}s`;
}

function phaseLabel(phase: string): string {
  switch (phase) {
    case "metadata":
      return "Inicializando";
    case "converting":
      return "Convertendo páginas";
    case "thumbnail":
      return "Gerando pré-visualização";
    case "ocr":
    case "ocr_stream":
      return "Executando OCR";
    case "ocr_page_done":
      return "Página concluída";
    case "building":
      return "Montando markdown";
    case "completed":
      return "Concluído";
    case "failed":
      return "Falhou";
    default:
      return phase;
  }
}

function phaseColor(phase: string): string {
  switch (phase) {
    case "completed":
      return "text-green-400";
    case "failed":
      return "text-red-400";
    case "ocr":
    case "ocr_stream":
      return "text-blue-400";
    default:
      return "text-[#a3a3a3]";
  }
}

export default function ProcessingView({
  job,
  progress,
  metadata,
  streamText,
  currentPageText,
}: ProcessingViewProps) {
  const terminalRef = useRef<HTMLPreElement>(null);
  const currentPage = progress?.page ?? job.current_page ?? 0;
  const totalPages = progress?.total_pages ?? job.pages ?? 0;
  const phase = progress?.phase ?? job.status;
  const elapsed = progress?.elapsed_ms ?? 0;
  const percent =
    totalPages > 0 ? Math.round((currentPage / totalPages) * 100) : 0;

  // Auto-scroll the terminal
  useEffect(() => {
    if (terminalRef.current) {
      terminalRef.current.scrollTop = terminalRef.current.scrollHeight;
    }
  }, [streamText, currentPageText]);

  // Determine what to show in the terminal
  const isStreaming = phase === "ocr_stream" || phase === "ocr";
  const displayText = isStreaming
    ? (currentPageText ? currentPageText + "\n\n---\n\n" : "") + streamText
    : currentPageText || "";

  return (
    <div className="flex h-[calc(100vh-8rem)] gap-4">
      {/* Left panel — Metadata + Status */}
      <div className="flex w-64 flex-shrink-0 flex-col gap-4">
        {/* System info */}
        <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
          <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-[#737373]">
            Sistema
          </h3>
          <div className="space-y-2 text-xs">
            <Row label="GPU" value={metadata?.gpu_backend?.toUpperCase() ?? "detectando..."} />
            <Row label="Modelo" value={metadata?.model?.replace(".gguf", "") ?? "..."} />
          </div>
        </div>

        {/* File info */}
        <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
          <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-[#737373]">
            Arquivo
          </h3>
          <div className="space-y-2 text-xs">
            <Row label="Nome" value={truncate(job.filename, 22)} />
            <Row
              label="Tamanho"
              value={metadata?.file_size ? formatBytes(metadata.file_size) : "..."}
            />
            <Row label="DPI" value={String(metadata?.dpi ?? job.dpi ?? 200)} />
            {totalPages > 0 && (
              <Row label="Páginas" value={String(totalPages)} />
            )}
          </div>
        </div>

        {/* Progress */}
        <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
          <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-[#737373]">
            Progresso
          </h3>
          <div className="space-y-3">
            {/* Phase */}
            <div className="flex items-center gap-2">
              {phase !== "completed" && phase !== "failed" && (
                <div className="h-3 w-3 flex-shrink-0 animate-spin rounded-full border border-[#404040] border-t-blue-500" />
              )}
              {phase === "completed" && (
                <div className="h-3 w-3 flex-shrink-0 rounded-full bg-green-500" />
              )}
              {phase === "failed" && (
                <div className="h-3 w-3 flex-shrink-0 rounded-full bg-red-500" />
              )}
              <span className={`text-xs font-medium ${phaseColor(phase)}`}>
                {phaseLabel(phase)}
              </span>
            </div>

            {/* Page progress bar */}
            {totalPages > 0 && (
              <div>
                <div className="mb-1 flex justify-between text-xs text-[#737373]">
                  <span>Página {currentPage}/{totalPages}</span>
                  <span>{percent}%</span>
                </div>
                <div className="h-1 w-full overflow-hidden rounded-full bg-[#262626]">
                  <div
                    className="h-full rounded-full bg-blue-500 transition-all duration-300"
                    style={{ width: `${percent}%` }}
                  />
                </div>
              </div>
            )}

            {/* Elapsed time */}
            {elapsed > 0 && (
              <Row label="Tempo" value={formatTime(elapsed)} />
            )}
          </div>
        </div>

        {/* Phase log */}
        <div className="min-h-0 flex-1 rounded-lg border border-[#262626] bg-[#171717] p-4">
          <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-[#737373]">
            Log
          </h3>
          <PhaseLog phase={phase} currentPage={currentPage} totalPages={totalPages} />
        </div>
      </div>

      {/* Right panel — Live terminal output */}
      <div className="flex min-w-0 flex-1 flex-col rounded-lg border border-[#262626] bg-[#0d0d0d]">
        {/* Terminal header */}
        <div className="flex items-center justify-between border-b border-[#262626] px-4 py-2">
          <div className="flex items-center gap-2">
            <div className="flex gap-1.5">
              <span className="h-2.5 w-2.5 rounded-full bg-[#404040]" />
              <span className="h-2.5 w-2.5 rounded-full bg-[#404040]" />
              <span className="h-2.5 w-2.5 rounded-full bg-[#404040]" />
            </div>
            <span className="ml-2 text-xs text-[#737373]">
              LightOCR — Saída do Modelo
            </span>
          </div>
          <div className="flex items-center gap-3 text-xs text-[#737373]">
            {isStreaming && (
              <span className="flex items-center gap-1.5">
                <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-green-500" />
                transmitindo
              </span>
            )}
            {currentPage > 0 && (
              <span>página {currentPage}/{totalPages}</span>
            )}
          </div>
        </div>

        {/* Terminal body */}
        <pre
          ref={terminalRef}
          className="flex-1 overflow-auto whitespace-pre-wrap break-words p-4 font-mono text-sm leading-relaxed text-[#d4d4d4]"
        >
          {displayText ? (
            <>
              {displayText}
              {isStreaming && (
                <span className="inline-block h-4 w-1.5 animate-pulse bg-blue-500" />
              )}
            </>
          ) : (
            <span className="text-[#404040]">
              {phase === "converting"
                ? "Convertendo páginas do documento em imagens..."
                : phase === "thumbnail"
                  ? "Gerando pré-visualização da página..."
                  : phase === "building"
                    ? "Montando saída final em markdown..."
                    : "Aguardando saída do modelo..."}
            </span>
          )}
        </pre>
      </div>
    </div>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between">
      <span className="text-[#737373]">{label}</span>
      <span className="text-[#d4d4d4]">{value}</span>
    </div>
  );
}

function truncate(s: string, max: number): string {
  if (s.length <= max) return s;
  const ext = s.lastIndexOf(".");
  if (ext > 0 && s.length - ext <= 5) {
    const name = s.slice(0, ext);
    const extension = s.slice(ext);
    const available = max - extension.length - 3;
    return name.slice(0, available) + "..." + extension;
  }
  return s.slice(0, max - 3) + "...";
}

function PhaseLog({
  phase,
  currentPage,
  totalPages,
}: {
  phase: string;
  currentPage: number;
  totalPages: number;
}) {
  const phases = [
    { key: "converting", label: "Converter" },
    { key: "thumbnail", label: "Miniatura" },
    { key: "ocr", label: "OCR" },
    { key: "building", label: "Montar MD" },
    { key: "completed", label: "Concluído" },
  ];

  const order = phases.map((p) => p.key);
  const currentIndex = (() => {
    if (phase === "ocr_stream" || phase === "ocr_page_done") return order.indexOf("ocr");
    return order.indexOf(phase);
  })();

  return (
    <div className="space-y-1.5">
      {phases.map((p, i) => {
        let status: "done" | "active" | "pending" = "pending";
        if (i < currentIndex) status = "done";
        else if (i === currentIndex) status = "active";

        return (
          <div key={p.key} className="flex items-center gap-2 text-xs">
            {status === "done" && (
              <span className="text-green-500">--</span>
            )}
            {status === "active" && (
              <span className="text-blue-400">&gt;&gt;</span>
            )}
            {status === "pending" && (
              <span className="text-[#404040]">..</span>
            )}
            <span
              className={
                status === "done"
                  ? "text-[#737373]"
                  : status === "active"
                    ? "text-[#d4d4d4]"
                    : "text-[#404040]"
              }
            >
              {p.label}
              {p.key === "ocr" && status === "active" && totalPages > 0 && (
                <span className="ml-1 text-[#737373]">
                  ({currentPage}/{totalPages})
                </span>
              )}
            </span>
          </div>
        );
      })}
    </div>
  );
}
