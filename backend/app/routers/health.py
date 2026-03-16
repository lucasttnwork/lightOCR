"""
health.py — GET /api/health and POST /api/shutdown endpoints.
"""

import os
import signal

from fastapi import APIRouter

from backend.app.config import GPU_BACKEND, binary_ready, get_model_path, get_mmproj_path
from backend.app.schemas.api import HealthResponse
from backend.app.services.ocr_engine import kill_active_proc

router = APIRouter(tags=["health"])


@router.get("/health", response_model=HealthResponse)
async def health_check() -> HealthResponse:
    """System status including GPU info and model readiness."""
    return HealthResponse(
        status="ok",
        gpu_backend=GPU_BACKEND.value,
        model_ready=get_model_path().exists(),
        mmproj_ready=get_mmproj_path().exists(),
        binary_ready=binary_ready(),
    )


@router.post("/shutdown")
async def shutdown() -> dict:
    """Gracefully shut down the server.

    Terminates any running OCR process, then sends SIGTERM to self.
    """
    killed = kill_active_proc()
    os.kill(os.getpid(), signal.SIGTERM)
    return {"status": "shutting_down", "process_killed": killed}
