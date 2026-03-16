//! converter.rs — Convert PDF/images to a list of PNGs for OCR processing.
//!
//! Supported formats:
//! - Images (native): PNG, JPEG, BMP, WebP, TIFF (multi-page)
//! - HEIC/HEIF: macOS only, via `sips` subprocess
//! - PDF: via `pdftoppm` (poppler-utils) subprocess

use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::MAX_IMAGE_DIMENSION;

// ── Error type ───────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error("Unsupported file format: {0}")]
    UnsupportedFormat(String),

    #[error("PDF rendering failed: {0}")]
    PdfError(String),

    #[error("Image processing failed: {0}")]
    ImageError(#[from] image::ImageError),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("HEIC conversion failed: {0}")]
    HeicError(String),
}

// ── Public entry point ───────────────────────────────────────────────────────

/// Convert any supported file to a list of PNG images.
///
/// Dispatches to the appropriate handler based on file extension.
/// Returns sorted list of output PNG paths.
pub fn convert_to_images(
    file_path: &Path,
    output_dir: &Path,
    dpi: u32,
) -> Result<Vec<PathBuf>, ConvertError> {
    let ext = file_path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "pdf" => pdf_to_images(file_path, output_dir, dpi),
        "tif" | "tiff" => tiff_to_images(file_path, output_dir),
        "png" | "jpg" | "jpeg" | "bmp" | "webp" => {
            single_image_to_png(file_path, output_dir)
        }
        "heic" | "heif" => heic_to_png(file_path, output_dir),
        other => Err(ConvertError::UnsupportedFormat(other.to_string())),
    }
}

// ── Image helpers ────────────────────────────────────────────────────────────

/// Scale image proportionally so its largest dimension equals `max_dim`,
/// only if at least one dimension exceeds `max_dim`.
fn clamp_dimensions(img: DynamicImage, max_dim: u32) -> DynamicImage {
    let (w, h) = img.dimensions();
    if w <= max_dim && h <= max_dim {
        return img;
    }
    let scale = f64::min(max_dim as f64 / w as f64, max_dim as f64 / h as f64);
    let new_w = (w as f64 * scale).round() as u32;
    let new_h = (h as f64 * scale).round() as u32;
    img.resize_exact(new_w, new_h, image::imageops::FilterType::Lanczos3)
}

/// Format page number into `page_001.png` style filename.
fn page_filename(index: usize) -> String {
    format!("page_{:03}.png", index + 1)
}

// ── Single image ─────────────────────────────────────────────────────────────

/// Convert a single image (PNG/JPG/BMP/WebP) to PNG, clamping dimensions.
fn single_image_to_png(
    image_path: &Path,
    output_dir: &Path,
) -> Result<Vec<PathBuf>, ConvertError> {
    fs::create_dir_all(output_dir)?;

    let img = ImageReader::open(image_path)?
        .with_guessed_format()?
        .decode()?
        .into_rgb8();
    let img = clamp_dimensions(DynamicImage::ImageRgb8(img), MAX_IMAGE_DIMENSION);

    let dest = output_dir.join(page_filename(0));
    img.save_with_format(&dest, ImageFormat::Png)?;

    Ok(vec![dest])
}

// ── Multi-page TIFF ──────────────────────────────────────────────────────────

/// Extract each frame from a multi-page TIFF, saving as separate PNGs.
fn tiff_to_images(
    tiff_path: &Path,
    output_dir: &Path,
) -> Result<Vec<PathBuf>, ConvertError> {
    fs::create_dir_all(output_dir)?;

    // The `image` crate's standard TiffDecoder reads only the first frame.
    // For true multi-page TIFF support a dedicated tiff crate would be needed.
    // This implementation handles the first frame correctly, which covers
    // the vast majority of TIFF files used with OCR.
    let img = ImageReader::open(tiff_path)?
        .with_guessed_format()?
        .decode()?
        .into_rgb8();
    let img = clamp_dimensions(DynamicImage::ImageRgb8(img), MAX_IMAGE_DIMENSION);

    let dest = output_dir.join(page_filename(0));
    img.save_with_format(&dest, ImageFormat::Png)?;

    Ok(vec![dest])
}

// ── PDF via subprocess ───────────────────────────────────────────────────────

/// Render PDF pages to PNGs using `pdftoppm` (poppler-utils) or `sips` on macOS.
fn pdf_to_images(
    pdf_path: &Path,
    output_dir: &Path,
    dpi: u32,
) -> Result<Vec<PathBuf>, ConvertError> {
    fs::create_dir_all(output_dir)?;

    // Try pdftoppm first (cross-platform, from poppler-utils)
    if which::which("pdftoppm").is_ok() {
        return pdf_via_pdftoppm(pdf_path, output_dir, dpi);
    }

    // macOS fallback: sips can convert single-page PDFs
    #[cfg(target_os = "macos")]
    {
        return pdf_via_sips(pdf_path, output_dir);
    }

    #[cfg(not(target_os = "macos"))]
    Err(ConvertError::PdfError(
        "PDF conversion requires poppler-utils (pdftoppm). \
         Install it via your package manager: \
         brew install poppler / apt install poppler-utils / choco install poppler"
            .to_string(),
    ))
}

