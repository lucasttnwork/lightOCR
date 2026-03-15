import type { OcrJob, OcrProgress } from "../types";
import { getPreviewUrl } from "../api/client";

interface ProcessingViewProps {
  job: OcrJob;
  progress: OcrProgress | null;
}

function phaseLabel(phase: string): string {
  switch (phase) {
    case "converting":
      return "Converting pages";
    case "thumbnail":
      return "Generating preview";
    case "ocr":
      return "Running OCR";
    case "completed":
      return "Complete";
    default:
      return phase;
  }
}

export default function ProcessingView({
  job,
  progress,
}: ProcessingViewProps) {
  const currentPage = progress?.page ?? job.current_page ?? 0;
  const totalPages = progress?.total_pages ?? job.pages ?? 0;
  const phase = progress?.phase ?? job.status;
  const percent =
    totalPages > 0 ? Math.round((currentPage / totalPages) * 100) : 0;

  return (
    <div className="mx-auto max-w-lg py-16">
      <h2 className="mb-2 text-center text-2xl font-semibold text-[#fafafa]">
        Processing
      </h2>
      <p className="mb-8 text-center text-sm text-[#a3a3a3]">
        {job.filename}
      </p>

      <div className="rounded-lg border border-[#262626] bg-[#171717] p-6">
        {/* Phase indicator */}
        <div className="mb-4 flex items-center gap-3">
          <div className="h-5 w-5 animate-spin rounded-full border-2 border-[#262626] border-t-blue-500" />
          <span className="text-sm font-medium text-[#fafafa]">
            {phaseLabel(phase)}
          </span>
        </div>

        {/* Progress bar */}
        {totalPages > 0 && (
          <div className="mb-3">
            <div className="mb-1 flex items-center justify-between text-xs text-[#a3a3a3]">
              <span>
                Page {currentPage} of {totalPages}
              </span>
              <span>{percent}%</span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#262626]">
              <div
                className="h-full rounded-full bg-blue-500 transition-all duration-500"
                style={{ width: `${percent}%` }}
              />
            </div>
          </div>
        )}

        {/* Message */}
        {progress?.message && (
          <p className="mt-3 text-xs text-[#a3a3a3]">{progress.message}</p>
        )}

        {/* Preview thumbnail */}
        {job.id && totalPages > 0 && (
          <div className="mt-6 overflow-hidden rounded border border-[#262626]">
            <img
              src={getPreviewUrl(job.id)}
              alt="Page preview"
              className="w-full opacity-60"
              onError={(e) => {
                (e.target as HTMLImageElement).style.display = "none";
              }}
            />
          </div>
        )}
      </div>
    </div>
  );
}
