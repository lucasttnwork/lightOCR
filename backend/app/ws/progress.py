"""
progress.py — WebSocket endpoints for real-time progress.

WS /ws/ocr/{job_id}       -> OCR job progress events (including text streaming)
WS /ws/models/download     -> model download progress events
"""

import asyncio

from fastapi import APIRouter, WebSocket, WebSocketDisconnect

from backend.app.services.pipeline import get_event_queue, get_job, OcrEvent
from backend.app.routers.models import _get_download_queue, is_download_in_progress

router = APIRouter(tags=["websocket"])


def _event_to_dict(event: OcrEvent) -> dict:
    """Convert an OcrEvent to a JSON-serializable dict, omitting empty fields."""
    d: dict = {"phase": event.phase.value}

    if event.page:
        d["page"] = event.page
    if event.total_pages:
        d["total_pages"] = event.total_pages
    if event.message:
        d["message"] = event.message
    if event.text:
        d["text"] = event.text
    if event.elapsed_ms:
        d["elapsed_ms"] = event.elapsed_ms

    # Metadata fields
    if event.gpu_backend:
        d["gpu_backend"] = event.gpu_backend
    if event.model:
        d["model"] = event.model
    if event.dpi:
        d["dpi"] = event.dpi
    if event.filename:
        d["filename"] = event.filename
    if event.file_size:
        d["file_size"] = event.file_size

    return d


@router.websocket("/ws/ocr/{job_id}")
async def ws_ocr_progress(websocket: WebSocket, job_id: str) -> None:
    """
    Stream OCR job progress events via WebSocket.

    Events include: metadata, converting, thumbnail, ocr, ocr_stream,
    ocr_page_done, building, completed, failed.
    """
    await websocket.accept()

    job = get_job(job_id)
    if job is None:
        await websocket.send_json({"error": f"Job {job_id} not found"})
        await websocket.close()
        return

    queue = get_event_queue(job_id)
    if queue is None:
        # Job already finished — send final state
        await websocket.send_json({
            "phase": job.status,
            "page": job.current_page,
            "total_pages": job.pages,
            "message": job.error or "",
            "elapsed_ms": job.elapsed_ms,
        })
        await websocket.close()
        return

    try:
        while True:
            try:
                event: OcrEvent = await asyncio.wait_for(queue.get(), timeout=30.0)
                await websocket.send_json(_event_to_dict(event))
                if event.phase.value in ("completed", "failed"):
                    break
            except asyncio.TimeoutError:
                await websocket.send_json({"phase": "keepalive"})
    except WebSocketDisconnect:
        pass
    finally:
        await websocket.close()


@router.websocket("/ws/models/download")
async def ws_download_progress(websocket: WebSocket) -> None:
    """
    Stream model/binary download progress events via WebSocket.

    Events are JSON objects with fields: phase, filename, downloaded, total.
    """
    await websocket.accept()

    if not is_download_in_progress():
        await websocket.send_json({"phase": "idle", "filename": "", "downloaded": 0, "total": 0})
        await websocket.close()
        return

    queue = _get_download_queue()

    try:
        while True:
            try:
                event = await asyncio.wait_for(queue.get(), timeout=30.0)
                await websocket.send_json(event)
                if event.get("phase") in ("completed", "error"):
                    break
            except asyncio.TimeoutError:
                await websocket.send_json({"phase": "keepalive"})
    except WebSocketDisconnect:
        pass
    finally:
        await websocket.close()
