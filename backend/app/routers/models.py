"""
models.py — Model management endpoints.

GET  /api/models/status    -> active model file existence/sizes
GET  /api/models/catalog   -> all available models with download status
POST /api/models/select    -> select a model (download if needed)
POST /api/models/download  -> trigger download of active model + binary
"""

import asyncio

from fastapi import APIRouter, BackgroundTasks, HTTPException
from pydantic import BaseModel

from backend.app.config import (
    DATA_MODELS,
    MODEL_CATALOG,
    MODEL_CATALOG_MAP,
    binary_ready,
    get_active_model,
    get_model_download_status,
    models_ready,
    set_active_model,
)
from backend.app.schemas.api import ModelCatalogResponse, ModelStatus, ModelVariantInfo
from backend.app.services.binary_manager import download_binary, get_binary_status
from backend.app.services.model_manager import (
    download_all_models,
    download_model_variant,
    get_model_status,
)

router = APIRouter(prefix="/models", tags=["models"])

# Track ongoing download
_download_lock = asyncio.Lock()
_download_in_progress = False
_download_events: asyncio.Queue | None = None


def is_download_in_progress() -> bool:
    return _download_in_progress


def _get_download_queue() -> asyncio.Queue:
    global _download_events
    if _download_events is None:
        _download_events = asyncio.Queue()
    return _download_events


@router.get("/status", response_model=ModelStatus)
async def model_status() -> ModelStatus:
    """Check active model file existence and sizes."""
    status = get_model_status()
    bin_status = get_binary_status()
    active = get_active_model()
    return ModelStatus(
        model_ready=status["model_ready"],
        mmproj_ready=status["mmproj_ready"],
        binary_ready=bin_status["binary_ready"],
        model_size=status["model_size"],
        mmproj_size=status["mmproj_size"],
        active_model_id=active.id,
    )


@router.get("/catalog", response_model=ModelCatalogResponse)
async def model_catalog() -> ModelCatalogResponse:
    """Return the full model catalog with download status for each variant."""
    active = get_active_model()
    variants: list[ModelVariantInfo] = []

    for m in MODEL_CATALOG:
        dl_status = get_model_download_status(m)
        variants.append(ModelVariantInfo(
            id=m.id,
            family=m.family,
            label=m.label,
            quant=m.quant,
            filename=m.filename,
            size_bytes=m.size_bytes,
            description=m.description,
            downloaded=dl_status["model_ready"] and dl_status["mmproj_ready"],
        ))

    return ModelCatalogResponse(active_model_id=active.id, models=variants)


class SelectModelRequest(BaseModel):
    model_id: str


@router.post("/select")
async def select_model(req: SelectModelRequest, background_tasks: BackgroundTasks) -> dict:
    """
    Select a model variant. If the model is already downloaded, activates it
    immediately. Otherwise, starts a background download and activates on completion.
    """
    if req.model_id not in MODEL_CATALOG_MAP:
        raise HTTPException(status_code=404, detail=f"Model {req.model_id} not found in catalog")

    model = set_active_model(req.model_id)

    # Check if we need to download
    if models_ready(model):
        return {"status": "ready", "model_id": model.id}

    # Need to download — start in background
    global _download_in_progress
    async with _download_lock:
        if _download_in_progress:
            return {"status": "download_in_progress", "model_id": model.id}

    background_tasks.add_task(_run_download_for_model, model)
    return {"status": "downloading", "model_id": model.id}


async def _run_download_for_model(model) -> None:
    """Background task to download a specific model variant + binary."""
    global _download_in_progress
    queue = _get_download_queue()

    try:
        _download_in_progress = True

        def progress_cb(filename: str, downloaded: int, total: int) -> None:
            queue.put_nowait({
                "filename": filename,
                "downloaded": downloaded,
                "total": total,
                "phase": "downloading",
            })

        await asyncio.to_thread(download_model_variant, model, progress_cb)

        if not binary_ready():
            await asyncio.to_thread(download_binary, progress_cb)

        queue.put_nowait({"phase": "completed", "filename": "", "downloaded": 0, "total": 0})

    except Exception as e:
        queue.put_nowait({"phase": "error", "filename": str(e), "downloaded": 0, "total": 0})
    finally:
        _download_in_progress = False


async def _run_download() -> None:
    """Background task to download active model + binary."""
    await _run_download_for_model(get_active_model())


@router.post("/download")
async def trigger_download(background_tasks: BackgroundTasks) -> dict:
    """Trigger download of active model + binary. Returns immediately."""
    global _download_in_progress

    async with _download_lock:
        if _download_in_progress:
            raise HTTPException(status_code=409, detail="Download already in progress")

    background_tasks.add_task(_run_download)
    return {"status": "download_started"}
