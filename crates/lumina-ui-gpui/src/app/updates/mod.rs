//! Self-update: Check for Updates, the opt-in daily check, the download in
//! the background, and the install at quit (Restart to Update, or the next
//! quit after Later). The work is in `lumina_core::update`; the download
//! runs on its own thread (`download`).

mod download;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use gpui::*;
use lumina_core::progress::{NetworkDownloadProgress, ProgressCallback};
use lumina_core::update::install::{self, StagedUpdate};
use lumina_core::update::{self as core_update, Release};

use crate::app::preferences::PreferencesTab;
use crate::app::LuminaApp;
use crate::views::toast::{ToastAction, ToastKind};

use download::{UpdateEvent, UpdateOutcome};

/// The daily check waits this long after the last one.
// Only launch (not in tests) and the macOS-only update tests call the check.
#[cfg_attr(all(test, not(target_os = "macos")), allow(dead_code))]
const AUTO_CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether this build offers updates: only macOS has published releases.
pub const fn supported() -> bool {
    cfg!(any(target_os = "macos", target_os = "linux"))
}

/// Where the update flow is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdatePhase {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Downloading {
        version: String,
    },
    /// Verified and waiting; installs at the next quit.
    Ready(StagedUpdate),
    /// A newer release exists, but this build must not replace itself: the
    /// package manager (Flatpak/apt) owns the files. `message` says how to
    /// install it; `page_url` opens the release page.
    Managed {
        version: String,
        page_url: String,
        message: String,
    },
    /// The project has published no full release yet. GitHub's "latest
    /// release" skips pre-releases and drafts, so a project whose only
    /// release is a preview reports this. It is not a failure: there is
    /// simply nothing to install, and the release page is the manual way
    /// out.
    NoRelease {
        page_url: String,
    },
    /// The user stopped the download.
    Cancelled,
    /// `page_url` offers the release page for a manual download.
    Failed {
        message: String,
        page_url: Option<String>,
    },
}

/// The steps that touch the network, the disk and the process. Tests swap
/// in fakes so they never download or replace anything.
///
/// The progress callback travels as a borrowed argument: it is a
/// `Box<dyn Fn…>`, so it cannot live in this `Copy` struct.
#[derive(Clone, Copy)]
pub struct UpdateBackend {
    pub check: fn(&AtomicBool, &ProgressCallback) -> Result<Release>,
    pub stage: fn(&Release, &AtomicBool, &ProgressCallback) -> Result<StagedUpdate>,
    pub install: fn(&StagedUpdate) -> Result<()>,
    pub relaunch: fn() -> Result<()>,
}

impl Default for UpdateBackend {
    fn default() -> Self {
        Self {
            check: core_update::fetch_latest,
            stage: |release, cancel, progress| {
                install::stage(release, &install::running_bundle()?, cancel, progress)
            },
            install: |staged| install::install(staged, &install::running_bundle()?),
            relaunch: || install::relaunch_after_exit(&install::running_bundle()?),
        }
    }
}

/// Update state owned by [`LuminaApp`].
#[derive(Default)]
pub struct UpdateState {
    pub phase: UpdatePhase,
    pub backend: UpdateBackend,
    /// Restart to Update asked for a relaunch after the quit's install.
    /// Cleared when that quit is cancelled (the downloads prompt), so a
    /// later plain quit doesn't reopen the app.
    pub(crate) relaunch: bool,
    /// The running attempt's cancel flag. **Replaced** at the start of every
    /// attempt: a flag that stayed set would kill every later check.
    pub(crate) cancel: Arc<AtomicBool>,
    /// The last progress report, for the About page.
    pub progress: Option<NetworkDownloadProgress>,
}

