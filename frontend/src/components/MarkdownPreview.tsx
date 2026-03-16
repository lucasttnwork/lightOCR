import { useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import rehypeRaw from "rehype-raw";
import rehypeSanitize, { defaultSchema } from "rehype-sanitize";

interface MarkdownPreviewProps {
  markdown: string;
}

// Extend default schema to allow common OCR output tags
const sanitizeSchema = {
  ...defaultSchema,
  tagNames: [
    ...(defaultSchema.tagNames ?? []),
    "table", "thead", "tbody", "tfoot", "tr", "th", "td",
    "br", "hr", "sub", "sup", "mark", "del", "ins",
    "figure", "figcaption", "caption", "colgroup", "col",
    "details", "summary", "abbr", "ruby", "rt", "rp",
    "section", "article", "aside", "header", "footer",
    "div", "span", "p",
  ],
  attributes: {
    ...defaultSchema.attributes,
    "*": [...(defaultSchema.attributes?.["*"] ?? []), "className", "class", "style", "id"],
    td: [...(defaultSchema.attributes?.["td"] ?? []), "colSpan", "rowSpan", "colspan", "rowspan", "align", "valign"],
    th: [...(defaultSchema.attributes?.["th"] ?? []), "colSpan", "rowSpan", "colspan", "rowspan", "align", "valign", "scope"],
    col: ["span", "width"],
    table: ["border", "cellSpacing", "cellPadding", "width"],
    img: ["src", "alt", "width", "height", "title"],
  },
};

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
          Renderizado
        </button>
        <button
          onClick={() => setViewMode("raw")}
          className={`cursor-pointer px-4 py-2.5 text-sm font-medium transition-colors ${
            viewMode === "raw"
              ? "border-b-2 border-blue-500 text-[#fafafa]"
              : "text-[#a3a3a3] hover:text-[#fafafa]"
          }`}
        >
          Código Markdown
        </button>
      </div>

      {/* Content */}
      <div className="max-h-[600px] overflow-y-auto p-6">
        {viewMode === "rendered" ? (
          <div className="prose prose-invert max-w-none prose-headings:text-[#fafafa] prose-p:text-[#a3a3a3] prose-strong:text-[#fafafa] prose-code:rounded prose-code:bg-[#262626] prose-code:px-1.5 prose-code:py-0.5 prose-code:text-blue-400 prose-pre:bg-[#0a0a0a] prose-pre:border prose-pre:border-[#262626] prose-th:text-[#fafafa] prose-td:text-[#a3a3a3] prose-a:text-blue-400 prose-table:border-collapse [&_table]:w-full [&_table]:border [&_table]:border-[#262626] [&_th]:border [&_th]:border-[#262626] [&_th]:bg-[#1a1a1a] [&_th]:px-3 [&_th]:py-2 [&_th]:text-left [&_td]:border [&_td]:border-[#262626] [&_td]:px-3 [&_td]:py-2 [&_sub]:text-[0.75em] [&_sup]:text-[0.75em] [&_mark]:bg-yellow-500/30 [&_mark]:text-[#fafafa] [&_del]:text-[#737373] [&_ins]:text-green-400 [&_ins]:no-underline [&_hr]:border-[#262626] [&_figure]:my-4 [&_figcaption]:text-center [&_figcaption]:text-xs [&_figcaption]:text-[#737373] [&_figcaption]:mt-2">
            <ReactMarkdown
              remarkPlugins={[remarkGfm]}
              rehypePlugins={[rehypeRaw, [rehypeSanitize, sanitizeSchema]]}
            >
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
