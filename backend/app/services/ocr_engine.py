"""
ocr_engine.py — Wrapper for llama-mtmd-cli subprocess.
"""

import subprocess
from pathlib import Path

from backend.app.config import NGL, get_llama_cli_path, get_model_path, get_mmproj_path


def run_ocr(image_path: Path, force_cpu: bool = False) -> str:
    """
    Execute llama-mtmd-cli on a single image and return the extracted text.

    Raises RuntimeError if the binary is not found or exits with an error.
    """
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

    cmd = [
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

    result = subprocess.run(cmd, capture_output=True, text=True)

    if result.returncode != 0:
        raise RuntimeError(
            f"llama-mtmd-cli failed (code {result.returncode}):\n{result.stderr[:500]}"
        )

    # Strip the prompt echo (" ") that the model echoes at the start
    text = result.stdout.strip()
    if text.startswith(" "):
        text = text[1:].lstrip("\n")

    return text