impl UpdateState {
    /// Checking, downloading, or an update is waiting: Check is unavailable.
    pub fn busy(&self) -> bool {
        matches!(
            self.phase,
            UpdatePhase::Checking | UpdatePhase::Downloading { .. } | UpdatePhase::Ready(_)
        )
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

impl LuminaApp {
    /// At launch: the daily check, when the user turned it on and a day passed.
    #[cfg_attr(all(test, not(target_os = "macos")), allow(dead_code))]
    pub fn auto_check_for_updates(&mut self, cx: &mut Context<Self>) {
        let due = self
            .config
            .last_update_check_secs
            .is_none_or(|last| now_secs().saturating_sub(last) >= AUTO_CHECK_INTERVAL.as_secs());
        if supported() && self.config.auto_update_check && due {
            self.check_for_updates(false, cx);
        }
    }

    /// Looks for a newer release and, if there is one, downloads it.
    /// `manual` (Check for Updates) reports every outcome; the daily check
    /// stays quiet unless an update is ready or couldn't install.
    pub fn check_for_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if !supported() {
            return;
        }
        // The answer shows on the About page; the menu and ⌘K open it.
        if manual && !(self.preferences_open && self.preferences_tab == PreferencesTab::About) {
            self.open_about(cx);
        }
        if self.updates.busy() {
            return;
        }
        self.set_update_phase(UpdatePhase::Checking);
        self.updates.progress = None;
        cx.notify();
        self.start_attempt(manual, cx);
    }

    /// Runs one attempt on its own thread and listens to it.
    ///
    /// A dedicated thread, not an executor worker: the download can take
    /// half an hour, and it must not starve the thumbnails.
    fn start_attempt(&mut self, manual: bool, cx: &mut Context<Self>) {
        // A fresh flag per attempt: a cancelled attempt must not leave the
        // flag set, or every later check in this session would be killed on
        // its first poll.
        let cancel = Arc::new(AtomicBool::new(false));
        self.updates.cancel = cancel.clone();
        let backend = self.updates.backend;
        let (events_tx, events_rx) = async_channel::unbounded::<UpdateEvent>();
        let spawned = std::thread::Builder::new()
            .name("lumina-update".to_string())
            .spawn(move || download::run(backend, cancel, events_tx));
        if let Err(err) = spawned {
            log::error!("spawning the update thread: {err:#}");
            self.set_update_phase(UpdatePhase::Failed {
                message: core_update::CHECK_FAILED.to_string(),
                page_url: Some(core_update::RELEASES_URL.to_string()),
            });
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            // The channel closes when the thread ends, which ends the loop.
            while let Ok(event) = events_rx.recv().await {
                let _ = this.update(cx, |app, cx| app.apply_update_event(event, manual, cx));
            }
        })
        .detach();
    }

    /// Applies what the worker reported.
    fn apply_update_event(&mut self, event: UpdateEvent, manual: bool, cx: &mut Context<Self>) {
        match event {
            UpdateEvent::Progress(progress) => {
                self.updates.progress = Some(progress);
            }
            UpdateEvent::Downloading { version } => {
                self.set_update_phase(UpdatePhase::Downloading { version });
            }
            UpdateEvent::Outcome(outcome) => self.apply_update_outcome(outcome, manual, cx),
        }
        cx.notify();
    }

