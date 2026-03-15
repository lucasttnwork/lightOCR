"""
api.py — Pydantic models for API request/response schemas.
"""

from pydantic import BaseModel


class HealthResponse(BaseModel):
    status: str = "ok"
    gpu_backend: str
    model_ready: bool
    mmproj_ready: bool
    binary_ready: bool


class ModelStatus(BaseModel):
    model_ready: bool
    mmproj_ready: bool
    binary_ready: bool
    model_size: int = 0
    mmproj_size: int = 0


class DownloadProgress(BaseModel):
    filename: str
    downloaded: int
    total: int
    phase: str = "downloading"


class OcrJobResponse(BaseModel):
    id: str
    status: str
    filename: str
    pages: int = 0
    current_page: int = 0
    markdown: str = ""
    error: str = ""
    has_preview: bool = False


class OcrProgress(BaseModel):
    job_id: str
    phase: str
    page: int = 0
    total_pages: int = 0
    message: str = ""
