import { useState, useCallback, useRef } from "react";

const ACCEPTED_TYPES = [
  ".pdf",
  ".png",
  ".jpg",
  ".jpeg",
  ".tiff",
  ".tif",
  ".bmp",
  ".webp",
  ".heic",
  ".heif",
];

const ACCEPTED_MIME = [
  "application/pdf",
  "image/png",
  "image/jpeg",
  "image/tiff",
  "image/bmp",
  "image/webp",
  "image/heic",
  "image/heif",
];

interface FileDropZoneProps {
  onFile: (file: File) => void;
  uploading: boolean;
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function isValidFile(file: File): boolean {
  const ext = "." + file.name.split(".").pop()?.toLowerCase();
  return ACCEPTED_TYPES.includes(ext) || ACCEPTED_MIME.includes(file.type);
}

export default function FileDropZone({ onFile, uploading }: FileDropZoneProps) {
  const [dragOver, setDragOver] = useState(false);
  const [selected, setSelected] = useState<File | null>(null);
  const [validationError, setValidationError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const handleFile = useCallback(
    (file: File) => {
      setValidationError(null);
      if (!isValidFile(file)) {
        setValidationError(
          `Tipo de arquivo não suportado. Aceitos: ${ACCEPTED_TYPES.join(", ")}`,
        );
        return;
      }
      setSelected(file);
      onFile(file);
    },
    [onFile],
  );

  const handleDrop = useCallback(
    (e: React.DragEvent) => {
      e.preventDefault();
      setDragOver(false);
      const file = e.dataTransfer.files[0];
      if (file) handleFile(file);
    },
    [handleFile],
  );

  const handleDragOver = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    setDragOver(true);
  }, []);

  const handleDragLeave = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    setDragOver(false);
  }, []);

  const handleClick = useCallback(() => {
    inputRef.current?.click();
  }, []);

  const handleInputChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      const file = e.target.files?.[0];
      if (file) handleFile(file);
    },
    [handleFile],
  );

  return (
    <div className="mx-auto max-w-lg py-16">
      <h2 className="mb-2 text-center text-2xl font-semibold text-[#fafafa]">
        Processar Documento
      </h2>
      <p className="mb-8 text-center text-sm text-[#a3a3a3]">
        Arraste e solte um arquivo ou clique para selecionar. Suporta PDF, PNG,
        JPEG, TIFF, BMP, WebP, HEIC.
      </p>

      <div
        onDrop={handleDrop}
        onDragOver={handleDragOver}
        onDragLeave={handleDragLeave}
        onClick={handleClick}
        className={`cursor-pointer rounded-lg border-2 border-dashed p-12 text-center transition-colors ${
          dragOver
            ? "border-blue-500 bg-blue-500/5"
            : "border-[#262626] bg-[#171717] hover:border-[#404040]"
        } ${uploading ? "pointer-events-none opacity-50" : ""}`}
      >
        <input
          ref={inputRef}
          type="file"
          accept={ACCEPTED_TYPES.join(",")}
          onChange={handleInputChange}
          className="hidden"
        />

        {uploading ? (
          <div className="flex flex-col items-center gap-3">
            <div className="h-8 w-8 animate-spin rounded-full border-2 border-[#262626] border-t-blue-500" />
            <p className="text-sm text-[#a3a3a3]">Enviando...</p>
          </div>
        ) : (
          <div className="flex flex-col items-center gap-3">
            <svg
              className="h-10 w-10 text-[#404040]"
              fill="none"
              viewBox="0 0 24 24"
              stroke="currentColor"
              strokeWidth={1.5}
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                d="M3 16.5v2.25A2.25 2.25 0 005.25 21h13.5A2.25 2.25 0 0021 18.75V16.5m-13.5-9L12 3m0 0l4.5 4.5M12 3v13.5"
              />
            </svg>
            <p className="text-sm text-[#a3a3a3]">
              {selected
                ? `${selected.name} (${formatFileSize(selected.size)})`
                : "Arraste e solte aqui ou clique para selecionar"}
            </p>
          </div>
        )}
      </div>

      {validationError && (
        <p className="mt-3 text-center text-sm text-red-400">
          {validationError}
        </p>
      )}
    </div>
  );
}