    /// Moves to the state the attempt ended in.
    fn apply_update_outcome(
        &mut self,
        outcome: UpdateOutcome,
        manual: bool,
        cx: &mut Context<Self>,
    ) {
        // Every attempt counts, so offline launches don't retry each time:
        // the daily check runs at most once a day. A failed save is in the banner.
        self.config.last_update_check_secs = Some(now_secs());
        self.save_config();
        match outcome {
            UpdateOutcome::NoRelease => self.set_update_phase(UpdatePhase::NoRelease {
                page_url: core_update::RELEASES_URL.to_string(),
            }),
            UpdateOutcome::UpToDate => self.set_update_phase(UpdatePhase::UpToDate),
            UpdateOutcome::Managed {
                version,
                page_url,
                message,
            } => {
                self.set_update_phase(UpdatePhase::Managed {
                    version: version.clone(),
                    page_url,
                    message: message.clone(),
                });
                self.show_toast_kind(
                    ToastKind::Positive,
                    format!("Lumina {version} is available"),
                    Some(&message),
                    None,
                    cx,
                );
            }
            UpdateOutcome::Ready(staged) => {
                let title = format!("Lumina {} is ready to install", staged.version);
                self.set_update_phase(UpdatePhase::Ready(staged));
                self.show_toast_kind(
                    ToastKind::Positive,
                    title,
                    Some("Restart now, or it installs when you quit."),
                    Some(ToastAction::RestartToUpdate),
                    cx,
                );
            }
            UpdateOutcome::CheckFailed(message) => {
                if manual {
                    self.set_update_phase(UpdatePhase::Failed {
                        message,
                        // A failed check always leaves the manual way out.
                        page_url: Some(core_update::RELEASES_URL.to_string()),
                    });
                } else {
                    self.set_update_phase(UpdatePhase::Idle)
                }
            }
            UpdateOutcome::StageFailed {
                version,
                message,
                page_url,
            } => {
                if !manual {
                    self.show_toast_kind(
                        ToastKind::Warning,
                        format!("Lumina {version} is available"),
                        Some(&message),
                        None,
                        cx,
                    );
                }
                self.set_update_phase(UpdatePhase::Failed {
                    message,
                    page_url: Some(page_url),
                });
            }
            UpdateOutcome::Cancelled => self.set_update_phase(UpdatePhase::Cancelled),
        }
    }

    /// Stops a running download. The attempt ends in the `Cancelled` state.
    pub fn cancel_update(&mut self, cx: &mut Context<Self>) {
        self.updates.cancel.store(true, Ordering::Relaxed);
        cx.notify();
    }

