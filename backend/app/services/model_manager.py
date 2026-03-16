"""
model_manager.py — Download GGUF models from Hugging Face Hub.

Supports downloading any model variant from the catalog.
Uses streaming HTTP requests for real-time progress reporting.
"""

from pathlib import Path
from typing import Callable

from backend.app.config import (
    DATA_MODELS,
    LEGACY_MODELS_DIR,
    MODEL_CATALOG_MAP,
    ModelVariant,
    get_active_model,
)

CHUNK_SIZE = 8 * 1024 * 1024  # 8 MB chunks for progress granularity


def _download_file(
    repo_id: str,
    filename: str,
    target_dir: Path,
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> Path:
    """Download a single file from HF Hub with streaming progress."""
    from huggingface_hub import hf_hub_url, get_token
    import requests

    target_dir.mkdir(parents=True, exist_ok=True)
    dest = target_dir / filename

    # Resolve the download URL via huggingface_hub
    url = hf_hub_url(repo_id=repo_id, filename=filename)
    headers: dict[str, str] = {}
    token = get_token()
    if token:
        headers["Authorization"] = f"Bearer {token}"

    resp = requests.get(url, headers=headers, stream=True, timeout=30)
    resp.raise_for_status()

    total = int(resp.headers.get("content-length", 0))
    downloaded = 0

    # Write to a temp file first, then rename for atomicity
    tmp = dest.with_suffix(dest.suffix + ".part")
    try:
        with open(tmp, "wb") as f:
            for chunk in resp.iter_content(chunk_size=CHUNK_SIZE):
                f.write(chunk)
                downloaded += len(chunk)
                if progress_callback:
                    progress_callback(filename, downloaded, total)
        tmp.rename(dest)
    except BaseException:
        tmp.unlink(missing_ok=True)
        raise

    return dest


def download_model_variant(
    model: ModelVariant,
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> dict[str, Path]:
    """Download both model and mmproj files for a specific variant."""
    results: dict[str, Path] = {}

    # Download main model if not present
    model_path = DATA_MODELS / model.filename
    if not model_path.exists():
        # Also check legacy directory
        legacy = LEGACY_MODELS_DIR / model.filename
        if legacy.exists():
            results[model.filename] = legacy
        else:
            results[model.filename] = _download_file(
                model.repo_id, model.filename, DATA_MODELS, progress_callback
            )
    else:
        results[model.filename] = model_path

    # Download mmproj if not present
    mmproj_path = DATA_MODELS / model.mmproj_filename
    if not mmproj_path.exists():
        legacy = LEGACY_MODELS_DIR / model.mmproj_filename
        if legacy.exists():
            results[model.mmproj_filename] = legacy
        else:
            results[model.mmproj_filename] = _download_file(
                model.repo_id, model.mmproj_filename, DATA_MODELS, progress_callback
            )
    else:
        results[model.mmproj_filename] = mmproj_path

    return results


def download_all_models(
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> dict[str, Path]:
    """Download model files for the currently active model."""
    return download_model_variant(get_active_model(), progress_callback)


def get_model_status() -> dict:
    """Return status information about the active model files."""
    model = get_active_model()
    model_path = DATA_MODELS / model.filename
    mmproj_path = DATA_MODELS / model.mmproj_filename

    # Check legacy directory too
    if not model_path.exists():
        legacy = LEGACY_MODELS_DIR / model.filename
        if legacy.exists():
            model_path = legacy
    if not mmproj_path.exists():
        legacy = LEGACY_MODELS_DIR / model.mmproj_filename
        if legacy.exists():
            mmproj_path = legacy

    return {
        "model_ready": model_path.exists(),
        "mmproj_ready": mmproj_path.exists(),
        "model_path": str(model_path),
        "mmproj_path": str(mmproj_path),
        "model_size": model_path.stat().st_size if model_path.exists() else 0,
        "mmproj_size": mmproj_path.stat().st_size if mmproj_path.exists() else 0,
    }
