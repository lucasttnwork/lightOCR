"""
ocr.py — OCR endpoints.

POST /api/ocr                  -> multipart upload, returns job_id immediately
GET  /api/ocr/{job_id}         -> job status/result
GET  /api/ocr/{job_id}/download -> markdown file
GET  /api/ocr/{job_id}/preview  -> combined.png
"""

import asyncio
import uuid
from pathlib import Path

from fastapi import APIRouter, Form, HTTPException, UploadFile, File
from fastapi.responses import FileResponse

from backend.app.config import DATA_DIR, DEFAULT_DPI
from backend.app.schemas.api import OcrJobResponse
from backend.app.services.pipeline import create_job, get_job, process_file

router = APIRouter(prefix="/ocr", tags=["ocr"])


@router.post("", response_model=OcrJobResponse)
async def start_ocr(
    file: UploadFile = File(...),
    dpi: int = Form(DEFAULT_DPI),
    force_cpu: bool = Form(False),
) -> OcrJobResponse:
    """
    Upload a file and start OCR processing.

    Accepts PDF, PNG, JPG, TIFF, BMP, WebP, HEIC.
    Returns a job object immediately; processing runs in the background.
    """
    if not file.filename:
        raise HTTPException(status_code=400, detail="No filename provided")

    # Save uploaded file
    job_id = uuid.uuid4().hex[:12]
    job_dir = DATA_DIR / "jobs" / job_id
    job_dir.mkdir(parents=True, exist_ok=True)

    upload_path = job_dir / file.filename
    with open(upload_path, "wb") as f:
        content = await file.read()
        f.write(content)

    # Create job and start processing in the background
    job = create_job(job_id, file.filename, job_dir)
    asyncio.create_task(process_file(job, upload_path, job_dir, dpi=dpi, force_cpu=force_cpu))

    return OcrJobResponse(**job.to_dict())


@router.get("/{job_id}", response_model=OcrJobResponse)
async def get_ocr_status(job_id: str) -> OcrJobResponse:
    """Get the status and result of an OCR job."""
    job = get_job(job_id)
    if job is None:
        raise HTTPException(status_code=404, detail=f"Job {job_id} not found")
    return OcrJobResponse(**job.to_dict())


@router.get("/{job_id}/download")
async def download_markdown(job_id: str) -> FileResponse:
    """Download the generated markdown file."""
    job = get_job(job_id)
    if job is None:
        raise HTTPException(status_code=404, detail=f"Job {job_id} not found")

    if job.status != "completed":
        raise HTTPException(status_code=409, detail=f"Job not completed (status: {job.status})")

    if not job.output_dir:
        raise HTTPException(status_code=500, detail="No output directory for job")

    # Find the .md file
    md_files = list(job.output_dir.glob("*.md"))
    if not md_files:
        raise HTTPException(status_code=404, detail="Markdown file not found")

    return FileResponse(
        path=str(md_files[0]),
        media_type="text/markdown",
        filename=md_files[0].name,
    )


@router.get("/{job_id}/download/docx")
async def download_docx(job_id: str) -> FileResponse:
    """Download the generated markdown as a DOCX file."""
    job = get_job(job_id)
    if job is None:
        raise HTTPException(status_code=404, detail=f"Job {job_id} not found")

    if job.status != "completed":
        raise HTTPException(status_code=409, detail=f"Job not completed (status: {job.status})")

    if not job.output_dir:
        raise HTTPException(status_code=500, detail="No output directory for job")

    md_files = list(job.output_dir.glob("*.md"))
    if not md_files:
        raise HTTPException(status_code=404, detail="Markdown file not found")

    md_content = md_files[0].read_text(encoding="utf-8")
    docx_path = job.output_dir / (md_files[0].stem + ".docx")

    # Convert markdown → HTML → DOCX
    import markdown as md_lib
    from htmldocx import HtmlToDocx

    html = md_lib.markdown(
        md_content,
        extensions=["tables", "fenced_code", "toc", "attr_list"],
    )

    # Wrap in a minimal HTML document for proper rendering
    full_html = f"""<!DOCTYPE html>
<html><head><meta charset="utf-8"></head>
<body>{html}</body></html>"""

    parser = HtmlToDocx()
    docx_doc = parser.parse_html_string(full_html)
    docx_doc.save(str(docx_path))

    docx_filename = md_files[0].stem + ".docx"

    return FileResponse(
        path=str(docx_path),
        media_type="application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        filename=docx_filename,
    )


@router.get("/{job_id}/preview")
async def get_preview(job_id: str) -> FileResponse:
    """Get the combined thumbnail PNG."""
    job = get_job(job_id)
    if job is None:
        raise HTTPException(status_code=404, detail=f"Job {job_id} not found")

    if job.combined_path and job.combined_path.exists():
        return FileResponse(
            path=str(job.combined_path),
            media_type="image/png",
            filename="combined.png",
        )

    raise HTTPException(status_code=404, detail="Preview not available")
