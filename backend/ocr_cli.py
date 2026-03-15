#!/usr/bin/env python3
"""
ocr_cli.py — CLI wrapper for LightOCR services.

Usage:
    python3 -m backend.ocr_cli <file> [--dpi 200] [--out output.md]

Supported formats: PDF, PNG, JPG, TIFF, BMP, WebP, HEIC.
"""

import argparse
import sys
from pathlib import Path

# Ensure the project root is importable
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from backend.app.config import DEFAULT_DPI, THUMB_WIDTH, models_ready, binary_ready, get_model_path, LEGACY_MODELS_DIR
from backend.app.services.converter import convert_to_images
from backend.app.services.markdown_builder import build_page_section, build_page_error_section, write_markdown
from backend.app.services.ocr_engine import run_ocr


def _build_combined_thumbnail(image_paths: list[Path], out_path: Path, thumb_w: int) -> None:
    """Stack all pages into a combined thumbnail."""
    from PIL import Image

    GAP = 8
    imgs = [Image.open(p).convert("RGB") for p in image_paths]
    scale = thumb_w / max(img.width for img in imgs)
    resized = [img.resize((thumb_w, round(img.height * scale)), Image.LANCZOS) for img in imgs]

    total_h = sum(r.height for r in resized) + GAP * (len(resized) - 1)
    canvas = Image.new("RGB", (thumb_w, total_h), (240, 240, 240))

    y = 0
    for r in resized:
        canvas.paste(r, (0, y))
        y += r.height + GAP

    canvas.save(str(out_path), optimize=True)
    print(f"      combined.png: {thumb_w}x{total_h}px")


def main() -> None:
    parser = argparse.ArgumentParser(description="File -> Markdown via LightOnOCR")
    parser.add_argument("file", help="Path to PDF, image, or TIFF file")
    parser.add_argument("--dpi", type=int, default=DEFAULT_DPI, help=f"Render DPI (default: {DEFAULT_DPI})")
    parser.add_argument("--out", help="Output markdown path (default: <file>.md)")
    args = parser.parse_args()

    file_path = Path(args.file).resolve()
    out_path = Path(args.out).resolve() if args.out else file_path.with_suffix(".md")
    pages_dir = file_path.parent / "pages"

    if not file_path.exists():
        print(f"Error: file not found: {file_path}", file=sys.stderr)
        sys.exit(1)

    if not models_ready():
        print(f"Error: models not found.", file=sys.stderr)
        print(f"  Searched: data/models/ and {LEGACY_MODELS_DIR}", file=sys.stderr)
        sys.exit(1)

    if not binary_ready():
        print(f"Error: llama-mtmd-cli not found in data/bin/ or PATH.", file=sys.stderr)
        sys.exit(1)

    # 1. Convert to images
    print(f"[1/3] Converting {file_path.name}...")
    image_paths = convert_to_images(file_path, pages_dir, args.dpi)
    print(f"      {len(image_paths)} page(s) rendered at {args.dpi} DPI")

    # 2. Combined thumbnail
    print("[2/3] Generating combined.png...")
    try:
        _build_combined_thumbnail(image_paths, pages_dir / "combined.png", THUMB_WIDTH)
    except Exception as e:
        print(f"      Warning: could not generate combined.png -- {e}")

    # 3. OCR page by page
    print(f"[3/3] Running OCR on {len(image_paths)} page(s)...")
    sections: list[str] = []

    for i, img_path in enumerate(image_paths, 1):
        print(f"      -> page {i}/{len(image_paths)}: {img_path.name}", end="", flush=True)
        try:
            text = run_ocr(img_path)
            sections.append(build_page_section(i, text))
            print(" done")
        except RuntimeError as e:
            sections.append(build_page_error_section(i, str(e)))
            print(f" FAILED: {e}")

    # 4. Write markdown
    write_markdown(out_path, file_path.name, len(image_paths), sections)
    print(f"\nDone. Markdown saved to: {out_path}")


if __name__ == "__main__":
    main()
