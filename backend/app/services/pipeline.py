"""
pipeline.py — Orchestrator: convert -> thumbnail -> OCR loop -> markdown.

Uses asyncio.to_thread for blocking I/O, asyncio.Queue for progress events,
and asyncio.Semaphore for single-job concurrency.
"""

import asyncio
import time
from dataclasses import dataclass, field
from enum import Enum
from pathlib import Path
from typing import Any

from PIL import Image

from backend.app.config import (
    DEFAULT_DPI,
    GPU_BACKEND,
    THUMB_WIDTH,
    get_model_filename,
)
from backend.app.services.converter import convert_to_images
from backend.app.services.markdown_builder import (
    build_markdown,
    build_page_error_section,
    build_page_section,
    write_markdown,
)
from backend.app.services.ocr_engine import run_ocr_streaming

# Single-job concurrency guard
_semaphore = asyncio.Semaphore(1)


class Phase(str, Enum):
    METADATA = "metadata"
    CONVERTING = "converting"
    THUMBNAIL = "thumbnail"
    OCR = "ocr"
    OCR_STREAM = "ocr_stream"
    OCR_PAGE_DONE = "ocr_page_done"
    BUILDING = "building"
    COMPLETED = "completed"
    FAILED = "failed"


@dataclass
class OcrEvent:
    phase: Phase
    page: int = 0
    total_pages: int = 0
    message: str = ""
    text: str = ""
    elapsed_ms: int = 0
    # Metadata fields
    gpu_backend: str = ""
    model: str = ""
    dpi: int = 0
    filename: str = ""
    file_size: int = 0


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
    file_size: int = 0
    dpi: int = DEFAULT_DPI
    start_time: float = 0.0
    elapsed_ms: int = 0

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
            "file_size": self.file_size,
            "dpi": self.dpi,
            "elapsed_ms": self.elapsed_ms,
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


def _elapsed(start: float) -> int:
    return int((time.time() - start) * 1000)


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
    loop = asyncio.get_event_loop()
    start_time = time.time()
    job.start_time = start_time
    job.dpi = dpi

    # Get file size
    try:
        job.file_size = file_path.stat().st_size
    except OSError:
        job.file_size = 0

    async with _semaphore:
        try:
            job.status = "processing"

            # Emit metadata event
            await queue.put(OcrEvent(
                phase=Phase.METADATA,
                gpu_backend=GPU_BACKEND.value,
                model=get_model_filename(),
                dpi=dpi,
                filename=file_path.name,
                file_size=job.file_size,
            ))

            # Phase 1: Convert to images
            await queue.put(OcrEvent(
                phase=Phase.CONVERTING,
                elapsed_ms=_elapsed(start_time),
            ))
            image_paths = await asyncio.to_thread(
                convert_to_images, file_path, output_dir / "pages", dpi
            )
            job.pages = len(image_paths)

            # Phase 2: Generate combined thumbnail
            await queue.put(OcrEvent(
                phase=Phase.THUMBNAIL,
                total_pages=job.pages,
                elapsed_ms=_elapsed(start_time),
            ))
            try:
                combined_path = output_dir / "pages" / "combined.png"
                await asyncio.to_thread(
                    _build_combined, image_paths, combined_path, THUMB_WIDTH
                )
                job.combined_path = combined_path
            except Exception:
                pass  # Thumbnail is non-critical

            # Phase 3: OCR each page with streaming
            sections: list[str] = []
            for i, img_path in enumerate(image_paths, 1):
                job.current_page = i
                await queue.put(OcrEvent(
                    phase=Phase.OCR,
                    page=i,
                    total_pages=job.pages,
                    elapsed_ms=_elapsed(start_time),
                ))

                try:
                    def make_chunk_cb(page_num: int):
                        """Create a chunk callback bound to the current page."""
                        def on_chunk(text_chunk: str):
                            loop.call_soon_threadsafe(
                                queue.put_nowait,
                                OcrEvent(
                                    phase=Phase.OCR_STREAM,
                                    page=page_num,
                                    total_pages=job.pages,
                                    text=text_chunk,
                                    elapsed_ms=_elapsed(start_time),
                                ),
                            )
                        return on_chunk

                    text = await asyncio.to_thread(
                        run_ocr_streaming, img_path, force_cpu, make_chunk_cb(i)
                    )
                    sections.append(build_page_section(i, text))

                    # Signal page done
                    await queue.put(OcrEvent(
                        phase=Phase.OCR_PAGE_DONE,
                        page=i,
                        total_pages=job.pages,
                        text=text,
                        elapsed_ms=_elapsed(start_time),
                    ))

                except RuntimeError as e:
                    sections.append(build_page_error_section(i, str(e)))
                    await queue.put(OcrEvent(
                        phase=Phase.OCR_PAGE_DONE,
                        page=i,
                        total_pages=job.pages,
                        message=f"Error: {e}",
                        elapsed_ms=_elapsed(start_time),
                    ))

            # Phase 4: Build markdown
            await queue.put(OcrEvent(
                phase=Phase.BUILDING,
                page=job.pages,
                total_pages=job.pages,
                elapsed_ms=_elapsed(start_time),
            ))

            md_content = build_markdown(
                source_name=file_path.name,
                page_count=job.pages,
                sections=sections,
                model=get_model_filename().replace(".gguf", ""),
            )
            job.markdown = md_content

            # Write markdown to file
            md_path = output_dir / f"{file_path.stem}.md"
            write_markdown(md_path, file_path.name, job.pages, sections)

            job.status = "completed"
            job.elapsed_ms = _elapsed(start_time)
            await queue.put(OcrEvent(
                phase=Phase.COMPLETED,
                page=job.pages,
                total_pages=job.pages,
                elapsed_ms=job.elapsed_ms,
            ))

        except Exception as e:
            job.status = "failed"
            job.error = str(e)
            job.elapsed_ms = _elapsed(start_time)
            await queue.put(OcrEvent(
                phase=Phase.FAILED,
                message=str(e),
                elapsed_ms=job.elapsed_ms,
            ))

        finally:
            # Clean up queue after terminal event is delivered
            await asyncio.sleep(2.0)
            _queues.pop(job.id, None)

    return job