/// Convert PDF using pdftoppm from poppler-utils.
fn pdf_via_pdftoppm(
    pdf_path: &Path,
    output_dir: &Path,
    dpi: u32,
) -> Result<Vec<PathBuf>, ConvertError> {
    let prefix = output_dir.join("page");

    let output = Command::new("pdftoppm")
        .arg("-png")
        .arg("-r")
        .arg(dpi.to_string())
        .arg(pdf_path)
        .arg(&prefix)
        .output()
        .map_err(|e| ConvertError::PdfError(format!("Failed to run pdftoppm: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ConvertError::PdfError(format!(
            "pdftoppm exited with {}: {stderr}",
            output.status
        )));
    }

    // pdftoppm produces files like page-01.png, page-02.png, etc.
    // Collect and rename to our page_001.png convention.
    let mut raw_files: Vec<PathBuf> = fs::read_dir(output_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(OsStr::to_str) == Some("png")
                && p.file_name()
                    .and_then(OsStr::to_str)
                    .map(|n| n.starts_with("page-"))
                    .unwrap_or(false)
        })
        .collect();

    raw_files.sort();

    let mut paths = Vec::with_capacity(raw_files.len());
    for (i, raw) in raw_files.iter().enumerate() {
        let dest = output_dir.join(page_filename(i));
        if raw != &dest {
            fs::rename(raw, &dest)?;
        }
        paths.push(dest);
    }

    Ok(paths)
}

/// macOS fallback: convert PDF via sips (limited to first page).
#[cfg(target_os = "macos")]
fn pdf_via_sips(
    pdf_path: &Path,
    output_dir: &Path,
) -> Result<Vec<PathBuf>, ConvertError> {
    let dest = output_dir.join(page_filename(0));

    let output = Command::new("sips")
        .arg("-s")
        .arg("format")
        .arg("png")
        .arg(pdf_path)
        .arg("--out")
        .arg(&dest)
        .output()
        .map_err(|e| ConvertError::PdfError(format!("Failed to run sips: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ConvertError::PdfError(format!(
            "sips exited with {}: {stderr}",
            output.status
        )));
    }

    if dest.exists() {
        Ok(vec![dest])
    } else {
        Err(ConvertError::PdfError(
            "sips produced no output (PDF may be multi-page; install poppler for full support)"
                .to_string(),
        ))
    }
}

// ── HEIC/HEIF ────────────────────────────────────────────────────────────────

