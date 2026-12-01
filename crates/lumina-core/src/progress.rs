//! Progress reporting for downloads.
//!
//! One vocabulary for every download Lumina makes: the network video
//! importer and the self-updater both report through
//! [`ProgressCallback`], so the UI reads them the same way.

/// What a download is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadPhase {
    /// Waiting for the server to answer.
    Connecting,
    /// The bytes are arriving.
    Downloading,
    /// The download is done; the result is being checked.
    Finalizing,
}

/// Real-time progress report emitted during download execution.
#[derive(Debug, Clone)]
pub struct NetworkDownloadProgress {
    pub phase: DownloadPhase,
    pub bytes_downloaded: u64,
    /// The expected size, when the caller knows it.
    pub total_bytes: Option<u64>,
    pub speed_bytes_per_sec: u64,
    /// What is happening, e.g. "Downloading audio"; the UI adds the sizes.
    pub message: String,
}

impl NetworkDownloadProgress {
    /// A report with no bytes yet: the start of a download.
    pub fn new(phase: DownloadPhase, message: impl Into<String>) -> Self {
        Self {
            phase,
            bytes_downloaded: 0,
            total_bytes: None,
            speed_bytes_per_sec: 0,
            message: message.into(),
        }
    }

    /// How far along it is, when the total is known.
    pub fn percent(&self) -> Option<f32> {
        let total = self.total_bytes.filter(|t| *t > 0)?;
        Some(((self.bytes_downloaded as f64 / total as f64) * 100.0) as f32)
    }
}

/// Callback type for receiving progress updates.
pub type ProgressCallback = Box<dyn Fn(NetworkDownloadProgress) + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_percentage_needs_a_total() {
        let mut progress = NetworkDownloadProgress::new(DownloadPhase::Downloading, "Downloading");
        assert_eq!(progress.percent(), None, "no total, no percentage");
        progress.total_bytes = Some(0);
        assert_eq!(progress.percent(), None, "a total of zero is no total");
        progress.total_bytes = Some(80 * 1024 * 1024);
        progress.bytes_downloaded = 40 * 1024 * 1024;
        assert_eq!(progress.percent(), Some(50.0), "half of the total is half");
        progress.bytes_downloaded = 80 * 1024 * 1024;
        assert_eq!(progress.percent(), Some(100.0), "the whole file is a whole");
    }
}
