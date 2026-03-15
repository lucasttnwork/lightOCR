"""
config.py — Application settings with platform/GPU detection.
"""

import os
import platform
import shutil
import subprocess
from enum import Enum
from pathlib import Path


class GPUBackend(str, Enum):
    METAL = "metal"
    CUDA = "cuda"
    CPU = "cpu"


def _detect_gpu() -> GPUBackend:
    system = platform.system()
    if system == "Darwin":
        machine = platform.machine()
        if machine == "arm64":
            return GPUBackend.METAL
        # Intel Mac — check for Metal support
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
        # Check for NVIDIA GPU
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
    # Check data/bin/ directory
    candidates = list(data_bin.glob("llama-mtmd-cli*"))
    for c in candidates:
        if c.is_file() and os.access(c, os.X_OK):
            return str(c)

    # Check system PATH
    found = shutil.which("llama-mtmd-cli")
    return found


# ── Paths ────────────────────────────────────────────────────────────────────

PROJECT_ROOT = Path(__file__).resolve().parent.parent.parent  # OCR/
DATA_DIR = PROJECT_ROOT / "data"
DATA_BIN = DATA_DIR / "bin"
DATA_MODELS = DATA_DIR / "models"

LEGACY_MODELS_DIR = Path.home() / "lightocr"

MODEL_FILENAME = "LightOnOCR-2-1B-IQ4_XS.gguf"
MMPROJ_FILENAME = "mmproj-F16.gguf"

HF_REPO_ID = "noctrex/LightOnOCR-2-1B-GGUF"

# ── Derived settings ─────────────────────────────────────────────────────────

GPU_BACKEND = _detect_gpu()

DEFAULT_DPI = 200
THUMB_WIDTH = 800
MAX_IMAGE_DIMENSION = 4096

# NGL layers: full offload for Metal/CUDA, 0 for CPU
NGL = 99 if GPU_BACKEND in (GPUBackend.METAL, GPUBackend.CUDA) else 0


def get_model_path() -> Path:
    """Return model path. Prefer data/models/, fall back to ~/lightocr/."""
    local = DATA_MODELS / MODEL_FILENAME
    if local.exists():
        return local
    legacy = LEGACY_MODELS_DIR / MODEL_FILENAME
    if legacy.exists():
        return legacy
    return local  # Default target for downloads


def get_mmproj_path() -> Path:
    """Return mmproj path. Prefer data/models/, fall back to ~/lightocr/."""
    local = DATA_MODELS / MMPROJ_FILENAME
    if local.exists():
        return local
    legacy = LEGACY_MODELS_DIR / MMPROJ_FILENAME
    if legacy.exists():
        return legacy
    return local


def get_llama_cli_path() -> str | None:
    """Return path to llama-mtmd-cli or None if not found."""
    return _find_llama_cli(DATA_BIN)


def models_ready() -> bool:
    """Check if both model files exist."""
    return get_model_path().exists() and get_mmproj_path().exists()


def binary_ready() -> bool:
    """Check if llama-mtmd-cli is available."""
    return get_llama_cli_path() is not None
