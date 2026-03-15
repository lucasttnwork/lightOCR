"""
pipeline.py — Orchestrator: convert -> thumbnail -> OCR loop -> markdown.

Uses asyncio.to_thread for blocking I/O, asyncio.Queue for progress events,
and asyncio.Semaphore for single-job concurrency.
"""

import asyncio
from dataclasses import dataclass, field
from enum import Enum
from pathlib import Path
from typing import Any

from PIL import Image

from backend.app.config import DEFAULT_DPI, THUMB_WIDTH
from backend.app.services.converter import convert_to_images
from backend.app.services.markdown_builder import (
    build_markdown,
    build_page_error_section,
    build_page_section,
    write_markdown,
)
from backend.app.services.ocr_engine import run_ocr

# Single-job concurrency guard
_semaphore = asyncio.Semaphore(1)


class Phase(str, Enum):
    CONVERTING = "converting"
    THUMBNAIL = "thumbnail"
    OCR = "ocr"
    COMPLETED = "completed"
    FAILED = "failed"


@dataclass
class OcrEvent:
    phase: Phase
    page: int = 0
    total_pages: int = 0
    message: str = ""


@dataclass
class OcrJob:
    id: str = ""
    status: str = "pending"
    filename: str = ""
    pages: int = 0
    current_page: int = 0
    markdown: str = ""
    output_dir: Path | None = None
    combined_path: Path | None = None
    error: str = ""

    def to_dict(self) -> dict[str, Any]:
        return {
            "id": self.id,
            "status": self.status,
            "filename": self.filename,
            "pages": self.pages,
            "current_page": self.current_page,
            "markdown": self.markdown,
            "error": self.error,
            "has_preview": self.combined_path is not None and self.combined_path.exists(),
        }


# In-memory job store
_jobs: dict[str, OcrJob] = {}
_queues: dict[str, asyncio.Queue[OcrEvent]] = {}


def get_job(job_id: str) -> OcrJob | None:
    return _jobs.get(job_id)


def get_event_queue(job_id: str) -> asyncio.Queue[OcrEvent] | None:
    return _queues.get(job_id)


def create_job(job_id: str, filename: str, output_dir: Path) -> OcrJob:
    """Create and register a new job with a pre-determined ID."""
    job = OcrJob(id=job_id, filename=filename, output_dir=output_dir)
    _jobs[job.id] = job
    queue: asyncio.Queue[OcrEvent] = asyncio.Queue()
    _queues[job.id] = queue
    return job


def _build_combined(image_paths: list[Path], out_path: Path, thumb_w: int) -> None:
    """Stack all pages vertically into a single thumbnail PNG."""
    GAP = 8

    imgs = [Image.open(p).convert("RGB") for p in image_paths]
    scale = thumb_w / max(img.width for img in imgs)
    resized = [
        img.resize((thumb_w, round(img.height * scale)), Image.LANCZOS)
        for img in imgs
    ]

    total_h = sum(r.height for r in resized) + GAP * (len(resized) - 1)
    canvas = Image.new("RGB", (thumb_w, total_h), (240, 240, 240))

    y = 0
    for r in resized:
        canvas.paste(r, (0, y))
        y += r.height + GAP

    canvas.save(str(out_path), optimize=True)


async def process_file(
    job: OcrJob,
    file_path: Path,
    output_dir: Path,
    dpi: int = DEFAULT_DPI,
    force_cpu: bool = False,
) -> OcrJob:
    """
    Full OCR pipeline: convert -> thumbnail -> OCR -> markdown.

    The job is already registered in _jobs. Progress events are pushed to the
    queue associated with the job ID.
    """
    queue = _queues[job.id]

    async with _semaphore:
        try:
            job.status = "processing"

            # Phase 1: Convert to images
            await queue.put(OcrEvent(phase=Phase.CONVERTING))
            image_paths = await asyncio.to_thread(
                convert_to_images, file_path, output_dir / "pages", dpi
            )
            job.pages = len(image_paths)

            # Phase 2: Generate combined thumbnail
            await queue.put(OcrEvent(phase=Phase.THUMBNAIL, total_pages=job.pages))
            try:
                combined_path = output_dir / "pages" / "combined.png"
                await asyncio.to_thread(
                    _build_combined, image_paths, combined_path, THUMB_WIDTH
                )
                job.combined_path = combined_path
            except Exception:
                pass  # Thumbnail is non-critical

            # Phase 3: OCR each page
            sections: list[str] = []
            for i, img_path in enumerate(image_paths, 1):
                job.current_page = i
                await queue.put(
                    OcrEvent(phase=Phase.OCR, page=i, total_pages=job.pages)
                )

                try:
                    text = await asyncio.to_thread(run_ocr, img_path, force_cpu)
                    sections.append(build_page_section(i, text))
                except RuntimeError as e:
                    sections.append(build_page_error_section(i, str(e)))

            # Phase 4: Build markdown
            md_content = build_markdown(
                source_name=file_path.name,
                page_count=job.pages,
                sections=sections,
            )
            job.markdown = md_content

            # Write markdown to file
            md_path = output_dir / f"{file_path.stem}.md"
            write_markdown(md_path, file_path.name, job.pages, sections)

            job.status = "completed"
            await queue.put(
                OcrEvent(phase=Phase.COMPLETED, page=job.pages, total_pages=job.pages)
            )

        except Exception as e:
            job.status = "failed"
            job.error = str(e)
            await queue.put(OcrEvent(phase=Phase.FAILED, message=str(e)))

        finally:
            # Clean up queue after terminal event is delivered
            # Give WebSocket clients a moment to consume the final event
            await asyncio.sleep(2.0)
            _queues.pop(job.id, None)

    return job
