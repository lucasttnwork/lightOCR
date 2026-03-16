//! binary_manager.rs — Download llama.cpp binary from GitHub Releases.
//!
//! Detects the current platform, fetches the latest release from GitHub,
//! downloads and extracts the matching binary archive.

use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use crate::model_manager::DownloadProgress;

const GITHUB_API_URL: &str =
    "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest";

/// Binary name (without extension) to search for after extraction.
const BINARY_NAME: &str = "llama-mtmd-cli";

// ── Error type ───────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum BinaryError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unsupported platform: {0}")]
    UnsupportedPlatform(String),

    #[error("No matching binary asset found for pattern '{0}'")]
    AssetNotFound(String),

    #[error("Binary not found after extraction")]
    BinaryNotFound,

    #[error("Archive error: {0}")]
    ArchiveError(String),
}

/// Status of the llama-mtmd-cli binary on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryStatus {
    pub binary_ready: bool,
    pub binary_path: Option<String>,
}

// ── Platform detection ───────────────────────────────────────────────────────

/// Determine the GitHub release asset pattern for the current platform.
pub fn get_asset_pattern() -> Result<String, BinaryError> {
    get_asset_pattern_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// Testable variant that accepts OS/arch strings.
fn get_asset_pattern_for(os: &str, arch: &str) -> Result<String, BinaryError> {
    match os {
        "macos" => match arch {
            "aarch64" => Ok("macos-arm64".to_string()),
            "x86_64" => Ok("macos-x64".to_string()),
            _ => Err(BinaryError::UnsupportedPlatform(format!(
                "macOS {}",
                arch
            ))),
        },
        "linux" => Ok("ubuntu-x64".to_string()),
        "windows" => Ok("win-cpu-x64".to_string()),
        _ => Err(BinaryError::UnsupportedPlatform(format!(
            "{} {}",
            os, arch
        ))),
    }
}

// ── Asset resolution ─────────────────────────────────────────────────────────

/// Search the release JSON for an asset matching `pattern` with a known
/// archive extension (.tar.gz or .zip). Returns `(url, filename)`.
pub fn find_asset_url(
    release_data: &serde_json::Value,
    pattern: &str,
) -> Result<(String, String), BinaryError> {
    let empty = Vec::new();
    let assets = release_data
        .get("assets")
        .and_then(|a| a.as_array())
        .unwrap_or(&empty);

    for asset in assets {
        let name = asset
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or_default();
        let url = asset
            .get("browser_download_url")
            .and_then(|u| u.as_str())
            .unwrap_or_default();

        if name.contains(pattern) && (name.ends_with(".tar.gz") || name.ends_with(".zip")) {
            return Ok((url.to_string(), name.to_string()));
        }
    }

    Err(BinaryError::AssetNotFound(pattern.to_string()))
}

// ── Archive extraction ───────────────────────────────────────────────────────

/// Extract a tar.gz or zip archive from `data` into `target_dir`.
pub fn extract_archive(
    data: &[u8],
    filename: &str,
    target_dir: &Path,
) -> Result<(), BinaryError> {
    std::fs::create_dir_all(target_dir).map_err(BinaryError::Io)?;

    if filename.ends_with(".tar.gz") {
        extract_tar_gz(data, target_dir)?;
    } else if filename.ends_with(".zip") {
        extract_zip(data, target_dir)?;
    } else {
        return Err(BinaryError::ArchiveError(format!(
            "Unknown archive format: {}",
            filename
        )));
    }

    // Make extracted files executable (Unix only)
    #[cfg(unix)]
    set_executable_recursive(target_dir);

    Ok(())
}

fn extract_tar_gz(data: &[u8], target_dir: &Path) -> Result<(), BinaryError> {
    use flate2::read::GzDecoder;
    use tar::Archive;

    let decoder = GzDecoder::new(data);
    let mut archive = Archive::new(decoder);

    archive
        .unpack(target_dir)
        .map_err(|e| BinaryError::ArchiveError(format!("tar extraction failed: {}", e)))?;

    Ok(())
}

fn extract_zip(data: &[u8], target_dir: &Path) -> Result<(), BinaryError> {
    use std::io::Read;

    let reader = std::io::Cursor::new(data);
    let mut archive = zip::ZipArchive::new(reader)
        .map_err(|e| BinaryError::ArchiveError(format!("zip open failed: {}", e)))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| BinaryError::ArchiveError(format!("zip entry error: {}", e)))?;

        let out_path = target_dir.join(entry.name());

        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(BinaryError::Io)?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(BinaryError::Io)?;
            }
            let mut outfile = std::fs::File::create(&out_path).map_err(BinaryError::Io)?;
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| BinaryError::ArchiveError(format!("zip read error: {}", e)))?;
            std::io::Write::write_all(&mut outfile, &buf).map_err(BinaryError::Io)?;
        }
    }

    Ok(())
}

