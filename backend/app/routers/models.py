"""
models.py — Model management endpoints.

GET  /api/models/status   -> model file existence/sizes
POST /api/models/download -> trigger download of models + binary
"""

import asyncio

from fastapi import APIRouter, BackgroundTasks, HTTPException

from backend.app.config import binary_ready
from backend.app.schemas.api import ModelStatus
from backend.app.services.binary_manager import download_binary, get_binary_status
from backend.app.services.model_manager import download_all_models, get_model_status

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
    """Check model file existence and sizes."""
    status = get_model_status()
    bin_status = get_binary_status()
    return ModelStatus(
        model_ready=status["model_ready"],
        mmproj_ready=status["mmproj_ready"],
        binary_ready=bin_status["binary_ready"],
        model_size=status["model_size"],
        mmproj_size=status["mmproj_size"],
    )


async def _run_download() -> None:
    """Background task to download models and binary."""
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

        # Download models
        await asyncio.to_thread(download_all_models, progress_cb)

        # Download binary if needed
        if not binary_ready():
            await asyncio.to_thread(download_binary, progress_cb)

        queue.put_nowait({"phase": "completed", "filename": "", "downloaded": 0, "total": 0})

    except Exception as e:
        queue.put_nowait({"phase": "error", "filename": str(e), "downloaded": 0, "total": 0})
    finally:
        _download_in_progress = False


@router.post("/download")
async def trigger_download(background_tasks: BackgroundTasks) -> dict:
    """Trigger download of models and binary. Returns immediately."""
    async with _download_lock:
        if _download_in_progress:
            raise HTTPException(status_code=409, detail="Download already in progress")

    background_tasks.add_task(_run_download)
    return {"status": "download_started"}
