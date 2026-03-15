#!/usr/bin/env python3
"""
start.py -- LightOCR entry point.

Checks dependencies, builds frontend if needed, and starts the server.
"""

import os
import subprocess
import sys
import threading
import webbrowser
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parent
BACKEND_DIR = PROJECT_ROOT / "backend"
FRONTEND_DIR = PROJECT_ROOT / "frontend"
FRONTEND_DIST = FRONTEND_DIR / "dist"
REQUIREMENTS = BACKEND_DIR / "requirements.txt"

HOST = "0.0.0.0"
PORT = 8000
URL = f"http://localhost:{PORT}"


def check_python_version() -> None:
    """Abort if Python < 3.10."""
    if sys.version_info < (3, 10):
        print(
            f"[ERROR] Python >= 3.10 required (found {sys.version_info.major}"
            f".{sys.version_info.minor})"
        )
        sys.exit(1)


def install_backend_deps() -> None:
    """Install backend dependencies from requirements.txt."""
    if not REQUIREMENTS.exists():
        print("[WARN]  backend/requirements.txt not found, skipping pip install")
        return
    print("[INFO]  Installing backend dependencies ...")
    result = subprocess.run(
        [sys.executable, "-m", "pip", "install", "-q", "-r", str(REQUIREMENTS)],
        cwd=str(BACKEND_DIR),
    )
    if result.returncode != 0:
        print("[ERROR] Failed to install backend dependencies")
        sys.exit(1)


def has_node() -> bool:
    """Return True if Node.js is available."""
    try:
        subprocess.run(
            ["node", "--version"],
            capture_output=True,
            timeout=5,
        )
        return True
    except (FileNotFoundError, subprocess.TimeoutExpired):
        return False


def build_frontend() -> None:
    """Install npm deps and build the frontend if dist/ is missing."""
    if FRONTEND_DIST.exists():
        return

    if not has_node():
        print("[WARN]  Frontend not built and Node.js not available.")
        print("        The app will run without the web UI.")
        print("        Install Node.js 18+ and run: cd frontend && npm install && npm run build")
        return

    package_json = FRONTEND_DIR / "package.json"
    if not package_json.exists():
        print("[WARN]  frontend/package.json not found, skipping build")
        return

    node_modules = FRONTEND_DIR / "node_modules"
    if not node_modules.exists():
        print("[INFO]  Installing frontend dependencies ...")
        result = subprocess.run(
            ["npm", "install"],
            cwd=str(FRONTEND_DIR),
        )
        if result.returncode != 0:
            print("[WARN]  npm install failed; continuing without frontend")
            return

    print("[INFO]  Building frontend ...")
    result = subprocess.run(
        ["npm", "run", "build"],
        cwd=str(FRONTEND_DIR),
    )
    if result.returncode != 0:
        print("[WARN]  Frontend build failed; continuing without web UI")
    elif FRONTEND_DIST.exists():
        print("[OK]    Frontend built successfully")


def open_browser() -> None:
    """Open the default browser after a short delay."""
    def _open():
        webbrowser.open(URL)
    timer = threading.Timer(1.5, _open)
    timer.daemon = True
    timer.start()


def start_server() -> None:
    """Start uvicorn on the backend app."""
    try:
        import uvicorn
    except ImportError:
        print("[ERROR] uvicorn not installed. Run: pip install -r backend/requirements.txt")
        sys.exit(1)

    print(f"[OK]    Starting LightOCR at {URL}")
    print("        Press Ctrl+C to stop.\n")

    open_browser()

    uvicorn.run(
        "backend.app.main:app",
        host=HOST,
        port=PORT,
        log_level="info",
    )


def main() -> None:
    print("=" * 50)
    print("  LightOCR")
    print("  Local OCR -- PDF and images to Markdown")
    print("=" * 50)
    print()

    check_python_version()

    os.chdir(str(PROJECT_ROOT))

    install_backend_deps()
    build_frontend()

    print()
    start_server()


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("\n[INFO]  Shutting down. Goodbye.")
        sys.exit(0)
