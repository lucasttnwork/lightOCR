"""
health.py — GET /api/health endpoint.
"""

from fastapi import APIRouter

from backend.app.config import GPU_BACKEND, models_ready, binary_ready, get_model_path, get_mmproj_path
from backend.app.schemas.api import HealthResponse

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
