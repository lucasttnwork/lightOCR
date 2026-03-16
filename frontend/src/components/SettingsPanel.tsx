import { useState } from "react";
import ModelSelector from "./ModelSelector";

interface SettingsPanelProps {
  dpi: number;
  forceCpu: boolean;
  activeModelId?: string;
  onDpiChange: (dpi: number) => void;
  onForceCpuChange: (force: boolean) => void;
  onModelChanged?: () => void;
}

export default function SettingsPanel({
  dpi,
  forceCpu,
  activeModelId,
  onDpiChange,
  onForceCpuChange,
  onModelChanged,
}: SettingsPanelProps) {
  const [showModelSelector, setShowModelSelector] = useState(false);

  return (
    <div className="space-y-4">
      <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
        <h3 className="mb-4 text-sm font-medium text-[#fafafa]">Configurações</h3>

        <div className="space-y-4">
          {/* Active Model */}
          <div className="flex items-center justify-between">
            <label className="text-xs text-[#a3a3a3]">Modelo</label>
            <button
              onClick={() => setShowModelSelector(!showModelSelector)}
              className="cursor-pointer text-xs text-blue-400 transition-colors hover:text-blue-300"
            >
              {activeModelId ?? "..."} {showModelSelector ? "▲" : "▼"}
            </button>
          </div>

          {/* DPI */}
          <div>
            <div className="mb-1.5 flex items-center justify-between">
              <label className="text-xs text-[#a3a3a3]">DPI</label>
              <span className="text-xs font-mono text-[#fafafa]">{dpi}</span>
            </div>
            <input
              type="range"
              min={100}
              max={400}
              step={50}
              value={dpi}
              onChange={(e) => onDpiChange(Number(e.target.value))}
              className="w-full accent-blue-500"
            />
            <div className="mt-1 flex justify-between text-[10px] text-[#a3a3a3]">
              <span>100</span>
              <span>400</span>
            </div>
          </div>

          {/* Force CPU */}
          <div className="flex items-center justify-between">
            <label className="text-xs text-[#a3a3a3]">Forçar CPU</label>
            <button
              onClick={() => onForceCpuChange(!forceCpu)}
              className={`relative h-5 w-9 cursor-pointer rounded-full transition-colors ${
                forceCpu ? "bg-blue-500" : "bg-[#404040]"
              }`}
            >
              <span
                className={`absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                  forceCpu ? "translate-x-4" : "translate-x-0"
                }`}
              />
            </button>
          </div>
        </div>
      </div>

      {/* Model Selector — expands below */}
      {showModelSelector && (
        <div className="rounded-lg border border-[#262626] bg-[#171717] p-4">
          <ModelSelector
            onModelReady={() => {
              onModelChanged?.();
              setShowModelSelector(false);
            }}
          />
        </div>
      )}
    </div>
  );
}
