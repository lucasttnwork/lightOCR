# LightOCR

Local OCR. PDF and images to Markdown. No cloud, no API keys.

LightOCR runs the [LightOnOCR-2-1B](https://huggingface.co/LightOn/LightOnOCR-2-1B) model locally via llama.cpp. Upload a document through the web UI or use the CLI, and get clean Markdown output with tables, lists, and formatting preserved.

---

## Features

- PDF and image OCR with structured Markdown output
- Web UI with drag-and-drop upload, real-time progress, and live preview
- CLI for scripting and batch processing
- Automatic model and binary download on first run
- GPU acceleration: macOS Metal, NVIDIA CUDA, or CPU fallback
- No external API calls -- everything runs on your machine

## Quick Start

```bash
python start.py
```

This will:
1. Install Python dependencies
2. Build the frontend (if Node.js is available)
3. Start the server at http://localhost:8000
4. Open your browser automatically

On first use, the app downloads the model files (~1.5 GB) and the llama.cpp binary.

## Requirements

- **Python 3.10+**
- **Node.js 18+** (only needed for frontend development; the production build is served by the backend)

## Supported Formats

| Type   | Formats                              |
|--------|--------------------------------------|
| PDF    | `.pdf` (rasterized at configurable DPI) |
| Images | `.png`, `.jpg`, `.jpeg`, `.tiff`, `.bmp`, `.webp`, `.heic` |

## GPU Support

LightOCR detects your hardware automatically:

| Platform         | Backend | Notes                          |
|------------------|---------|--------------------------------|
| macOS (Apple Silicon) | Metal   | Full GPU offload               |
| macOS (Intel + Metal) | Metal   | Full GPU offload               |
| Linux / Windows (NVIDIA) | CUDA  | Full GPU offload               |
| Other            | CPU     | Slower, but fully functional   |

## CLI Usage

```bash
python backend/ocr_cli.py document.pdf
python backend/ocr_cli.py photo.png --dpi 300
python backend/ocr_cli.py scan.pdf --out result.md --cpu
```

Options:
- `--dpi N` -- DPI for PDF rasterization (default: 200)
- `--out FILE` -- Write output to file instead of stdout
- `--cpu` -- Force CPU inference (skip GPU detection)

## Development

```bash
# Install all dependencies
make install

# Run backend + frontend dev servers with hot reload
make dev

# Or run them separately
make backend
make frontend

# Build frontend for production
make build

# Lint
make lint
```

## Architecture

```
LightOCR/
  backend/
    app/
      main.py          -- FastAPI application
      config.py         -- Settings and GPU detection
      routers/          -- API endpoints
      services/         -- OCR engine, model management
      schemas/          -- Pydantic models
      ws/               -- WebSocket handlers
    ocr_cli.py          -- CLI entry point
    requirements.txt
  frontend/
    src/                -- React + TypeScript UI
    dist/               -- Production build (generated)
  data/
    models/             -- GGUF model files (downloaded)
    bin/                -- llama.cpp binary (downloaded)
  start.py              -- One-command launcher
```

## License

MIT
