import { useState, useCallback } from "react";
import { open } from "@tauri-apps/plugin-dialog";

const ACCEPTED_EXTENSIONS = [
  "pdf", "png", "jpg", "jpeg", "tiff", "tif", "bmp", "webp", "heic", "heif",
];

interface FileDropZoneProps {
  onFile: (filePath: string) => void;
  uploading: boolean;
}

function getExtension(path: string): string {
  return path.split(".").pop()?.toLowerCase() ?? "";
}

function getFilename(path: string): string {
  return path.split(/[/\\]/).pop() ?? path;
}

export default function FileDropZone({ onFile, uploading }: FileDropZoneProps) {
  const [selected, setSelected] = useState<string | null>(null);
  const [validationError, setValidationError] = useState<string | null>(null);

  const handleFilePath = useCallback(
    (filePath: string) => {
      setValidationError(null);
      const ext = getExtension(filePath);
      if (!ACCEPTED_EXTENSIONS.includes(ext)) {
        setValidationError(
          `Tipo de arquivo nao suportado. Aceitos: ${ACCEPTED_EXTENSIONS.map((e) => `.${e}`).join(", ")}`,
        );
        return;
      }
      setSelected(filePath);
      onFile(filePath);
    },
    [onFile],
  );

  const handleClick = useCallback(async () => {
    if (uploading) return;
    const result = await open({
      multiple: false,
      filters: [
        {
          name: "Documentos",
          extensions: ACCEPTED_EXTENSIONS,
        },
      ],
    });
    if (result) {
      handleFilePath(result);
    }
  }, [uploading, handleFilePath]);

  return (
    <div className="mx-auto max-w-lg py-16">
      <h2 className="mb-2 text-center text-2xl font-semibold text-[#fafafa]">
        Processar Documento
      </h2>
      <p className="mb-8 text-center text-sm text-[#a3a3a3]">
        Clique para selecionar um arquivo. Suporta PDF, PNG, JPEG, TIFF, BMP,
        WebP, HEIC.
      </p>

      <div
        onClick={handleClick}
        className={`cursor-pointer rounded-lg border-2 border-dashed p-12 text-center transition-colors border-[#262626] bg-[#171717] hover:border-[#404040] ${uploading ? "pointer-events-none opacity-50" : ""}`}
      >
        {uploading ? (
          <div className="flex flex-col items-center gap-3">
            <div className="h-8 w-8 animate-spin rounded-full border-2 border-[#262626] border-t-blue-500" />
            <p className="text-sm text-[#a3a3a3]">Processando...</p>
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
                ? getFilename(selected)
                : "Clique para selecionar arquivo"}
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
