use std::path::Path;
use std::sync::Arc;

use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::Mutex;

// ── Error type ──────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    #[error("llama-mtmd-cli not found")]
    CliNotFound,
    #[error("Model not found: {0}")]
    ModelNotFound(String),
    #[error("mmproj not found: {0}")]
    MmprojNotFound(String),
    #[error("llama-mtmd-cli failed (code {code}): {stderr}")]
    ProcessFailed { code: i32, stderr: String },
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

// ── Command builder ─────────────────────────────────────────────────────────

/// Build the command-line arguments for llama-mtmd-cli.
pub fn build_cmd(
    cli_path: &Path,
    model_path: &Path,
    mmproj_path: &Path,
    image_path: &Path,
    ngl: u32,
) -> Vec<String> {
    vec![
        cli_path.to_string_lossy().into_owned(),
        "-m".into(),
        model_path.to_string_lossy().into_owned(),
        "--mmproj".into(),
        mmproj_path.to_string_lossy().into_owned(),
        "--image".into(),
        image_path.to_string_lossy().into_owned(),
        "-ngl".into(),
        ngl.to_string(),
        "-c".into(),
        "4096".into(),
        "-n".into(),
        "2048".into(),
        "--temp".into(),
        "0.2".into(),
        "--repeat-penalty".into(),
        "1.15".into(),
        "--repeat-last-n".into(),
        "128".into(),
        "-p".into(),
        " ".into(),
    ]
}

// ── Output cleaner ──────────────────────────────────────────────────────────

/// Strip the prompt echo that the model echoes at the start.
pub fn clean_output(text: &str) -> String {
    let text = text.trim();
    match text.strip_prefix(' ') {
        Some(rest) => rest.trim_start_matches('\n').to_string(),
        None => text.to_string(),
    }
}

// ── Streaming OCR ───────────────────────────────────────────────────────────