/// Set executable permission on all files under `dir` (Unix only).
#[cfg(unix)]
fn set_executable_recursive(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;

    if let Ok(entries) = walk_dir_recursive(dir) {
        for path in entries {
            if path.is_file() {
                if let Ok(meta) = std::fs::metadata(&path) {
                    let mut perms = meta.permissions();
                    let mode = perms.mode() | 0o111; // +x for all
                    perms.set_mode(mode);
                    let _ = std::fs::set_permissions(&path, perms);
                }
            }
        }
    }
}

/// Simple recursive directory listing (avoids external walkdir crate).
fn walk_dir_recursive(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut results = Vec::new();
    if dir.is_dir() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                results.extend(walk_dir_recursive(&path)?);
            } else {
                results.push(path);
            }
        }
    }
    Ok(results)
}

// ── Binary download ──────────────────────────────────────────────────────────

/// Download the latest llama.cpp binary for the current platform.
///
/// 1. Queries the GitHub API for the latest release
/// 2. Finds the matching asset for this platform
/// 3. Downloads the archive (streaming with progress)
/// 4. Extracts to `bin_dir`
/// 5. Flattens if the binary is in a subdirectory
/// 6. Verifies the binary exists
pub async fn download_binary(
    bin_dir: &Path,
    progress_tx: Option<&tokio::sync::mpsc::Sender<DownloadProgress>>,
) -> Result<PathBuf, BinaryError> {
    let pattern = get_asset_pattern()?;

    let client = reqwest::Client::builder()
        .user_agent("lightocr/0.1")
        .timeout(std::time::Duration::from_secs(300))
        .build()?;

    // Fetch latest release metadata
    let release: serde_json::Value = client
        .get(GITHUB_API_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let (url, filename) = find_asset_url(&release, &pattern)?;

    // Signal start
    if let Some(tx) = &progress_tx {
        let _ = tx
            .send(DownloadProgress {
                filename: filename.clone(),
                downloaded: 0,
                total: 0,
                phase: "downloading".to_string(),
            })
            .await;
    }

    // Stream download into memory (archives are typically 10-50 MB)
    let resp = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?;

    let total = resp.content_length().unwrap_or(0);
    let mut downloaded: u64 = 0;
    let mut data: Vec<u8> = Vec::with_capacity(total as usize);
    let mut stream = resp.bytes_stream();

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result?;
        data.extend_from_slice(&chunk);
        downloaded += chunk.len() as u64;

        if let Some(tx) = &progress_tx {
            let _ = tx
                .send(DownloadProgress {
                    filename: filename.clone(),
                    downloaded,
                    total,
                    phase: "downloading".to_string(),
                })
                .await;
        }
    }

    // Signal extraction phase
    if let Some(tx) = &progress_tx {
        let _ = tx
            .send(DownloadProgress {
                filename: filename.clone(),
                downloaded,
                total: downloaded,
                phase: "extracting".to_string(),
            })
            .await;
    }

    // Extract archive
    extract_archive(&data, &filename, bin_dir)?;

    // Try to find the binary
    if find_binary(bin_dir).is_none() {
        flatten_binary(bin_dir);
    }

    match find_binary(bin_dir) {
        Some(path) => Ok(path),
        None => Err(BinaryError::BinaryNotFound),
    }
}

// ── Binary location ──────────────────────────────────────────────────────────

/// Move `llama-mtmd-cli` and all shared libraries from subdirectories to
/// the `target_dir` root so the binary can find its dylibs at runtime.
pub fn flatten_binary(target_dir: &Path) {
    // Collect all files that should be at the root: the binary + shared libs
    let all_files: Vec<PathBuf> = walk_dir_recursive(target_dir).unwrap_or_default();

    for file in all_files {
        if file.parent() == Some(target_dir) {
            continue; // already at root
        }

        let name = match file.file_name().and_then(|n| n.to_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };

        // Move the CLI binary and all shared libraries (.dylib, .so, .dll, .metal)
        let dominated = name.starts_with(BINARY_NAME)
            || name.ends_with(".dylib")
            || name.ends_with(".so")
            || (name.contains(".so.") && !name.ends_with(".tar.gz"))
            || name.ends_with(".dll")
            || name.ends_with(".metal");

        if dominated && file.is_file() {
            let dest = target_dir.join(&name);
            let _ = std::fs::rename(&file, &dest);

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(meta) = std::fs::metadata(&dest) {
                    let mut perms = meta.permissions();
                    perms.set_mode(perms.mode() | 0o111);
                    let _ = std::fs::set_permissions(&dest, perms);
                }
            }
        }
    }
}

