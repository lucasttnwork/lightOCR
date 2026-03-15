"""
binary_manager.py — Download llama.cpp binary from GitHub Releases.
"""

import io
import os
import platform
import stat
import tarfile
import zipfile
from pathlib import Path
from typing import Callable

import httpx

from backend.app.config import DATA_BIN, get_llama_cli_path

GITHUB_API_URL = "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest"


def _get_asset_pattern() -> str:
    """Determine the correct release asset pattern for this platform."""
    system = platform.system()
    machine = platform.machine()

    if system == "Darwin":
        if machine == "arm64":
            return "macos-arm64"
        return "macos-x64"
    elif system == "Linux":
        return "ubuntu-x64"
    elif system == "Windows":
        return "win-cpu-x64"
    else:
        raise RuntimeError(f"Unsupported platform: {system} {machine}")


def _find_asset_url(release_data: dict, pattern: str) -> tuple[str, str]:
    """Find the download URL for the matching asset. Returns (url, filename)."""
    for asset in release_data.get("assets", []):
        name = asset["name"]
        url = asset["browser_download_url"]
        if pattern in name and (name.endswith(".tar.gz") or name.endswith(".zip")):
            return url, name

    raise RuntimeError(
        f"No matching binary asset found for pattern '{pattern}' in latest release"
    )


def _extract_archive(data: bytes, filename: str, target_dir: Path) -> None:
    """Extract tar.gz or zip archive to target_dir."""
    target_dir.mkdir(parents=True, exist_ok=True)

    if filename.endswith(".tar.gz"):
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
            tar.extractall(path=target_dir)
    elif filename.endswith(".zip"):
        with zipfile.ZipFile(io.BytesIO(data)) as zf:
            zf.extractall(path=target_dir)
    else:
        raise RuntimeError(f"Unknown archive format: {filename}")

    # Make all extracted files executable
    for f in target_dir.rglob("*"):
        if f.is_file():
            f.chmod(f.stat().st_mode | stat.S_IEXEC | stat.S_IXGRP | stat.S_IXOTH)


def download_binary(
    progress_callback: Callable[[str, int, int], None] | None = None,
) -> Path:
    """
    Download the latest llama.cpp binary for this platform.

    Returns path to the extracted binary directory.
    """
    pattern = _get_asset_pattern()

    with httpx.Client(follow_redirects=True, timeout=300) as client:
        # Get latest release info
        resp = client.get(GITHUB_API_URL)
        resp.raise_for_status()
        release = resp.json()

        url, filename = _find_asset_url(release, pattern)

        if progress_callback:
            progress_callback(filename, 0, 0)

        # Download the asset
        resp = client.get(url)
        resp.raise_for_status()
        data = resp.content

        if progress_callback:
            progress_callback(filename, len(data), len(data))

    # Extract to data/bin/
    _extract_archive(data, filename, DATA_BIN)

    # Verify we can now find the binary
    cli = get_llama_cli_path()
    if cli is None:
        # The binary might be inside a subdirectory — flatten it
        _flatten_binary(DATA_BIN)
        cli = get_llama_cli_path()

    if cli is None:
        raise RuntimeError(
            f"Downloaded and extracted {filename} but llama-mtmd-cli not found in {DATA_BIN}"
        )

    return Path(cli)


def _flatten_binary(target_dir: Path) -> None:
    """Move llama-mtmd-cli from subdirectories to the target_dir root."""
    for candidate in target_dir.rglob("llama-mtmd-cli*"):
        if candidate.is_file() and candidate.parent != target_dir:
            dest = target_dir / candidate.name
            candidate.rename(dest)
            dest.chmod(dest.stat().st_mode | stat.S_IEXEC)


def get_binary_status() -> dict:
    """Return status of the llama-mtmd-cli binary."""
    cli = get_llama_cli_path()
    return {
        "binary_ready": cli is not None,
        "binary_path": cli,
    }
