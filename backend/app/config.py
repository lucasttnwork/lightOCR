"""
config.py — Application settings with platform/GPU detection and model catalog.
"""

import json
import os
import platform
import shutil
import subprocess
from dataclasses import dataclass
from enum import Enum
from pathlib import Path


class GPUBackend(str, Enum):
    METAL = "metal"
    CUDA = "cuda"
    CPU = "cpu"


# ── Model Catalog ────────────────────────────────────────────────────────────

@dataclass(frozen=True)
class ModelVariant:
    """A specific quantization of a model."""
    id: str                # Unique key, e.g. "2-1B-IQ4_XS"
    family: str            # "LightOnOCR-2-1B" or "LightOnOCR-1B-1025"
    label: str             # Human-readable, e.g. "2-1B IQ4_XS (368 MB)"
    quant: str             # Quantization tag, e.g. "IQ4_XS"
    filename: str          # GGUF filename
    repo_id: str           # HuggingFace repo
    mmproj_filename: str   # Matching mmproj
    size_bytes: int        # Approximate file size
    description: str       # Short description


MODEL_CATALOG: list[ModelVariant] = [
    # ── LightOnOCR 2-1B (newer, recommended) ─────────────────────────────
    ModelVariant(
        id="2-1B-IQ4_XS",
        family="LightOnOCR-2-1B",
        label="2-1B IQ4_XS (350 MB)",
        quant="IQ4_XS",
        filename="LightOnOCR-2-1B-IQ4_XS.gguf",
        repo_id="noctrex/LightOnOCR-2-1B-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=367_800_256,
        description="Menor e mais rapido. Recomendado para CPU.",
    ),
    ModelVariant(
        id="2-1B-Q4_K_M",
        family="LightOnOCR-2-1B",
        label="2-1B Q4_K_M (378 MB)",
        quant="Q4_K_M",
        filename="LightOnOCR-2-1B-Q4_K_M.gguf",
        repo_id="noctrex/LightOnOCR-2-1B-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=396_701_632,
        description="Bom equilibrio entre qualidade e tamanho.",
    ),
    ModelVariant(
        id="2-1B-Q5_K_M",
        family="LightOnOCR-2-1B",
        label="2-1B Q5_K_M (424 MB)",
        quant="Q5_K_M",
        filename="LightOnOCR-2-1B-Q5_K_M.gguf",
        repo_id="noctrex/LightOnOCR-2-1B-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=444_411_840,
        description="Qualidade superior com tamanho moderado.",
    ),
    ModelVariant(
        id="2-1B-Q6_K",
        family="LightOnOCR-2-1B",
        label="2-1B Q6_K (472 MB)",
        quant="Q6_K",
        filename="LightOnOCR-2-1B-Q6_K.gguf",
        repo_id="noctrex/LightOnOCR-2-1B-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=495_103_936,
        description="Alta qualidade. Recomendado para GPU.",
    ),
    ModelVariant(
        id="2-1B-Q8_0",
        family="LightOnOCR-2-1B",
        label="2-1B Q8_0 (610 MB)",
        quant="Q8_0",
        filename="LightOnOCR-2-1B-Q8_0.gguf",
        repo_id="noctrex/LightOnOCR-2-1B-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=639_443_680,
        description="Qualidade maxima em 8-bit.",
    ),
    ModelVariant(
        id="2-1B-F16",
        family="LightOnOCR-2-1B",
        label="2-1B F16 (1.1 GB)",
        quant="F16",
        filename="LightOnOCR-2-1B-F16.gguf",
        repo_id="noctrex/LightOnOCR-2-1B-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=1_198_179_040,
        description="Precisao total. Requer GPU com VRAM suficiente.",
    ),
    # ── LightOnOCR 1B-1025 (smaller, faster) ─────────────────────────────
    ModelVariant(
        id="1B-Q4_K_M",
        family="LightOnOCR-1B-1025",
        label="1B Q4_K_M (462 MB)",
        quant="Q4_K_M",
        filename="LightOnOCR-1B-1025-Q4_K_M.gguf",
        repo_id="noctrex/LightOnOCR-1B-1025-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=484_216_416,
        description="Modelo 1B compacto. Mais rapido, menor precisao.",
    ),
    ModelVariant(
        id="1B-Q5_K_M",
        family="LightOnOCR-1B-1025",
        label="1B Q5_K_M (526 MB)",
        quant="Q5_K_M",
        filename="LightOnOCR-1B-1025-Q5_K_M.gguf",
        repo_id="noctrex/LightOnOCR-1B-1025-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=551_374_432,
        description="Modelo 1B com qualidade superior.",
    ),
    ModelVariant(
        id="1B-Q8_0",
        family="LightOnOCR-1B-1025",
        label="1B Q8_0 (767 MB)",
        quant="Q8_0",
        filename="LightOnOCR-1B-1025-Q8_0.gguf",
        repo_id="noctrex/LightOnOCR-1B-1025-GGUF",
        mmproj_filename="mmproj-F16.gguf",
        size_bytes=804_749_920,
        description="Modelo 1B em 8-bit. Maxima qualidade do 1B.",
    ),
]

MODEL_CATALOG_MAP: dict[str, ModelVariant] = {m.id: m for m in MODEL_CATALOG}

DEFAULT_MODEL_ID = "2-1B-IQ4_XS"


