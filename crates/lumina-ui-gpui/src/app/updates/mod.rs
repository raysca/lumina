//! Self-update: Check for Updates, the opt-in daily check, the download in
//! the background, and the install at quit (Restart to Update, or the next
//! quit after Later). The work is in `lumina_core::update`; the download and
//! the install run on their own threads (`worker`).

mod worker;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use gpui::*;
use lumina_core::progress::{NetworkDownloadProgress, ProgressCallback};
use lumina_core::update::install::{self, StagedUpdate};
use lumina_core::update::{self as core_update, Release};

use crate::app::downloads::DownloadsConfirm;
use crate::app::preferences::PreferencesTab;
use crate::app::LuminaApp;
use crate::views::toast::{ToastAction, ToastKind};

use worker::{UpdateEvent, UpdateOutcome};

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
    /// An install is running. Nothing else may start one: the quit path
    /// finds this and proceeds, and the Restart to Update button is inert.
    Installing,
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
}

impl Default for UpdateBackend {
    fn default() -> Self {
        Self {
            // The channel comes from the running build's own signature, so
            // a preview sees the pre-releases and a signed build does not.
            check: |cancel, progress| {
                core_update::fetch_latest(install::channel(), cancel, progress)
            },
            stage: |release, cancel, progress| {
                install::stage(release, &install::running_bundle()?, cancel, progress)
            },
            install: |staged| install::install(staged, &install::running_bundle()?),
        }
    }
}