    /// Restart to Update: quits (asking first if downloads are running);
    /// the quit installs the update and opens the new version.
    pub fn restart_to_update(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.updates.phase, UpdatePhase::Ready(_)) {
            return;
        }
        self.dismiss_toast(cx);
        self.updates.relaunch = true;
        self.request_quit(cx);
    }

    /// Called by the quit, last thing: installs a ready update, and
    /// relaunches when Restart to Update asked for it. A failed install
    /// keeps the current version (the swap puts it back). After Restart to
    /// Update it returns false: the quit stops and the banner says why. A
    /// plain quit goes ahead and the failure is logged.
    pub(crate) fn install_update_on_quit(&mut self) -> bool {
        let relaunch = std::mem::take(&mut self.updates.relaunch);
        let UpdatePhase::Ready(staged) = std::mem::take(&mut self.updates.phase) else {
            return true;
        };
        let backend = self.updates.backend;
        if let Err(err) = (backend.install)(&staged) {
            log::error!("installing update {}: {err:#}", staged.version);
            if !relaunch {
                return true;
            }
            self.error_message = Some(err.to_string());
            self.set_update_phase(UpdatePhase::Failed {
                message: err.to_string(),
                page_url: None,
            });
            return false;
        }
        log::info!("installed update {}", staged.version);
        if relaunch {
            if let Err(err) = (backend.relaunch)() {
                log::error!("relaunching after update: {err:#}");
            }
        }
        true
    }

    /// Settings › About › Check Daily, and the ⌘K on/off commands. A failed
    /// save puts the old choice back and shows the error banner.
    pub fn set_auto_update_check(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.config.auto_update_check == on {
            return;
        }
        self.config.auto_update_check = on;
        if !self.save_config() {
            self.config.auto_update_check = !on;
        }
        cx.notify();
    }

    /// The release page in the browser, for a manual download.
    pub fn open_release_page(&mut self, cx: &mut Context<Self>) {
        match &self.updates.phase {
            UpdatePhase::NoRelease { page_url } => cx.open_url(page_url),
            UpdatePhase::Failed {
                page_url: Some(url),
                ..
            }
            | UpdatePhase::Managed { page_url: url, .. } => cx.open_url(url),
            _ => {}
        }
    }

    /// Moves to `phase`. About's update button changes with it; a Tab
    /// focus on that button follows to the new one.
    fn set_update_phase(&mut self, phase: UpdatePhase) {
        use crate::app::preferences::SettingsButton::*;
        self.updates.phase = phase;
        if matches!(
            self.settings_focus,
            Some(CheckUpdates | RestartToUpdate | ReleasePage)
        ) {
            self.settings_focus = Some(self.update_button());
        }
    }

    /// About's update button for the current state.
    ///
    /// This is the *primary* action. A failed check keeps "Check for
    /// Updates" here, because retrying is what the user wants after a
    /// connection error; the release page is offered beside it (see
    /// [`LuminaApp::update_page_button`]).
    pub fn update_button(&self) -> crate::app::preferences::SettingsButton {
        use crate::app::preferences::SettingsButton;
        match &self.updates.phase {
            UpdatePhase::Ready(_) => SettingsButton::RestartToUpdate,
            // Nothing to install yet: the release page is the manual way out.
            UpdatePhase::NoRelease { .. } | UpdatePhase::Managed { .. } => {
                SettingsButton::ReleasePage
            }
            _ => SettingsButton::CheckUpdates,
        }
    }

    /// The extra button About shows beside the primary one, when there is a
    /// manual way out to offer: the release page, for a check that failed.
    pub fn update_page_button(&self) -> Option<crate::app::preferences::SettingsButton> {
        use crate::app::preferences::SettingsButton;
        match &self.updates.phase {
            UpdatePhase::Failed {
                page_url: Some(_), ..
            } => Some(SettingsButton::ReleasePage),
            _ => None,
        }
    }

    /// The Cancel button, shown only while a download is running.
    pub fn update_cancel_button(&self) -> Option<crate::app::preferences::SettingsButton> {
        use crate::app::preferences::SettingsButton;
        matches!(self.updates.phase, UpdatePhase::Downloading { .. })
            .then_some(SettingsButton::CancelUpdate)
    }

    /// The About page's status line.
    pub fn update_status(&self) -> String {
        match &self.updates.phase {
            UpdatePhase::Idle => String::new(),
            UpdatePhase::Checking => "Checking for updates…".into(),
            UpdatePhase::UpToDate => "Lumina is up to date.".into(),
            UpdatePhase::Downloading { version } => {
                let mut line = format!("Downloading Lumina {version}…");
                if let Some(progress) = &self.updates.progress {
                    if let Some(detail) = progress_detail(progress) {
                        line.push(' ');
                        line.push_str(&detail);
                    }
                }
                line
            }
            UpdatePhase::Ready(staged) => format!(
                "Lumina {} is ready. It installs when you restart or quit.",
                staged.version
            ),
            UpdatePhase::Managed { message, .. } => message.clone(),
            UpdatePhase::NoRelease { .. } => core_update::NO_RELEASE.to_string(),
            UpdatePhase::Cancelled => core_update::CANCELLED.to_string(),
            UpdatePhase::Failed { message, .. } => message.clone(),
        }
    }
}

/// The download's progress, in the words the About page shows: the
/// percentage and the sizes. Nothing before the first byte arrives.
fn progress_detail(progress: &NetworkDownloadProgress) -> Option<String> {
    if progress.bytes_downloaded == 0 {
        return None;
    }
    let done = format_bytes(progress.bytes_downloaded);
    match progress.total_bytes.filter(|total| *total > 0) {
        Some(total) => Some(format!(
            "{}% · {done} of {}",
            progress.percent().unwrap_or(0.0).round() as u32,
            format_bytes(total)
        )),
        None => Some(done),
    }
}

/// A byte count, in the unit that reads best for it.
fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}