/// Execute llama-mtmd-cli and stream output chunks via the provided sender.
///
/// Returns the complete cleaned output on success.
pub async fn run_ocr_streaming(
    cli_path: &Path,
    model_path: &Path,
    mmproj_path: &Path,
    image_path: &Path,
    ngl: u32,
    on_chunk: tokio::sync::mpsc::Sender<String>,
    active_proc: Arc<Mutex<Option<tokio::process::Child>>>,
) -> Result<String, OcrError> {
    let args = build_cmd(cli_path, model_path, mmproj_path, image_path, ngl);
    // args[0] is the cli binary; the rest are arguments.
    // Set library search path so the binary can find its dylibs.
    let lib_dir = cli_path.parent().unwrap_or(Path::new("."));
    let mut child = Command::new(&args[0])
        .args(&args[1..])
        .env("DYLD_LIBRARY_PATH", lib_dir)
        .env("LD_LIBRARY_PATH", lib_dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;

    let mut stdout = child.stdout.take().expect("stdout piped");
    let mut stderr_pipe = child.stderr.take().expect("stderr piped");

    // Store the child handle so it can be killed externally.
    {
        let mut guard = active_proc.lock().await;
        *guard = Some(child);
    }

    let mut full_output = Vec::new();
    let mut utf8_buf: Vec<u8> = Vec::new();
    let mut prompt_stripped = false;
    let mut byte = [0u8; 1];

    loop {
        let n = stdout.read(&mut byte).await?;
        if n == 0 {
            break;
        }

        full_output.push(byte[0]);
        utf8_buf.push(byte[0]);

        // Attempt UTF-8 decode of accumulated buffer.
        match std::str::from_utf8(&utf8_buf) {
            Ok(text) => {
                let text = text.to_string();
                utf8_buf.clear();

                // Strip the initial prompt echo (" " followed by possible newlines).
                if !prompt_stripped {
                    let stripped = text.trim_start_matches(|c: char| c == ' ' || c == '\n');
                    if !stripped.is_empty() {
                        prompt_stripped = true;
                        let _ = on_chunk.send(stripped.to_string()).await;
                    }
                    continue;
                }

                if !text.is_empty() {
                    let _ = on_chunk.send(text).await;
                }
            }
            Err(_) => {
                // Incomplete multi-byte sequence — keep buffering up to 4 bytes.
                if utf8_buf.len() > 4 {
                    utf8_buf.clear();
                }
                continue;
            }
        }
    }

    // Read stderr before waiting (it may contain diagnostic output).
    let mut stderr_bytes = Vec::new();
    let _ = stderr_pipe.read_to_end(&mut stderr_bytes).await;

    // Wait for the process to finish and retrieve its exit status.
    let mut guard = active_proc.lock().await;
    let status = if let Some(mut child) = guard.take() {
        child.wait().await?
    } else {
        // Process was killed externally.
        return Err(OcrError::ProcessFailed {
            code: -1,
            stderr: "process was killed".into(),
        });
    };

    if !status.success() {
        let code = status.code().unwrap_or(-1);
        let stderr_text = String::from_utf8_lossy(&stderr_bytes);
        // Truncate to 500 chars, matching Python behavior.
        let truncated: String = stderr_text.chars().take(500).collect();
        return Err(OcrError::ProcessFailed {
            code,
            stderr: truncated,
        });
    }

    let raw = String::from_utf8_lossy(&full_output);
    Ok(clean_output(&raw))
}

/// Terminate the running llama-mtmd-cli process, if any.
///
/// Returns `true` if a process was killed, `false` if none was active.
pub async fn kill_active_proc(
    active_proc: &Arc<Mutex<Option<tokio::process::Child>>>,
) -> bool {
    let mut guard = active_proc.lock().await;
    if let Some(mut child) = guard.take() {
        let _ = child.kill().await;
        let _ = child.wait().await;
        return true;
    }
    false
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn build_cmd_produces_correct_arguments() {
        let cli = PathBuf::from("/usr/local/bin/llama-mtmd-cli");
        let model = PathBuf::from("/models/model.gguf");
        let mmproj = PathBuf::from("/models/mmproj.gguf");
        let image = PathBuf::from("/tmp/page.png");

        let cmd = build_cmd(&cli, &model, &mmproj, &image, 99);

        assert_eq!(cmd[0], "/usr/local/bin/llama-mtmd-cli");
        assert_eq!(cmd[1], "-m");
        assert_eq!(cmd[2], "/models/model.gguf");
        assert_eq!(cmd[3], "--mmproj");
        assert_eq!(cmd[4], "/models/mmproj.gguf");
        assert_eq!(cmd[5], "--image");
        assert_eq!(cmd[6], "/tmp/page.png");
        assert_eq!(cmd[7], "-ngl");
        assert_eq!(cmd[8], "99");
        assert_eq!(cmd[9], "-c");
        assert_eq!(cmd[10], "4096");
        assert_eq!(cmd[11], "-n");
        assert_eq!(cmd[12], "2048");
        assert_eq!(cmd[13], "--temp");
        assert_eq!(cmd[14], "0.2");
        assert_eq!(cmd[15], "--repeat-penalty");
        assert_eq!(cmd[16], "1.15");
        assert_eq!(cmd[17], "--repeat-last-n");
        assert_eq!(cmd[18], "128");
        assert_eq!(cmd[19], "-p");
        assert_eq!(cmd[20], " ");
        assert_eq!(cmd.len(), 21);
    }

    #[test]
    fn build_cmd_with_force_cpu() {
        let cli = PathBuf::from("/bin/cli");
        let model = PathBuf::from("/m.gguf");
        let mmproj = PathBuf::from("/mm.gguf");
        let image = PathBuf::from("/img.png");

        let cmd = build_cmd(&cli, &model, &mmproj, &image, 0);

        assert_eq!(cmd[7], "-ngl");
        assert_eq!(cmd[8], "0");
    }

    #[test]
    fn clean_output_strips_prompt_echo() {
        let input = " \n\nHello world";
        assert_eq!(clean_output(input), "Hello world");
    }

    #[test]
    fn clean_output_with_no_echo() {
        let input = "Hello world";
        assert_eq!(clean_output(input), "Hello world");
    }

    #[test]
    fn clean_output_with_only_whitespace() {
        let input = "   \n\n  ";
        // After trim(): " \n\n" — starts with space, strip it and leading newlines.
        // Actually trim() on "   \n\n  " yields "" (empty string).
        assert_eq!(clean_output(input), "");
    }

    #[test]
    fn clean_output_preserves_internal_whitespace() {
        let input = " \nLine one\n\nLine two\n";
        // trim() → " \nLine one\n\nLine two"
        // starts with ' ' → remove it, strip leading '\n' → "Line one\n\nLine two"
        assert_eq!(clean_output(input), "Line one\n\nLine two");
    }

    #[test]
    fn clean_output_no_leading_space() {
        let input = "No prompt echo here.";
        assert_eq!(clean_output(input), "No prompt echo here.");
    }

    #[tokio::test]
    async fn kill_active_proc_returns_false_when_no_process() {
        let active: Arc<Mutex<Option<tokio::process::Child>>> =
            Arc::new(Mutex::new(None));
        assert!(!kill_active_proc(&active).await);
    }
}
