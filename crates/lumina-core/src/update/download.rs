//! Downloading a release artifact, with progress.
//!
//! The artifact is the big file (an ~80 MB app bundle), so this is the one
//! download that reports progress: the bytes on disk are polled while curl
//! runs, which needs the child process's own tick rather than
//! [`crate::net_import::run_captured`] (whose tick does nothing).

use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::net_import::{spawn_group, wait_child};
use crate::progress::{DownloadPhase, NetworkDownloadProgress, ProgressCallback};

/// How often the growing file is measured.
const POLL: Duration = Duration::from_millis(200);

/// Downloads `url` to `target`, reporting progress from the file's growing
/// size.
///
/// `expected_bytes` is the total, when the caller knows it: GitHub reports
/// each asset's size, so the UI can show a percentage. It is a hint only —
/// the manifest's SHA-256 is what proves the file is the right one.
pub(crate) fn download(
    url: &str,
    target: &Path,
    cancel: &AtomicBool,
    timeout: Duration,
    expected_bytes: Option<u64>,
    progress: &ProgressCallback,
) -> Result<()> {
    progress(NetworkDownloadProgress::new(
        DownloadPhase::Connecting,
        "Connecting",
    ));
    let mut command = Command::new("curl");
    command
        .args([
            "-sS",
            "-f",
            "-L",
            "--proto",
            "=https",
            "--connect-timeout",
            "30",
        ])
        // Give up on a connection that stalls for a minute.
        .args(["--speed-limit", "1", "--speed-time", "60", "-A", "Lumina"])
        .arg("-o")
        .arg(target)
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let (mut child, _reaper) = spawn_group(&mut command)?;
    // Curl's stderr is drained on its own thread: a full pipe would stall
    // the child, and the detail in it is what the log needs.
    let stderr = crate::net_import::drain(child.stderr.take());

    let mut last = Instant::now();
    let status = wait_child(&mut child, cancel, Some(Instant::now() + timeout), || {
        if last.elapsed() < POLL {
            return;
        }
        last = Instant::now();
        let bytes = fs::metadata(target).map(|m| m.len()).unwrap_or(0);
        progress(NetworkDownloadProgress {
            phase: DownloadPhase::Downloading,
            bytes_downloaded: bytes,
            total_bytes: expected_bytes,
            // The About page shows the percentage and the sizes; a speed
            // would be another number to keep honest.
            speed_bytes_per_sec: 0,
            message: "Downloading".to_string(),
        });
    })?;
    let stderr = stderr.join().unwrap_or_default();
    if !status.success() {
        let detail = String::from_utf8_lossy(&stderr).trim().to_string();
        log::warn!("update download failed ({status}): {detail}");
        bail!(crate::update::NO_DOWNLOAD);
    }
    progress(NetworkDownloadProgress::new(
        DownloadPhase::Finalizing,
        "Verifying",
    ));
    Ok(())
}

/// Downloads `url` to `target` and checks its SHA-256 against `expected`.
///
/// The hash is the trust check: the manifest says what the file must be,
/// and the size GitHub reports is only a progress hint.
pub(crate) fn download_and_verify(
    url: &str,
    target: &Path,
    expected_sha256: &str,
    cancel: &AtomicBool,
    timeout: Duration,
    expected_bytes: Option<u64>,
    progress: &ProgressCallback,
) -> Result<()> {
    download(url, target, cancel, timeout, expected_bytes, progress)?;
    let actual = crate::update::manifest::sha256_file(target)
        .context(crate::update::install::BAD_DOWNLOAD)?;
    if actual != expected_sha256 {
        log::warn!(
            "update: checksum mismatch ({} != {})",
            actual,
            expected_sha256
        );
        bail!(crate::update::install::BAD_DOWNLOAD);
    }
    Ok(())
}
