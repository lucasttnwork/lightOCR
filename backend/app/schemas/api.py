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
    active_model_id: str = ""


class ModelVariantInfo(BaseModel):
    id: str
    family: str
    label: str
    quant: str
    filename: str
    size_bytes: int
    description: str
    downloaded: bool = False


class ModelCatalogResponse(BaseModel):
    active_model_id: str
    models: list[ModelVariantInfo]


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
    file_size: int = 0
    dpi: int = 200
    elapsed_ms: int = 0
