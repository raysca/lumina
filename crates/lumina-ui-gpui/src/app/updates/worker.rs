//! The work that must not run on the UI thread: the update attempt and the
//! install.
//!
//! The attempt runs on its own thread and reports progress and the outcome
//! over a channel; the UI thread learns about it there. The install runs the
//! same way, because verifying a code seal over a universal bundle takes
//! seconds (AGENTS.md §1: the UI never blocks on IO).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::Result;
use lumina_core::progress::{NetworkDownloadProgress, ProgressCallback};
use lumina_core::update as core_update;
use lumina_core::update::install::StagedUpdate;

use super::UpdateBackend;

/// What the worker reports while it runs.
pub(super) enum UpdateEvent {
    /// The check or the download is under way.
    Progress(NetworkDownloadProgress),
    /// The release was found and the download has started.
    Downloading { version: String },
    /// The attempt ended.
    Outcome(UpdateOutcome),
}

/// How the attempt ended.
pub(super) enum UpdateOutcome {
    /// The project has published no full release.
    NoRelease,
    /// The running version is the newest.
    UpToDate,
    /// A newer release exists, but this build must not replace itself: the
    /// package manager owns the files.
    Managed {
        version: String,
        page_url: String,
        message: String,
    },
    /// The update is downloaded and verified.
    Ready(StagedUpdate),
    /// The check failed: no release was found.
    CheckFailed(String),
    /// A newer release was found, but staging it failed.
    StageFailed {
        version: String,
        message: String,
        page_url: String,
    },
    /// The user cancelled it.
    Cancelled,
}

/// Runs one update attempt: the check, and the download when there is
/// something newer.
///
/// `cancel` stops the attempt wherever it is: the core's download watches
/// the flag and kills the transfer.
pub(super) fn run(
    backend: UpdateBackend,
    cancel: Arc<AtomicBool>,
    events: async_channel::Sender<UpdateEvent>,
) {
    let progress = {
        let events = events.clone();
        Box::new(move |progress: NetworkDownloadProgress| {
            let _ = events.send_blocking(UpdateEvent::Progress(progress));
        }) as ProgressCallback
    };
    let release = match (backend.check)(&cancel, &progress) {
        Ok(release) => release,
        Err(err) => {
            let outcome = if cancel.load(Ordering::Relaxed) {
                UpdateOutcome::Cancelled
            } else if err.downcast_ref::<core_update::NoRelease>().is_some() {
                UpdateOutcome::NoRelease
            } else {
                log::warn!("update check: {err:#}");
                UpdateOutcome::CheckFailed(err.to_string())
            };
            let _ = events.send_blocking(UpdateEvent::Outcome(outcome));
            return;
        }
    };
    if !core_update::is_newer(&release.version, env!("CARGO_PKG_VERSION")) {
        let _ = events.send_blocking(UpdateEvent::Outcome(UpdateOutcome::UpToDate));
        return;
    }
    // macOS replaces the app; Linux hands the files to the package manager.
    if !cfg!(target_os = "macos") {
        let version = release.version.clone();
        let message = core_update::managed_message(core_update::package_kind(), &version);
        let _ = events.send_blocking(UpdateEvent::Outcome(UpdateOutcome::Managed {
            version,
            page_url: release.page_url.clone(),
            message,
        }));
        return;
    }
    let _ = events.send_blocking(UpdateEvent::Downloading {
        version: release.version.clone(),
    });
    match (backend.stage)(&release, &cancel, &progress) {
        Ok(staged) => {
            let _ = events.send_blocking(UpdateEvent::Outcome(UpdateOutcome::Ready(staged)));
        }
        Err(err) => {
            let outcome = if cancel.load(Ordering::Relaxed) {
                UpdateOutcome::Cancelled
            } else {
                log::warn!("update {}: {err:#}", release.version);
                UpdateOutcome::StageFailed {
                    version: release.version.clone(),
                    message: err.to_string(),
                    page_url: release.page_url.clone(),
                }
            };
            let _ = events.send_blocking(UpdateEvent::Outcome(outcome));
        }
    }
}

/// Installs the staged update on its own thread and reports the result.
///
/// The install verifies the staged app's code seal, which over a universal
/// bundle takes seconds: it must not block the UI thread. The phase is
/// `Installing` while it runs, so nothing else can start a second install.
pub(super) fn install(
    staged: StagedUpdate,
    backend: UpdateBackend,
    results: async_channel::Sender<Result<()>>,
) {
    let result = (backend.install)(&staged);
    let _ = results.send_blocking(result);
}