def _detect_gpu() -> GPUBackend:
    system = platform.system()
    if system == "Darwin":
        machine = platform.machine()
        if machine == "arm64":
            return GPUBackend.METAL
        try:
            result = subprocess.run(
                ["system_profiler", "SPDisplaysDataType"],
                capture_output=True, text=True, timeout=5,
            )
            if "Metal" in result.stdout:
                return GPUBackend.METAL
        except Exception:
            pass
        return GPUBackend.CPU
    elif system == "Linux" or system == "Windows":
        try:
            subprocess.run(
                ["nvidia-smi"], capture_output=True, timeout=5,
            )
            return GPUBackend.CUDA
        except (FileNotFoundError, subprocess.TimeoutExpired):
            return GPUBackend.CPU
    return GPUBackend.CPU


def _find_llama_cli(data_bin: Path) -> str | None:
    """Search for llama-mtmd-cli: data/bin/ first, then PATH."""
    candidates = list(data_bin.glob("llama-mtmd-cli*"))
    for c in candidates:
        if c.is_file() and os.access(c, os.X_OK):
            return str(c)
    found = shutil.which("llama-mtmd-cli")
    return found


# ── Paths ────────────────────────────────────────────────────────────────────

PROJECT_ROOT = Path(__file__).resolve().parent.parent.parent  # OCR/
DATA_DIR = PROJECT_ROOT / "data"
DATA_BIN = DATA_DIR / "bin"
DATA_MODELS = DATA_DIR / "models"

LEGACY_MODELS_DIR = Path.home() / "lightocr"

# Active model selection (persisted to data/active_model.json)
_ACTIVE_MODEL_FILE = DATA_DIR / "active_model.json"


def _load_active_model_id() -> str:
    """Load the active model ID from disk, or return default."""
    try:
        if _ACTIVE_MODEL_FILE.exists():
            data = json.loads(_ACTIVE_MODEL_FILE.read_text())
            model_id = data.get("model_id", DEFAULT_MODEL_ID)
            if model_id in MODEL_CATALOG_MAP:
                return model_id
    except Exception:
        pass
    return DEFAULT_MODEL_ID


def _save_active_model_id(model_id: str) -> None:
    """Persist the active model ID to disk."""
    _ACTIVE_MODEL_FILE.parent.mkdir(parents=True, exist_ok=True)
    _ACTIVE_MODEL_FILE.write_text(json.dumps({"model_id": model_id}))


_active_model_id: str = _load_active_model_id()


def get_active_model() -> ModelVariant:
    """Return the currently active model variant."""
    return MODEL_CATALOG_MAP.get(_active_model_id, MODEL_CATALOG_MAP[DEFAULT_MODEL_ID])


def set_active_model(model_id: str) -> ModelVariant:
    """Set the active model. Raises ValueError if not in catalog."""
    global _active_model_id
    if model_id not in MODEL_CATALOG_MAP:
        raise ValueError(f"Unknown model ID: {model_id}")
    _active_model_id = model_id
    _save_active_model_id(model_id)
    return MODEL_CATALOG_MAP[model_id]


# Backwards-compatible accessors — use functions to avoid stale values
def get_model_filename() -> str:
    return get_active_model().filename

def get_mmproj_filename() -> str:
    return get_active_model().mmproj_filename

def get_hf_repo_id() -> str:
    return get_active_model().repo_id

# ── Derived settings ─────────────────────────────────────────────────────────

GPU_BACKEND = _detect_gpu()

DEFAULT_DPI = 200
THUMB_WIDTH = 800
MAX_IMAGE_DIMENSION = 4096

NGL = 99 if GPU_BACKEND in (GPUBackend.METAL, GPUBackend.CUDA) else 0


def get_model_path(model: ModelVariant | None = None) -> Path:
    """Return model path. Prefer data/models/, fall back to ~/lightocr/."""
    m = model or get_active_model()
    local = DATA_MODELS / m.filename
    if local.exists():
        return local
    legacy = LEGACY_MODELS_DIR / m.filename
    if legacy.exists():
        return legacy
    return local


def get_mmproj_path(model: ModelVariant | None = None) -> Path:
    """Return mmproj path. Prefer data/models/, fall back to ~/lightocr/."""
    m = model or get_active_model()
    local = DATA_MODELS / m.mmproj_filename
    if local.exists():
        return local
    legacy = LEGACY_MODELS_DIR / m.mmproj_filename
    if legacy.exists():
        return legacy
    return local


def get_llama_cli_path() -> str | None:
    """Return path to llama-mtmd-cli or None if not found."""
    return _find_llama_cli(DATA_BIN)


def models_ready(model: ModelVariant | None = None) -> bool:
    """Check if both model files exist for the given (or active) model."""
    m = model or get_active_model()
    return get_model_path(m).exists() and get_mmproj_path(m).exists()


def binary_ready() -> bool:
    """Check if llama-mtmd-cli is available."""
    return get_llama_cli_path() is not None


def get_model_download_status(model: ModelVariant) -> dict:
    """Check download status for a specific model variant."""
    model_path = get_model_path(model)
    mmproj_path = get_mmproj_path(model)
    return {
        "model_ready": model_path.exists(),
        "mmproj_ready": mmproj_path.exists(),
        "model_size": model_path.stat().st_size if model_path.exists() else 0,
        "mmproj_size": mmproj_path.stat().st_size if mmproj_path.exists() else 0,
    }
