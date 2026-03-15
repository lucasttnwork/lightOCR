"""
model_manager.py — Download GGUF models from Hugging Face Hub.
"""

from pathlib import Path
from typing import Callable

from backend.app.config import (
    DATA_MODELS,
    HF_REPO_ID,
    MMPROJ_FILENAME,
    MODEL_FILENAME,
    get_mmproj_path,
    get_model_path,
)

MODEL_SIZE_MB = 368
MMPROJ_SIZE_MB = 819


def _download_file(
    repo_id: str,
    filename: str,
    target_dir: Path,
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> Path:
    """Download a single file from HF Hub with progress tracking."""
    from huggingface_hub import hf_hub_download

    target_dir.mkdir(parents=True, exist_ok=True)
    target_path = target_dir / filename

    # huggingface_hub handles caching; force download to our directory
    downloaded = hf_hub_download(
        repo_id=repo_id,
        filename=filename,
        local_dir=str(target_dir),
        local_dir_use_symlinks=False,
    )

    if progress_callback:
        size = Path(downloaded).stat().st_size
        progress_callback(filename, size, size)

    return Path(downloaded)


def download_model(
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> Path:
    """
    Download the main GGUF model.

    progress_callback(filename, downloaded_bytes, total_bytes)
    """
    return _download_file(HF_REPO_ID, MODEL_FILENAME, DATA_MODELS, progress_callback)


def download_mmproj(
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> Path:
    """
    Download the mmproj GGUF.

    progress_callback(filename, downloaded_bytes, total_bytes)
    """
    return _download_file(HF_REPO_ID, MMPROJ_FILENAME, DATA_MODELS, progress_callback)


def download_all_models(
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> dict[str, Path]:
    """Download both model files. Returns dict of filename -> path."""
    results: dict[str, Path] = {}

    model_path = get_model_path()
    if not model_path.exists():
        results[MODEL_FILENAME] = download_model(progress_callback)
    else:
        results[MODEL_FILENAME] = model_path

    mmproj_path = get_mmproj_path()
    if not mmproj_path.exists():
        results[MMPROJ_FILENAME] = download_mmproj(progress_callback)
    else:
        results[MMPROJ_FILENAME] = mmproj_path

    return results


def get_model_status() -> dict:
    """Return status information about model files."""
    model_path = get_model_path()
    mmproj_path = get_mmproj_path()

    return {
        "model_ready": model_path.exists(),
        "mmproj_ready": mmproj_path.exists(),
        "model_path": str(model_path),
        "mmproj_path": str(mmproj_path),
        "model_size": model_path.stat().st_size if model_path.exists() else 0,
        "mmproj_size": mmproj_path.stat().st_size if mmproj_path.exists() else 0,
    }
