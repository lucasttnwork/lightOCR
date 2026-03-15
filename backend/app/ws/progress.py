"""
progress.py — WebSocket endpoints for real-time progress.

WS /ws/ocr/{job_id}       -> OCR job progress events
WS /ws/models/download     -> model download progress events
"""

import asyncio

from fastapi import APIRouter, WebSocket, WebSocketDisconnect

from backend.app.services.pipeline import get_event_queue, get_job, OcrEvent
from backend.app.routers.models import _get_download_queue, is_download_in_progress

router = APIRouter(tags=["websocket"])


@router.websocket("/ws/ocr/{job_id}")
async def ws_ocr_progress(websocket: WebSocket, job_id: str) -> None:
    """
    Stream OCR job progress events via WebSocket.

    Events are JSON objects with fields: phase, page, total_pages, message.
    Connection closes when the job completes or fails.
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
        })
        await websocket.close()
        return

    try:
        while True:
            try:
                event: OcrEvent = await asyncio.wait_for(queue.get(), timeout=30.0)
                await websocket.send_json({
                    "phase": event.phase.value,
                    "page": event.page,
                    "total_pages": event.total_pages,
                    "message": event.message,
                })
                if event.phase.value in ("completed", "failed"):
                    break
            except asyncio.TimeoutError:
                # Send keepalive ping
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
    Connection closes when download completes or fails.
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
