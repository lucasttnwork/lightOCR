import type { ModelStatus, DownloadProgress } from "../types";

interface ModelSetupProps {
  status: ModelStatus | null;
  loading: boolean;
  downloading: boolean;
  downloadProgress: DownloadProgress | null;
  error: string | null;
  onStartDownload: () => void;
}

function StatusDot({ ready }: { ready: boolean }) {
  return (
    <span
      className={`inline-block h-2.5 w-2.5 rounded-full ${ready ? "bg-green-500" : "bg-[#404040]"}`}
    />
  );
}

function ProgressBar({ progress }: { progress: number }) {
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#262626]">
      <div
        className="h-full rounded-full bg-blue-500 transition-all duration-300"
        style={{ width: `${Math.min(100, Math.max(0, progress))}%` }}
      />
    </div>
  );
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(1)} ${units[i]}`;
}

export default function ModelSetup({
  status,
  loading,
  downloading,
  downloadProgress,
  error,
  onStartDownload,
}: ModelSetupProps) {
  if (loading) {
    return (
      <div className="flex flex-col items-center gap-4 py-20">
        <div className="h-6 w-6 animate-spin rounded-full border-2 border-[#262626] border-t-blue-500" />
        <p className="text-sm text-[#a3a3a3]">Checking model status...</p>
      </div>
    );
  }

  const items = [
    {
      label: "LLaVA Model (GGUF)",
      ready: status?.model_ready ?? false,
      size: status?.model_size ?? 0,
    },
    {
      label: "MMProj Projector",
      ready: status?.mmproj_ready ?? false,
      size: status?.mmproj_size ?? 0,
    },
    {
      label: "llama.cpp Binary",
      ready: status?.binary_ready ?? false,
      size: 0,
    },
  ];

  const allReady = items.every((i) => i.ready);

  const dlPercent =
    downloadProgress && downloadProgress.total > 0
      ? Math.round((downloadProgress.downloaded / downloadProgress.total) * 100)
      : 0;

  return (
    <div className="mx-auto max-w-lg py-16">
      <h2 className="mb-2 text-center text-2xl font-semibold text-[#fafafa]">
        Model Setup
      </h2>
      <p className="mb-8 text-center text-sm text-[#a3a3a3]">
        LightOCR requires local models to process documents. Download them to
        get started.
      </p>

      <div className="rounded-lg border border-[#262626] bg-[#171717] p-6">
        <div className="space-y-4">
          {items.map((item) => (
            <div
              key={item.label}
              className="flex items-center justify-between"
            >
              <div className="flex items-center gap-3">
                <StatusDot ready={item.ready} />
                <span className="text-sm text-[#fafafa]">{item.label}</span>
              </div>
              <span className="text-xs text-[#a3a3a3]">
                {item.ready
                  ? "Ready"
                  : item.size > 0
                    ? formatBytes(item.size)
                    : "Not found"}
              </span>
            </div>
          ))}
        </div>

        {downloading && downloadProgress && downloadProgress.phase === "downloading" && (
          <div className="mt-6 space-y-2">
            <div className="flex items-center justify-between text-xs text-[#a3a3a3]">
              <span>Downloading {downloadProgress.filename}...</span>
              <span>
                {dlPercent}%
                {downloadProgress.total > 0 &&
                  ` (${formatBytes(downloadProgress.downloaded)} / ${formatBytes(downloadProgress.total)})`}
              </span>
            </div>
            <ProgressBar progress={dlPercent} />
          </div>
        )}

        {downloading && !downloadProgress && (
          <div className="mt-6 flex items-center gap-3">
            <div className="h-4 w-4 animate-spin rounded-full border-2 border-[#262626] border-t-blue-500" />
            <span className="text-sm text-[#a3a3a3]">
              Starting download...
            </span>
          </div>
        )}

        {error && (
          <p className="mt-4 text-sm text-red-400">{error}</p>
        )}

        {!allReady && !downloading && (
          <button
            onClick={onStartDownload}
            className="mt-6 w-full cursor-pointer rounded-lg bg-blue-500 px-4 py-2.5 text-sm font-medium text-white transition-colors hover:bg-blue-600 active:bg-blue-700"
          >
            Download Models
          </button>
        )}
      </div>
    </div>
  );
}
