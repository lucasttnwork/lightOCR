import { useState, useCallback, type ReactNode } from "react";
import { shutdownServer } from "../api/client";

interface LayoutProps {
  children: ReactNode;
}

export default function Layout({ children }: LayoutProps) {
  const [shutdownState, setShutdownState] = useState<
    "idle" | "confirming" | "stopping" | "stopped"
  >("idle");

  const handleShutdown = useCallback(async () => {
    if (shutdownState === "idle") {
      setShutdownState("confirming");
      return;
    }
    if (shutdownState === "confirming") {
      setShutdownState("stopping");
      try {
        await shutdownServer();
      } catch {
        // Server killed itself — connection will fail, which is expected
      }
      setShutdownState("stopped");
    }
  }, [shutdownState]);

  const handleCancel = useCallback(() => {
    setShutdownState("idle");
  }, []);

  if (shutdownState === "stopped") {
    return (
      <div className="flex min-h-screen flex-col items-center justify-center bg-[#0a0a0a] text-[#fafafa]">
        <div className="text-center">
          <div className="mb-4 text-4xl text-[#404040]">
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" className="mx-auto h-12 w-12">
              <path d="M18.36 6.64a9 9 0 1 1-12.73 0" />
              <line x1="12" y1="2" x2="12" y2="12" />
            </svg>
          </div>
          <h2 className="mb-2 text-xl font-semibold text-[#fafafa]">
            Servidor Encerrado
          </h2>
          <p className="text-sm text-[#a3a3a3]">
            O LightOCR foi desligado. Feche esta aba ou reinicie o servidor.
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-[#0a0a0a] text-[#fafafa]">
      <header className="border-b border-[#262626] px-6 py-4">
        <div className="mx-auto flex max-w-4xl items-center justify-between">
          <h1 className="text-xl font-semibold tracking-tight text-[#fafafa]">
            LightOCR
          </h1>
          <div className="flex items-center gap-3">
            {shutdownState === "confirming" && (
              <>
                <span className="text-xs text-[#a3a3a3]">Encerrar servidor?</span>
                <button
                  onClick={handleShutdown}
                  className="cursor-pointer rounded bg-red-500/20 px-2.5 py-1 text-xs font-medium text-red-400 transition-colors hover:bg-red-500/30"
                >
                  Confirmar
                </button>
                <button
                  onClick={handleCancel}
                  className="cursor-pointer text-xs text-[#737373] transition-colors hover:text-[#a3a3a3]"
                >
                  Cancelar
                </button>
              </>
            )}
            {shutdownState === "stopping" && (
              <span className="flex items-center gap-2 text-xs text-[#a3a3a3]">
                <span className="h-2 w-2 animate-spin rounded-full border border-[#404040] border-t-red-400" />
                Encerrando...
              </span>
            )}
            {shutdownState === "idle" && (
              <>
                <span className="text-xs text-[#a3a3a3]">Motor OCR Local</span>
                <button
                  onClick={handleShutdown}
                  title="Encerrar servidor"
                  className="cursor-pointer rounded p-1 text-[#737373] transition-colors hover:bg-[#262626] hover:text-red-400"
                >
                  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className="h-4 w-4">
                    <path d="M18.36 6.64a9 9 0 1 1-12.73 0" />
                    <line x1="12" y1="2" x2="12" y2="12" />
                  </svg>
                </button>
              </>
            )}
          </div>
        </div>
      </header>
      <main className="mx-auto max-w-4xl px-6 py-10">{children}</main>
    </div>
  );
}