/// Update state owned by [`LuminaApp`].
#[derive(Default)]
pub struct UpdateState {
    pub phase: UpdatePhase,
    pub backend: UpdateBackend,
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
            UpdatePhase::Checking
                | UpdatePhase::Downloading { .. }
                | UpdatePhase::Ready(_)
                | UpdatePhase::Installing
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
        self.set_update_phase(UpdatePhase::Checking, cx);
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
            .spawn(move || worker::run(backend, cancel, events_tx));
        if let Err(err) = spawned {
            log::error!("spawning the update thread: {err:#}");
            self.set_update_phase(
                UpdatePhase::Failed {
                    message: core_update::CHECK_FAILED.to_string(),
                    page_url: Some(core_update::RELEASES_URL.to_string()),
                },
                cx,
            );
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

    /// Notes that the check happened, so the daily check runs at most once
    /// a day even when the attempt that followed it failed or was
    /// interrupted. A failed save is in the banner.
    fn note_check(&mut self) {
        self.config.last_update_check_secs = Some(now_secs());
        self.save_config();
    }

    /// Applies what the worker reported.
    fn apply_update_event(&mut self, event: UpdateEvent, manual: bool, cx: &mut Context<Self>) {
        match event {
            UpdateEvent::Progress(progress) => {
                self.updates.progress = Some(progress);
            }
            UpdateEvent::Downloading { version } => {
                // The check is done, so it counts: an interrupted download
                // must not start the whole attempt again at the next launch.
                self.note_check();
                self.set_update_phase(UpdatePhase::Downloading { version }, cx);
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
        self.note_check();
        match outcome {
            UpdateOutcome::NoRelease => self.set_update_phase(
                UpdatePhase::NoRelease {
                    page_url: core_update::RELEASES_URL.to_string(),
                },
                cx,
            ),
            UpdateOutcome::UpToDate => self.set_update_phase(UpdatePhase::UpToDate, cx),
            UpdateOutcome::Managed {
                version,
                page_url,
                message,
            } => {
                self.set_update_phase(
                    UpdatePhase::Managed {
                        version: version.clone(),
                        page_url,
                        message: message.clone(),
                    },
                    cx,
                );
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
                self.set_update_phase(UpdatePhase::Ready(staged), cx);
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
                    self.set_update_phase(
                        UpdatePhase::Failed {
                            message,
                            // A failed check always leaves the manual way out.
                            page_url: Some(core_update::RELEASES_URL.to_string()),
                        },
                        cx,
                    );
                } else {
                    self.set_update_phase(UpdatePhase::Idle, cx)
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
                self.set_update_phase(
                    UpdatePhase::Failed {
                        message,
                        page_url: Some(page_url),
                    },
                    cx,
                );
            }
            UpdateOutcome::Cancelled => self.set_update_phase(UpdatePhase::Cancelled, cx),
        }
    }

    /// Stops a running download. The attempt ends in the `Cancelled` state.
    pub fn cancel_update(&mut self, cx: &mut Context<Self>) {
        self.updates.cancel.store(true, Ordering::Relaxed);
        cx.notify();
    }

    /// Restart to Update: installs the staged update and reopens the app.
    ///
    /// The install runs on its own thread (it verifies a code seal over a
    /// universal bundle, which takes seconds), and the app restarts only
    /// once the install has succeeded. A failed install leaves the current
    /// version in place and the staged update on disk, so it can be retried.
    pub fn restart_to_update(&mut self, cx: &mut Context<Self>) {
        let UpdatePhase::Ready(staged) = self.updates.phase.clone() else {
            return;
        };
        self.dismiss_toast(cx);
        // Downloads that are still running: the user is asked first, and
        // the prompt comes back here (`DownloadsConfirm::RestartToUpdate`).
        if self.ask_before_leaving(DownloadsConfirm::RestartToUpdate, cx) {
            return;
        }
        self.stop_video_player_for_quit(cx);
        self.save_config();
        // The same cleanup a plain quit does: the rows stay on disk, and the
        // next open shows them paused.
        self.downloads.reset(None);
        self.install_and_restart(staged, cx);
    }

    /// Installs the staged update on a worker thread and restarts the app
    /// when it is done.
    fn install_and_restart(&mut self, staged: StagedUpdate, cx: &mut Context<Self>) {
        // The phase says an install is running, so nothing else starts a
        // second one while this one does.
        self.set_update_phase(UpdatePhase::Installing, cx);
        let backend = self.updates.backend;
        // The phase keeps the original until the install succeeds; the
        // worker gets a copy.
        let for_worker = staged.clone();
        let (results_tx, results_rx) = async_channel::bounded::<Result<()>>(1);
        let spawned = std::thread::Builder::new()
            .name("lumina-update-install".to_string())
            .spawn(move || worker::install(for_worker, backend, results_tx));
        if let Err(err) = spawned {
            log::error!("spawning the install thread: {err:#}");
            self.error_message = Some(core_update::install::INSTALL_FAILED.to_string());
            self.set_update_phase(UpdatePhase::Ready(staged), cx);
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            let Ok(result) = results_rx.recv().await else {
                return;
            };
            let _ = this.update(cx, |app, cx| app.finish_install(result, staged, cx));
        })
        .detach();
    }

    /// The install finished: restart into the new app, or keep the current
    /// one and say why.
    fn finish_install(&mut self, result: Result<()>, staged: StagedUpdate, cx: &mut Context<Self>) {
        match result {
            Ok(()) => {
                log::info!("installed update {}", staged.version);
                // The phase is cleared before the restart: the restart's own
                // quit must not find an update to install a second time.
                self.set_update_phase(UpdatePhase::Idle, cx);
                cx.restart();
            }
            Err(err) => {
                log::error!("installing update {}: {err:#}", staged.version);
                self.error_message = Some(crate::app::render::error_banner::plain_causes(
                    &err.to_string(),
                ));
                // The staged update survives, so it can be retried.
                self.set_update_phase(UpdatePhase::Ready(staged), cx);
            }
        }
        cx.notify();
    }

    /// Called by the quit, last thing: installs a ready update.
    ///
    /// This is the plain-quit path: the app is going away either way, so a
    /// failed install is logged and the quit goes ahead. The phase is taken
    /// only on success, so a failed install leaves the staged update on disk
    /// and the next launch can retry it.
    ///
    /// It returns true: the quit proceeds. (An install already running is
    /// the `Installing` phase, and this finds nothing to do.)
    pub(crate) fn install_update_on_quit(&mut self, cx: &mut Context<Self>) -> bool {
        let UpdatePhase::Ready(staged) = self.updates.phase.clone() else {
            return true;
        };
        // The install runs here, during the quit: there is no time to hand
        // it to a thread and wait for it.
        self.set_update_phase(UpdatePhase::Installing, cx);
        let backend = self.updates.backend;
        match (backend.install)(&staged) {
            Ok(()) => {
                log::info!("installed update {}", staged.version);
                self.set_update_phase(UpdatePhase::Idle, cx);
            }
            Err(err) => {
                log::error!("installing update {}: {err:#}", staged.version);
                // The staged update survives: the next launch can retry it.
                self.set_update_phase(UpdatePhase::Ready(staged), cx);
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
    ///
    /// The menus are rebuilt when the readiness flips: the Restart to
    /// Update item is enabled only while an update is waiting.
    fn set_update_phase(&mut self, phase: UpdatePhase, cx: &mut Context<Self>) {
        use crate::app::preferences::SettingsButton::*;
        let was_ready = self.update_ready();
        self.updates.phase = phase;
        if matches!(
            self.settings_focus,
            Some(CheckUpdates | RestartToUpdate | ReleasePage)
        ) {
            self.settings_focus = Some(self.update_button());
        }
        if was_ready != self.update_ready() {
            cx.set_menus(crate::menus::build_menus(
                self.sidebar_collapsed,
                self.update_ready(),
            ));
        }
    }

    /// Whether an update is waiting to be installed.
    pub fn update_ready(&self) -> bool {
        matches!(self.updates.phase, UpdatePhase::Ready(_))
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
            UpdatePhase::Installing => "Installing Lumina…".into(),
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
