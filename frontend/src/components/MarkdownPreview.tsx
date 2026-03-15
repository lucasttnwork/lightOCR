import { useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

interface MarkdownPreviewProps {
  markdown: string;
}

export default function MarkdownPreview({ markdown }: MarkdownPreviewProps) {
  const [viewMode, setViewMode] = useState<"rendered" | "raw">("rendered");

  return (
    <div className="rounded-lg border border-[#262626] bg-[#171717]">
      {/* Tabs */}
      <div className="flex border-b border-[#262626]">
        <button
          onClick={() => setViewMode("rendered")}
          className={`cursor-pointer px-4 py-2.5 text-sm font-medium transition-colors ${
            viewMode === "rendered"
              ? "border-b-2 border-blue-500 text-[#fafafa]"
              : "text-[#a3a3a3] hover:text-[#fafafa]"
          }`}
        >
          Rendered
        </button>
        <button
          onClick={() => setViewMode("raw")}
          className={`cursor-pointer px-4 py-2.5 text-sm font-medium transition-colors ${
            viewMode === "raw"
              ? "border-b-2 border-blue-500 text-[#fafafa]"
              : "text-[#a3a3a3] hover:text-[#fafafa]"
          }`}
        >
          Raw Markdown
        </button>
      </div>

      {/* Content */}
      <div className="max-h-[600px] overflow-y-auto p-6">
        {viewMode === "rendered" ? (
          <div className="prose prose-invert max-w-none prose-headings:text-[#fafafa] prose-p:text-[#a3a3a3] prose-strong:text-[#fafafa] prose-code:rounded prose-code:bg-[#262626] prose-code:px-1.5 prose-code:py-0.5 prose-code:text-blue-400 prose-pre:bg-[#0a0a0a] prose-pre:border prose-pre:border-[#262626] prose-th:text-[#fafafa] prose-td:text-[#a3a3a3] prose-a:text-blue-400">
            <ReactMarkdown remarkPlugins={[remarkGfm]}>
              {markdown}
            </ReactMarkdown>
          </div>
        ) : (
          <pre className="whitespace-pre-wrap break-words font-mono text-sm text-[#a3a3a3]">
            {markdown}
          </pre>
        )}
      </div>
    </div>
  );
}
