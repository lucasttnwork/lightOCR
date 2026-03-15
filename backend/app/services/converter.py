"""
converter.py — Convert PDF/PNG/JPG/TIFF/BMP/WebP/HEIC to a list of PNGs.
"""

from pathlib import Path

import fitz  # PyMuPDF
from PIL import Image, ImageSequence

from backend.app.config import DEFAULT_DPI, MAX_IMAGE_DIMENSION

# Optional HEIC support
try:
    from pillow_heif import register_heif_opener
    register_heif_opener()
    HEIC_SUPPORTED = True
except ImportError:
    HEIC_SUPPORTED = False

IMAGE_EXTENSIONS = {".png", ".jpg", ".jpeg", ".bmp", ".webp", ".heic", ".heif"}
TIFF_EXTENSIONS = {".tif", ".tiff"}
PDF_EXTENSIONS = {".pdf"}


def _clamp_dimensions(img: Image.Image) -> Image.Image:
    """Resize proportionally if any dimension exceeds MAX_IMAGE_DIMENSION."""
    w, h = img.size
    if w <= MAX_IMAGE_DIMENSION and h <= MAX_IMAGE_DIMENSION:
        return img
    scale = min(MAX_IMAGE_DIMENSION / w, MAX_IMAGE_DIMENSION / h)
    new_w = round(w * scale)
    new_h = round(h * scale)
    return img.resize((new_w, new_h), Image.LANCZOS)


def _pdf_to_images(pdf_path: Path, output_dir: Path, dpi: int) -> list[Path]:
    """Render each PDF page to PNG via PyMuPDF."""
    scale = dpi / 72
    mat = fitz.Matrix(scale, scale)
    doc = fitz.open(pdf_path)

    output_dir.mkdir(parents=True, exist_ok=True)
    paths: list[Path] = []

    for i, page in enumerate(doc):
        pix = page.get_pixmap(matrix=mat)
        dest = output_dir / f"page_{i + 1:03d}.png"
        pix.save(dest)
        paths.append(dest)

    return paths


def _tiff_to_images(tiff_path: Path, output_dir: Path) -> list[Path]:
    """Extract each frame from a multi-page TIFF."""
    output_dir.mkdir(parents=True, exist_ok=True)
    paths: list[Path] = []

    img = Image.open(tiff_path)
    for i, frame in enumerate(ImageSequence.Iterator(img)):
        frame = frame.convert("RGB")
        frame = _clamp_dimensions(frame)
        dest = output_dir / f"page_{i + 1:03d}.png"
        frame.save(dest, "PNG")
        paths.append(dest)

    return paths


def _single_image_to_png(image_path: Path, output_dir: Path) -> list[Path]:
    """Convert a single image to PNG, clamping dimensions."""
    output_dir.mkdir(parents=True, exist_ok=True)

    ext = image_path.suffix.lower()
    if ext in {".heic", ".heif"} and not HEIC_SUPPORTED:
        raise ValueError(
            f"HEIC support not available. Install pillow-heif: pip install pillow-heif"
        )

    img = Image.open(image_path).convert("RGB")
    img = _clamp_dimensions(img)
    dest = output_dir / "page_001.png"
    img.save(dest, "PNG")
    return [dest]


def convert_to_images(
    file_path: Path,
    output_dir: Path,
    dpi: int = DEFAULT_DPI,
) -> list[Path]:
    """
    Convert any supported file to a list of PNG images.

    Supported formats: PDF, PNG, JPG, JPEG, BMP, WebP, HEIC, TIFF.
    Returns list of output PNG paths, sorted by page number.
    """
    ext = file_path.suffix.lower()

    if ext in PDF_EXTENSIONS:
        return _pdf_to_images(file_path, output_dir, dpi)
    elif ext in TIFF_EXTENSIONS:
        return _tiff_to_images(file_path, output_dir)
    elif ext in IMAGE_EXTENSIONS:
        return _single_image_to_png(file_path, output_dir)
    else:
        raise ValueError(f"Unsupported file format: {ext}")