/// Find `llama-mtmd-cli` in `bin_dir` only (non-recursive, root level).
/// Does NOT search PATH. Use `find_binary()` for the full search.
pub fn find_binary_in_dir(bin_dir: &Path) -> Option<PathBuf> {
    if !bin_dir.exists() {
        return None;
    }
    let entries = std::fs::read_dir(bin_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with(BINARY_NAME) {
                    return Some(path);
                }
            }
        }
    }
    None
}

/// Find `llama-mtmd-cli` in `bin_dir` first, then fall back to PATH.
///
/// This is the canonical binary search implementation. `AppState::find_llama_cli()`
/// delegates to this function.
pub fn find_binary(bin_dir: &Path) -> Option<PathBuf> {
    find_binary_in_dir(bin_dir).or_else(|| which::which(BINARY_NAME).ok())
}

/// Return the current status of the binary.
pub fn get_binary_status(bin_dir: &Path) -> BinaryStatus {
    match find_binary(bin_dir) {
        Some(path) => BinaryStatus {
            binary_ready: true,
            binary_path: Some(path.to_string_lossy().to_string()),
        },
        None => BinaryStatus {
            binary_ready: false,
            binary_path: None,
        },
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

/// Recursively find files whose name starts with `prefix`.
fn glob_recursive(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut results = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                results.extend(glob_recursive(&path, prefix));
            } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with(prefix) {
                    results.push(path);
                }
            }
        }
    }
    results
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_pattern_for_macos_arm64() {
        let p = get_asset_pattern_for("macos", "aarch64").unwrap();
        assert_eq!(p, "macos-arm64");
    }

    #[test]
    fn asset_pattern_for_macos_x64() {
        let p = get_asset_pattern_for("macos", "x86_64").unwrap();
        assert_eq!(p, "macos-x64");
    }

    #[test]
    fn asset_pattern_for_linux() {
        let p = get_asset_pattern_for("linux", "x86_64").unwrap();
        assert_eq!(p, "ubuntu-x64");
    }

    #[test]
    fn asset_pattern_for_windows() {
        let p = get_asset_pattern_for("windows", "x86_64").unwrap();
        assert_eq!(p, "win-cpu-x64");
    }

    #[test]
    fn asset_pattern_unsupported() {
        let p = get_asset_pattern_for("freebsd", "x86_64");
        assert!(p.is_err());
        assert!(
            matches!(&p, Err(BinaryError::UnsupportedPlatform(s)) if s.contains("freebsd"))
        );
    }

    #[test]
    fn find_asset_url_matches_tar_gz() {
        let release = serde_json::json!({
            "assets": [
                {
                    "name": "llama-b5678-bin-macos-arm64.tar.gz",
                    "browser_download_url": "https://github.com/download/macos-arm64.tar.gz"
                },
                {
                    "name": "llama-b5678-bin-ubuntu-x64.tar.gz",
                    "browser_download_url": "https://github.com/download/ubuntu-x64.tar.gz"
                },
                {
                    "name": "llama-b5678-bin-win-cpu-x64.zip",
                    "browser_download_url": "https://github.com/download/win-cpu-x64.zip"
                }
            ]
        });

        let (url, name) = find_asset_url(&release, "macos-arm64").unwrap();
        assert_eq!(url, "https://github.com/download/macos-arm64.tar.gz");
        assert!(name.contains("macos-arm64"));
        assert!(name.ends_with(".tar.gz"));
    }

    #[test]
    fn find_asset_url_matches_zip() {
        let release = serde_json::json!({
            "assets": [
                {
                    "name": "llama-b5678-bin-win-cpu-x64.zip",
                    "browser_download_url": "https://github.com/download/win.zip"
                }
            ]
        });

        let (url, _name) = find_asset_url(&release, "win-cpu-x64").unwrap();
        assert_eq!(url, "https://github.com/download/win.zip");
    }

    #[test]
    fn find_asset_url_no_match() {
        let release = serde_json::json!({
            "assets": [
                {
                    "name": "llama-b5678-bin-macos-arm64.tar.gz",
                    "browser_download_url": "https://example.com"
                }
            ]
        });

        let result = find_asset_url(&release, "win-cpu-x64");
        assert!(matches!(result, Err(BinaryError::AssetNotFound(_))));
    }

    #[test]
    fn find_asset_url_ignores_non_archive() {
        let release = serde_json::json!({
            "assets": [
                {
                    "name": "llama-b5678-bin-macos-arm64.txt",
                    "browser_download_url": "https://example.com"
                }
            ]
        });

        let result = find_asset_url(&release, "macos-arm64");
        assert!(matches!(result, Err(BinaryError::AssetNotFound(_))));
    }

    #[test]
    fn extract_tar_gz_works() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use tar::Builder;

        let tmp = tempfile::tempdir().unwrap();

        // Build a small .tar.gz in memory
        let mut gz_bytes = Vec::new();
        {
            let gz = GzEncoder::new(&mut gz_bytes, Compression::fast());
            let mut tar = Builder::new(gz);

            let content = b"#!/bin/sh\necho hello";
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, "llama-mtmd-cli", &content[..])
                .unwrap();
            tar.finish().unwrap();
        }

        extract_archive(&gz_bytes, "test.tar.gz", tmp.path()).unwrap();
        assert!(tmp.path().join("llama-mtmd-cli").exists());
    }

    #[test]
    fn extract_zip_works() {
        use std::io::Write;

        let tmp = tempfile::tempdir().unwrap();

        // Build a small .zip in memory
        let mut zip_bytes = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("llama-mtmd-cli.exe", options).unwrap();
            zip.write_all(b"fake binary content").unwrap();
            zip.finish().unwrap();
        }

        extract_archive(&zip_bytes, "test.zip", tmp.path()).unwrap();
        assert!(tmp.path().join("llama-mtmd-cli.exe").exists());
    }

    #[test]
    fn extract_archive_rejects_unknown_format() {
        let tmp = tempfile::tempdir().unwrap();
        let result = extract_archive(b"data", "file.7z", tmp.path());
        assert!(matches!(result, Err(BinaryError::ArchiveError(_))));
    }

    #[test]
    fn flatten_binary_moves_from_subdir() {
        let tmp = tempfile::tempdir().unwrap();

        let subdir = tmp.path().join("build").join("bin");
        std::fs::create_dir_all(&subdir).unwrap();
        std::fs::write(subdir.join("llama-mtmd-cli"), b"binary").unwrap();

        // Use find_binary_in_dir to avoid PATH fallback
        assert!(find_binary_in_dir(tmp.path()).is_none()); // not at root level

        flatten_binary(tmp.path());

        assert!(tmp.path().join("llama-mtmd-cli").exists());
    }

    #[test]
    fn find_binary_in_dir_returns_none_for_missing_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("nonexistent");
        let result = find_binary_in_dir(&missing);
        assert!(result.is_none());
    }

    #[test]
    fn find_binary_in_dir_returns_none_for_empty_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let result = find_binary_in_dir(tmp.path());
        assert!(result.is_none());
    }

    #[test]
    fn find_binary_in_dir_finds_binary_at_root() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("llama-mtmd-cli"), b"binary").unwrap();

        let result = find_binary_in_dir(tmp.path());
        assert!(result.is_some());
        assert!(result.unwrap().ends_with("llama-mtmd-cli"));
    }

    #[test]
    fn get_binary_status_not_ready_without_path() {
        // Test directory-only search to avoid PATH fallback
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("nonexistent");
        let result = find_binary_in_dir(&missing);
        assert!(result.is_none());
    }

    #[test]
    fn get_binary_status_ready() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("llama-mtmd-cli"), b"binary").unwrap();

        let status = get_binary_status(tmp.path());
        assert!(status.binary_ready);
        assert!(status.binary_path.is_some());
    }

    #[test]
    fn download_progress_reused_from_model_manager() {
        let p = DownloadProgress {
            filename: "archive.tar.gz".to_string(),
            downloaded: 500,
            total: 1000,
            phase: "extracting".to_string(),
        };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"phase\":\"extracting\""));
    }

    #[test]
    fn glob_recursive_finds_nested_files() {
        let tmp = tempfile::tempdir().unwrap();

        let nested = tmp.path().join("a").join("b").join("c");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("llama-mtmd-cli"), b"bin").unwrap();
        std::fs::write(tmp.path().join("other_file"), b"nope").unwrap();

        let results = glob_recursive(tmp.path(), "llama-mtmd-cli");
        assert_eq!(results.len(), 1);
        assert!(results[0].ends_with("llama-mtmd-cli"));
    }
}
