import { useState, useCallback } from "react";
import { downloadMarkdown, getDocxDownloadUrl } from "../api/client";

interface OutputActionsProps {
  jobId: string;
  markdown: string;
  filename: string;
  onProcessAnother: () => void;
}

export default function OutputActions({
  jobId,
  markdown,
  filename,
  onProcessAnother,
}: OutputActionsProps) {
  const [copied, setCopied] = useState(false);
  const [docxLoading, setDocxLoading] = useState(false);

  const handleDownloadMd = useCallback(async () => {
    try {
      const content = await downloadMarkdown(jobId);
      const blob = new Blob([content], { type: "text/markdown" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = filename.replace(/\.[^.]+$/, ".md");
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
    } catch {
      const blob = new Blob([markdown], { type: "text/markdown" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = filename.replace(/\.[^.]+$/, ".md");
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
    }
  }, [jobId, markdown, filename]);

  const handleDownloadDocx = useCallback(async () => {
    try {
      setDocxLoading(true);
      const url = getDocxDownloadUrl(jobId);
      const res = await fetch(url);
      if (!res.ok) throw new Error("Falha ao gerar DOCX");
      const blob = await res.blob();
      const blobUrl = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = blobUrl;
      a.download = filename.replace(/\.[^.]+$/, ".docx");
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(blobUrl);
    } catch (e) {
      console.error("DOCX download failed:", e);
    } finally {
      setDocxLoading(false);
    }
  }, [jobId, filename]);

  const handleCopy = useCallback(async () => {
    try {
      await navigator.clipboard.writeText(markdown);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      const textarea = document.createElement("textarea");
      textarea.value = markdown;
      document.body.appendChild(textarea);
      textarea.select();
      document.execCommand("copy");
      document.body.removeChild(textarea);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    }
  }, [markdown]);

  return (
    <div className="flex flex-wrap items-center gap-3">
      <button
        onClick={handleDownloadMd}
        className="cursor-pointer rounded-lg bg-blue-500 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-blue-600 active:bg-blue-700"
      >
        Download .md
      </button>
      <button
        onClick={handleDownloadDocx}
        disabled={docxLoading}
        className="cursor-pointer rounded-lg bg-indigo-500 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-indigo-600 active:bg-indigo-700 disabled:opacity-60"
      >
        {docxLoading ? "Gerando..." : "Download .docx"}
      </button>
      <button
        onClick={handleCopy}
        className="cursor-pointer rounded-lg border border-[#262626] bg-[#171717] px-4 py-2 text-sm font-medium text-[#fafafa] transition-colors hover:border-[#404040] hover:bg-[#1f1f1f]"
      >
        {copied ? "Copiado" : "Copiar"}
      </button>
      <button
        onClick={onProcessAnother}
        className="cursor-pointer rounded-lg border border-[#262626] bg-[#171717] px-4 py-2 text-sm font-medium text-[#a3a3a3] transition-colors hover:border-[#404040] hover:text-[#fafafa]"
      >
        Processar Outro Arquivo
      </button>
    </div>
  );
}
