"""
ocr_engine.py — Wrapper for llama-mtmd-cli subprocess.

Supports both blocking and streaming execution modes.
"""

import subprocess
from pathlib import Path
from typing import Callable

from backend.app.config import NGL, get_llama_cli_path, get_model_path, get_mmproj_path

# Track running subprocess for shutdown
_active_proc: subprocess.Popen | None = None


def get_active_proc() -> subprocess.Popen | None:
    return _active_proc


def kill_active_proc() -> bool:
    """Terminate the running llama-mtmd-cli process, if any."""
    global _active_proc
    if _active_proc and _active_proc.poll() is None:
        _active_proc.terminate()
        try:
            _active_proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            _active_proc.kill()
        _active_proc = None
        return True
    return False


def _build_cmd(image_path: Path, force_cpu: bool = False) -> list[str]:
    """Build the llama-mtmd-cli command."""
    cli = get_llama_cli_path()
    if cli is None:
        raise RuntimeError(
            "llama-mtmd-cli not found. Download it via the /api/models/download endpoint "
            "or place it in data/bin/ or your system PATH."
        )

    model = get_model_path()
    mmproj = get_mmproj_path()

    if not model.exists():
        raise RuntimeError(f"Model not found: {model}")
    if not mmproj.exists():
        raise RuntimeError(f"mmproj not found: {mmproj}")

    ngl = 0 if force_cpu else NGL

    return [
        cli,
        "-m", str(model),
        "--mmproj", str(mmproj),
        "--image", str(image_path),
        "-ngl", str(ngl),
        "-c", "4096",
        "-n", "2048",
        "--temp", "0.2",
        "--repeat-penalty", "1.15",
        "--repeat-last-n", "128",
        "-p", " ",
    ]


def _clean_output(text: str) -> str:
    """Strip the prompt echo that the model echoes at the start."""
    text = text.strip()
    if text.startswith(" "):
        text = text[1:].lstrip("\n")
    return text


def run_ocr(image_path: Path, force_cpu: bool = False) -> str:
    """
    Execute llama-mtmd-cli on a single image and return the extracted text.

    Raises RuntimeError if the binary is not found or exits with an error.
    """
    cmd = _build_cmd(image_path, force_cpu)
    result = subprocess.run(cmd, capture_output=True, text=True)

    if result.returncode != 0:
        raise RuntimeError(
            f"llama-mtmd-cli failed (code {result.returncode}):\n{result.stderr[:500]}"
        )

    return _clean_output(result.stdout)


def run_ocr_streaming(
    image_path: Path,
    force_cpu: bool = False,
    on_chunk: Callable[[str], None] | None = None,
) -> str:
    """
    Execute llama-mtmd-cli and stream text chunks as they are generated.

    Args:
        image_path: Path to the image file.
        force_cpu: If True, force CPU inference.
        on_chunk: Callback invoked with each decoded text chunk.

    Returns:
        The complete extracted text.
    """
    cmd = _build_cmd(image_path, force_cpu)

    global _active_proc

    proc = subprocess.Popen(
        cmd,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    _active_proc = proc

    full_output = b""
    buffer = b""
    prompt_stripped = False

    try:
        while True:
            byte = proc.stdout.read(1)
            if not byte:
                break

            full_output += byte
            buffer += byte

            # Try to decode the buffer (handles multi-byte UTF-8)
            try:
                text = buffer.decode("utf-8")
                buffer = b""

                # Strip the initial prompt echo
                if not prompt_stripped:
                    stripped = text.lstrip(" \n")
                    if stripped:
                        prompt_stripped = True
                        text = stripped
                    else:
                        continue

                if on_chunk and text:
                    on_chunk(text)

            except UnicodeDecodeError:
                # Incomplete multi-byte character — wait for more bytes
                if len(buffer) > 4:
                    # Invalid sequence, skip
                    buffer = b""
                continue

    finally:
        proc.wait()
        _active_proc = None

    if proc.returncode != 0:
        stderr = proc.stderr.read().decode("utf-8", errors="replace") if proc.stderr else ""
        raise RuntimeError(
            f"llama-mtmd-cli failed (code {proc.returncode}):\n{stderr[:500]}"
        )

    return _clean_output(full_output.decode("utf-8", errors="replace"))