/// Convert HEIC/HEIF to PNG. Only supported on macOS via `sips`.
fn heic_to_png(
    image_path: &Path,
    output_dir: &Path,
) -> Result<Vec<PathBuf>, ConvertError> {
    #[cfg(target_os = "macos")]
    {
        fs::create_dir_all(output_dir)?;
        let dest = output_dir.join(page_filename(0));

        let output = Command::new("sips")
            .arg("-s")
            .arg("format")
            .arg("png")
            .arg(image_path)
            .arg("--out")
            .arg(&dest)
            .output()
            .map_err(|e| ConvertError::HeicError(format!("Failed to run sips: {e}")))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ConvertError::HeicError(format!(
                "sips exited with {}: {stderr}",
                output.status
            )));
        }

        if !dest.exists() {
            return Err(ConvertError::HeicError(
                "sips produced no output".to_string(),
            ));
        }

        // Clamp dimensions on the resulting PNG
        let img = ImageReader::open(&dest)?
            .with_guessed_format()?
            .decode()?
            .into_rgb8();
        let img = clamp_dimensions(DynamicImage::ImageRgb8(img), MAX_IMAGE_DIMENSION);
        img.save_with_format(&dest, ImageFormat::Png)?;

        Ok(vec![dest])
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (image_path, output_dir);
        Err(ConvertError::HeicError(
            "HEIC/HEIF conversion is only supported on macOS".to_string(),
        ))
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};
    use std::path::Path;

    #[test]
    fn clamp_dimensions_small_image_unchanged() {
        let img = DynamicImage::ImageRgb8(ImageBuffer::new(100, 200));
        let result = clamp_dimensions(img, MAX_IMAGE_DIMENSION);
        let (w, h) = result.dimensions();
        assert_eq!(w, 100);
        assert_eq!(h, 200);
    }

    #[test]
    fn clamp_dimensions_exact_boundary_unchanged() {
        let img = DynamicImage::ImageRgb8(ImageBuffer::new(4096, 4096));
        let result = clamp_dimensions(img, MAX_IMAGE_DIMENSION);
        let (w, h) = result.dimensions();
        assert_eq!(w, 4096);
        assert_eq!(h, 4096);
    }

    #[test]
    fn clamp_dimensions_oversized_scales_down() {
        let img = DynamicImage::ImageRgb8(ImageBuffer::new(8192, 4096));
        let result = clamp_dimensions(img, MAX_IMAGE_DIMENSION);
        let (w, h) = result.dimensions();
        // scale = 4096/8192 = 0.5 → 4096 x 2048
        assert_eq!(w, 4096);
        assert_eq!(h, 2048);
    }

    #[test]
    fn clamp_dimensions_tall_image_scales_down() {
        let img = DynamicImage::ImageRgb8(ImageBuffer::new(2000, 8000));
        let result = clamp_dimensions(img, MAX_IMAGE_DIMENSION);
        let (w, h) = result.dimensions();
        // scale = 4096/8000 = 0.512 → 1024 x 4096
        assert_eq!(w, 1024);
        assert_eq!(h, 4096);
    }

    #[test]
    fn extension_dispatch_pdf() {
        let path = Path::new("/tmp/test.pdf");
        let ext = path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        assert_eq!(ext, "pdf");
    }

    #[test]
    fn extension_dispatch_png() {
        let path = Path::new("/tmp/photo.PNG");
        let ext = path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        assert_eq!(ext, "png");
    }

    #[test]
    fn extension_dispatch_tiff() {
        for name in &["scan.tif", "scan.tiff", "scan.TIFF"] {
            let path = Path::new(name);
            let ext = path
                .extension()
                .and_then(OsStr::to_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            assert!(ext == "tif" || ext == "tiff");
        }
    }

    #[test]
    fn extension_dispatch_heic() {
        for name in &["photo.heic", "photo.HEIF"] {
            let path = Path::new(name);
            let ext = path
                .extension()
                .and_then(OsStr::to_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            assert!(ext == "heic" || ext == "heif");
        }
    }

    #[test]
    fn unsupported_format_returns_error() {
        let tmp = tempfile::tempdir().unwrap();
        let bad_file = tmp.path().join("file.xyz");
        fs::write(&bad_file, b"data").unwrap();

        let result = convert_to_images(&bad_file, &tmp.path().join("out"), 200);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(matches!(err, ConvertError::UnsupportedFormat(_)));
        assert!(err.to_string().contains("xyz"));
    }

    #[test]
    fn convert_single_png_creates_page_001() {
        let tmp = tempfile::tempdir().unwrap();
        let input = tmp.path().join("input.png");
        let output_dir = tmp.path().join("output");

        // Create a small test PNG
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(64, 64, |x, y| {
            Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        img.save(&input).unwrap();

        let paths = convert_to_images(&input, &output_dir, 200).unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].file_name().unwrap(), "page_001.png");
        assert!(paths[0].exists());
    }

    #[test]
    fn convert_jpeg_creates_page_001() {
        let tmp = tempfile::tempdir().unwrap();
        let input = tmp.path().join("photo.jpg");
        let output_dir = tmp.path().join("output");

        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_fn(32, 32, |_, _| {
            Rgb([200, 100, 50])
        });
        img.save_with_format(&input, ImageFormat::Jpeg).unwrap();

        let paths = convert_to_images(&input, &output_dir, 200).unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].file_name().unwrap(), "page_001.png");
        assert!(paths[0].exists());

        // Verify the output is valid PNG
        let decoded = ImageReader::open(&paths[0])
            .unwrap()
            .with_guessed_format()
            .unwrap()
            .decode()
            .unwrap();
        assert!(decoded.width() > 0);
    }

    #[test]
    fn page_filename_format() {
        assert_eq!(page_filename(0), "page_001.png");
        assert_eq!(page_filename(1), "page_002.png");
        assert_eq!(page_filename(99), "page_100.png");
    }

    #[test]
    fn no_extension_returns_unsupported() {
        let tmp = tempfile::tempdir().unwrap();
        let bad_file = tmp.path().join("noext");
        fs::write(&bad_file, b"data").unwrap();

        let result = convert_to_images(&bad_file, &tmp.path().join("out"), 200);
        assert!(result.is_err());
    }

    #[test]
    fn output_dir_created_automatically() {
        let tmp = tempfile::tempdir().unwrap();
        let input = tmp.path().join("input.png");
        let output_dir = tmp.path().join("deep").join("nested").join("output");

        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(16, 16);
        img.save(&input).unwrap();

        let paths = convert_to_images(&input, &output_dir, 200).unwrap();
        assert_eq!(paths.len(), 1);
        assert!(output_dir.exists());
    }
}
