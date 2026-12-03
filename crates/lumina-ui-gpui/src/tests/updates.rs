//! Self-update: Check for Updates downloads a newer release, Restart to
//! Update installs it at quit and relaunches, Later installs at the next
//! quit, and Check Daily is opt-in. Fake backends: no test goes online or
//! replaces an app.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use anyhow::{anyhow, Result};
use gpui::{Entity, VisualTestContext};
use lumina_core::progress::{DownloadPhase, NetworkDownloadProgress, ProgressCallback};
use lumina_core::update::install::StagedUpdate;
use lumina_core::update::Release;

use super::downloads_screen::marker;
use super::helpers::{
    app_with_library, click, focus_app, keystrokes, render_ui, seed_library, type_text, TempLibrary,
};
use crate::app::updates::{UpdateBackend, UpdatePhase};
use crate::app::LuminaApp;

/// Installs, counted across threads: the restart path installs on a worker.
static INSTALLS: AtomicUsize = AtomicUsize::new(0);
/// The update tests share that one counter, so they run one at a time.
static UPDATE_LOCK: Mutex<()> = Mutex::new(());
/// Releases a blocked install, so a test can let it finish.
static RELEASE_INSTALL: AtomicBool = AtomicBool::new(false);

/// Waits for the update attempt to finish and the UI to show it.
///
/// The attempt runs on its own thread, so the answer arrives over a channel
/// and the UI learns about it a turn later. The wait is on the *state*, not
/// on a fixed delay: it ends as soon as the condition holds, and fails with
/// a clear message if it never does.
fn wait_for_update(
    view: &Entity<LuminaApp>,
    vcx: &mut VisualTestContext,
    settled: impl Fn(&LuminaApp) -> bool,
) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let (done, phase) = view.read_with(vcx, |app, _| (settled(app), app.updates.phase.clone()));
        if done {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the update attempt never reached the expected state: {phase:?}"
        );
        vcx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Waits until the attempt is no longer checking or downloading.
fn wait_for_attempt(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext) {
    wait_for_update(view, vcx, |app| {
        !matches!(
            app.updates.phase,
            UpdatePhase::Checking | UpdatePhase::Downloading { .. }
        )
    });
}

/// Waits until the phase is exactly `phase`.
fn wait_for_phase(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext, phase: UpdatePhase) {
    wait_for_update(view, vcx, |app| app.updates.phase == phase);
}

fn release(version: &str) -> Release {
    Release {
        version: version.into(),
        page_url: "https://example.test/release".into(),
        assets: Vec::new(),
    }
}

fn newer(_: &AtomicBool, _: &ProgressCallback) -> Result<Release> {
    Ok(release("99.0.0"))
}

fn staged(release: &Release, _: &AtomicBool, _: &ProgressCallback) -> Result<StagedUpdate> {
    Ok(StagedUpdate::for_tests(&release.version))
}

fn installed(_: &StagedUpdate) -> Result<()> {
    INSTALLS.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

/// An install that waits, so a test can try a second one while it runs.
fn blocking_install(_: &StagedUpdate) -> Result<()> {
    INSTALLS.fetch_add(1, Ordering::SeqCst);
    while !RELEASE_INSTALL.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Ok(())
}

fn backend() -> UpdateBackend {
    UpdateBackend {
        check: newer,
        stage: staged,
        install: installed,
    }
}

fn installs() -> usize {
    INSTALLS.load(Ordering::SeqCst)
}

/// An app with a library, the given backend, and About open. The library
/// folder is removed when the guard drops, pass or fail.
fn about_with(
    name: &str,
    backend: UpdateBackend,
) -> (
    Entity<LuminaApp>,
    &'static mut VisualTestContext,
    TempLibrary,
    MutexGuard<'static, ()>,
) {
    // One update test at a time: they share the install counter.
    let guard = UPDATE_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    INSTALLS.store(0, Ordering::SeqCst);
    RELEASE_INSTALL.store(false, Ordering::SeqCst);
    let (dir, engine) = seed_library(name, 1);
    let cx = Box::leak(Box::new(crate::tests::TestApp::single()));
    let (view, vcx) = app_with_library(cx, engine);
    view.update(vcx, |app, cx| {
        app.updates.backend = backend;
        app.open_about(cx);
    });
    render_ui(vcx);
    (view, vcx, dir, guard)
}

/// ⌘K, `query`, ↵ (from the About page: Esc closes settings first).
fn run_command(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext, query: &str) {
    focus_app(vcx, view);
    keystrokes(vcx, "escape secondary-k");
    type_text(vcx, query);
    keystrokes(vcx, "enter");
}

fn phase(view: &Entity<LuminaApp>, vcx: &mut VisualTestContext) -> UpdatePhase {
    view.update(vcx, |app, _| app.updates.phase.clone())
}

fn status_shows(vcx: &mut VisualTestContext, text: &str) -> bool {
    marker(vcx, format!("preferences-update-status-text:{text}"))
}

#[core::prelude::v1::test]
fn check_downloads_the_update_and_restart_installs_and_relaunches() {
    let (view, vcx, _dir, _guard) = about_with("update_restart", backend());
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert_eq!(
        phase(&view, vcx),
        UpdatePhase::Ready(StagedUpdate::for_tests("99.0.0")),
        "a newer release is downloaded and waits to install"
    );
    assert!(
        status_shows(
            vcx,
            "Lumina 99.0.0 is ready. It installs when you restart or quit."
        ),
        "About says the update is ready"
    );
    assert!(
        marker(vcx, "toast-action-text:Restart".into()),
        "a toast offers Restart"
    );
    assert_eq!(
        installs(),
        0,
        "nothing installs before the user restarts or quits"
    );
    view.update(vcx, |app, _| {
        assert!(
            app.config.last_update_check_secs.is_some(),
            "a successful check is remembered for the daily check"
        )
    });

    click(vcx, "preferences-restart-to-update");
    // The install runs on its own thread; the app restarts when it is done.
    wait_for_phase(&view, vcx, UpdatePhase::Idle);
    assert_eq!(installs(), 1, "Restart installs once");
    view.update(vcx, |app, _| {
        assert_eq!(app.updates.phase, UpdatePhase::Idle);
    });
}

#[core::prelude::v1::test]
fn later_installs_at_the_next_quit_without_relaunching() {
    let (view, vcx, _dir, _guard) = about_with("update_later", backend());
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(matches!(phase(&view, vcx), UpdatePhase::Ready(_)));
    focus_app(vcx, &view);
    vcx.dispatch_action(crate::actions::QuitApp);
    vcx.run_until_parked();
    assert_eq!(installs(), 1, "a plain quit installs the waiting update");
}

#[core::prelude::v1::test]
fn a_dismissed_prompt_leaves_the_update_waiting() {
    let (view, vcx, _dir, _guard) = about_with("update_cancel_restart", backend());
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    // Restart to Update met the running-downloads prompt, and the user chose
    // Cancel: nothing installs, and the staged update is still there.
    view.update(vcx, |app, cx| app.dismiss_downloads_prompt(cx));
    assert_eq!(installs(), 0, "a cancelled prompt installs nothing");
    assert!(
        matches!(phase(&view, vcx), UpdatePhase::Ready(_)),
        "the staged update survives the cancelled prompt"
    );
}

#[core::prelude::v1::test]
fn any_quit_installs_the_waiting_update() {
    let (view, vcx, _dir, _guard) = about_with("update_app_quit", backend());
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(matches!(phase(&view, vcx), UpdatePhase::Ready(_)));
    // Not through ⌘Q: the Dock, logout and shutdown reach GPUI's shutdown
    // (applicationWillTerminate on macOS) without the Quit action.
    // App-level, not through the window: shutdown closes it.
    vcx.cx.update(|cx| cx.shutdown());
    assert_eq!(
        installs(),
        1,
        "a quit that bypasses the Quit action still installs the update"
    );
}

#[core::prelude::v1::test]
fn check_and_restart_from_the_palette() {
    let (view, vcx, _dir, _guard) = about_with("update_keys", backend());
    run_command(&view, vcx, "check for upd");
    wait_for_attempt(&view, vcx);
    assert!(
        matches!(phase(&view, vcx), UpdatePhase::Ready(_)),
        "⌘K Check for Updates finds and downloads the update"
    );
    view.update(vcx, |app, _| {
        assert!(
            app.preferences_open,
            "⌘K Check for Updates shows the answer on About"
        )
    });
    run_command(&view, vcx, "restart to");
    wait_for_phase(&view, vcx, UpdatePhase::Idle);
    assert_eq!(installs(), 1, "⌘K Restart to Update installs");
}

fn no_update(_: &AtomicBool, _: &ProgressCallback) -> Result<Release> {
    Ok(release(env!("CARGO_PKG_VERSION")))
}

fn offline(_: &AtomicBool, _: &ProgressCallback) -> Result<Release> {
    Err(anyhow!(lumina_core::update::CHECK_FAILED))
}

/// GitHub has no full release: every release is a pre-release or a draft.
fn no_release(_: &AtomicBool, _: &ProgressCallback) -> Result<Release> {
    Err(anyhow!(lumina_core::update::NoRelease))
}

fn unsigned(_: &Release, _: &AtomicBool, _: &ProgressCallback) -> Result<StagedUpdate> {
    Err(anyhow!(lumina_core::update::install::UNSIGNED))
}

/// A download that reports progress and then waits to be stopped, the way a
/// real one does: the transfer is killed, and the attempt ends in the
/// cancelled state.
fn cancellable(
    _: &Release,
    cancel: &AtomicBool,
    progress: &ProgressCallback,
) -> Result<StagedUpdate> {
    progress(NetworkDownloadProgress {
        phase: DownloadPhase::Downloading,
        bytes_downloaded: 40 * 1024 * 1024,
        total_bytes: Some(80 * 1024 * 1024),
        speed_bytes_per_sec: 0,
        message: "Downloading".to_string(),
    });
    while !cancel.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Err(anyhow!("the download was cancelled"))
}

#[core::prelude::v1::test]
fn check_reports_up_to_date_offline_and_uninstallable() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_outcomes",
        UpdateBackend {
            check: no_update,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(
        status_shows(vcx, "Lumina is up to date."),
        "the same version is not an update"
    );

    view.update(vcx, |app, _| app.updates.backend.check = offline);
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(
        status_shows(vcx, lumina_core::update::CHECK_FAILED),
        "a failed check says so in plain words"
    );

    view.update(vcx, |app, _| {
        app.updates.backend.check = newer;
        app.updates.backend.stage = unsigned;
    });
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(status_shows(vcx, lumina_core::update::install::UNSIGNED));
    assert!(
        vcx.debug_bounds("preferences-release-page").is_some(),
        "an update this copy can't install offers the release page instead"
    );
    assert_eq!(installs(), 0);
}

#[core::prelude::v1::test]
fn a_download_shows_its_progress_and_can_be_cancelled() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_cancel",
        UpdateBackend {
            check: newer,
            stage: cancellable,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    // The download reports its progress; the attempt is still running.
    wait_for_update(&view, vcx, |app| app.updates.progress.is_some());
    render_ui(vcx);
    assert!(
        status_shows(vcx, "Downloading Lumina 99.0.0… 50% · 40.0 MB of 80.0 MB"),
        "About says how far the download has got"
    );
    assert!(
        vcx.debug_bounds("preferences-update-progress").is_some(),
        "the download has a bar"
    );
    assert!(
        vcx.debug_bounds("preferences-cancel-update").is_some(),
        "a running download can be stopped"
    );
    // Cancel is in the Tab walk, not only clickable.
    focus_app(vcx, &view);
    keystrokes(vcx, "tab tab tab tab");
    let focus = view.read_with(vcx, |app, _| app.settings_focus.map(|button| button.id()));
    assert_eq!(
        focus,
        Some("preferences-cancel-update"),
        "Tab reaches Cancel while the download runs"
    );

    click(vcx, "preferences-cancel-update");
    wait_for_phase(&view, vcx, UpdatePhase::Cancelled);
    assert!(
        status_shows(vcx, lumina_core::update::CANCELLED),
        "the cancellation is said plainly"
    );
    assert_eq!(installs(), 0, "a cancelled download installs nothing");
}

#[core::prelude::v1::test]
fn a_download_counts_as_the_daily_check() {
    // The check is done once it has found the release; the download that
    // follows must not make the daily check run again at the next launch.
    let (view, vcx, _dir, _guard) = about_with(
        "update_daily_download",
        UpdateBackend {
            check: newer,
            stage: cancellable,
            ..backend()
        },
    );
    view.update(vcx, |app, _| app.config.auto_update_check = true);
    view.update(vcx, |app, cx| app.auto_check_for_updates(cx));
    wait_for_update(&view, vcx, |app| {
        matches!(app.updates.phase, UpdatePhase::Downloading { .. })
    });
    view.update(vcx, |app, _| {
        assert!(
            app.config.last_update_check_secs.is_some(),
            "the check counts as soon as it has found the release"
        );
    });
}

#[core::prelude::v1::test]
fn a_cancelled_download_does_not_break_the_next_check() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_cancel_then_check",
        UpdateBackend {
            check: newer,
            stage: cancellable,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    wait_for_update(&view, vcx, |app| {
        matches!(app.updates.phase, UpdatePhase::Downloading { .. })
    });
    click(vcx, "preferences-cancel-update");
    wait_for_phase(&view, vcx, UpdatePhase::Cancelled);

    // The next attempt gets a fresh flag: a cancelled one must not leave
    // the flag set, or every later check would be killed at once.
    view.update(vcx, |app, _| app.updates.backend.stage = staged);
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(
        matches!(phase(&view, vcx), UpdatePhase::Ready(_)),
        "the check after a cancel works"
    );
}

#[core::prelude::v1::test]
fn a_missing_release_is_not_reported_as_a_connection_failure() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_no_release",
        UpdateBackend {
            check: no_release,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(
        status_shows(vcx, lumina_core::update::NO_RELEASE),
        "no published release is its own message, not a connection error"
    );
    assert!(
        !status_shows(vcx, lumina_core::update::CHECK_FAILED),
        "the connection is fine: there is nothing published to find"
    );
    assert!(
        vcx.debug_bounds("preferences-release-page").is_some(),
        "the release page is the manual way to a preview build"
    );
    assert_eq!(
        phase(&view, vcx),
        UpdatePhase::NoRelease {
            page_url: lumina_core::update::RELEASES_URL.into()
        },
        "the state says there is nothing to install"
    );
    assert_eq!(
        installs(),
        0,
        "nothing is downloaded when there is no release"
    );
}

#[core::prelude::v1::test]
fn a_failed_check_still_offers_the_release_page() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_failed_check",
        UpdateBackend {
            check: offline,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    assert!(
        status_shows(vcx, lumina_core::update::CHECK_FAILED),
        "a failed check says so in plain words"
    );
    assert!(
        vcx.debug_bounds("preferences-release-page").is_some(),
        "a failed check leaves the manual way out"
    );
    assert_eq!(
        phase(&view, vcx),
        UpdatePhase::Failed {
            message: lumina_core::update::CHECK_FAILED.into(),
            page_url: Some(lumina_core::update::RELEASES_URL.into()),
        },
        "the failure carries the release page"
    );
    // The release page is reachable by keyboard, not only by mouse.
    focus_app(vcx, &view);
    keystrokes(vcx, "tab tab tab tab");
    let focus = view.update(vcx, |app, _| app.settings_focus.map(|b| b.id()));
    assert_eq!(
        focus,
        Some("preferences-release-page"),
        "Tab walks License, Acknowledgements, Check for Updates, then Release Page"
    );
}

#[core::prelude::v1::test]
fn daily_check_is_opt_in_and_quiet_when_offline() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_daily",
        UpdateBackend {
            check: offline,
            ..backend()
        },
    );
    view.update(vcx, |app, cx| {
        assert!(
            !app.config.auto_update_check,
            "the daily check is off by default"
        );
        app.auto_check_for_updates(cx);
    });
    wait_for_phase(&view, vcx, UpdatePhase::Idle);
    assert_eq!(
        phase(&view, vcx),
        UpdatePhase::Idle,
        "off means no check at launch"
    );

    click(vcx, "preferences-auto-updates");
    view.update(vcx, |app, cx| {
        assert!(app.config.auto_update_check, "Check Daily turns it on");
        app.auto_check_for_updates(cx);
    });
    wait_for_phase(&view, vcx, UpdatePhase::Idle);
    assert_eq!(
        phase(&view, vcx),
        UpdatePhase::Idle,
        "a failed daily check stays quiet (it isn't something the user asked for just now)"
    );
    view.update(vcx, |app, _| {
        assert!(app.toast.current().is_none());
        assert!(
            app.config.last_update_check_secs.is_some(),
            "a failed attempt counts too, so offline launches don't retry every time"
        );
    });

    // That attempt was just now: no second check today, even with an update out.
    view.update(vcx, |app, cx| {
        app.updates.backend.check = newer;
        app.auto_check_for_updates(cx);
    });
    wait_for_phase(&view, vcx, UpdatePhase::Idle);
    assert_eq!(
        phase(&view, vcx),
        UpdatePhase::Idle,
        "at most one check a day"
    );

    // A day later the daily check runs, downloads, and offers Restart.
    view.update(vcx, |app, cx| {
        app.config.last_update_check_secs =
            app.config.last_update_check_secs.map(|t| t - 24 * 60 * 60);
        app.auto_check_for_updates(cx);
    });
    wait_for_attempt(&view, vcx);
    render_ui(vcx);
    assert!(
        matches!(phase(&view, vcx), UpdatePhase::Ready(_)),
        "once a day has passed, the daily check finds and downloads the update"
    );
    assert!(
        marker(vcx, "toast-action-text:Restart".into()),
        "a ready update from the daily check offers Restart"
    );

    // Turning it off again, by keyboard.
    run_command(&view, vcx, "stop checking");
    view.update(vcx, |app, _| assert!(!app.config.auto_update_check));
}

#[core::prelude::v1::test]
fn check_daily_reverts_when_the_save_fails() {
    let (view, vcx, _dir, _guard) = about_with("update_daily_save", backend());
    crate::app::state::SAVE_FAILS.with(|f| f.set(true));
    click(vcx, "preferences-auto-updates");
    crate::app::state::SAVE_FAILS.with(|f| f.set(false));
    view.update(vcx, |app, _| {
        assert!(
            !app.config.auto_update_check,
            "a failed save puts the old choice back"
        );
        assert!(app.error_message.is_some(), "and the banner says why");
    });
}

fn broken(_: &StagedUpdate) -> Result<()> {
    INSTALLS.fetch_add(1, Ordering::SeqCst);
    Err(anyhow!(lumina_core::update::install::INSTALL_FAILED))
}

#[core::prelude::v1::test]
fn failed_install_on_restart_keeps_lumina_open() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_install_fails",
        UpdateBackend {
            install: broken,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    click(vcx, "preferences-restart-to-update");
    // The install runs on a worker; the app stays open when it fails.
    wait_for_update(&view, vcx, |app| {
        matches!(app.updates.phase, UpdatePhase::Ready(_))
    });
    view.update(vcx, |app, _| {
        assert!(
            !app.downloads.quit_requested,
            "a failed install doesn't quit"
        );
        assert_eq!(
            app.error_message.as_deref(),
            Some(lumina_core::update::install::INSTALL_FAILED),
            "the banner says the current version is unchanged"
        );
        assert!(
            matches!(app.updates.phase, UpdatePhase::Ready(_)),
            "the staged update survives, so it can be retried"
        );
    });
    assert_eq!(installs(), 1, "the failed install was tried once");
}

#[core::prelude::v1::test]
fn a_second_restart_while_the_install_runs_does_nothing() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_double_restart",
        UpdateBackend {
            install: blocking_install,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    click(vcx, "preferences-restart-to-update");
    // The install runs on a worker: the window is not blocked, and it says
    // what it is doing.
    wait_for_update(&view, vcx, |_| installs() >= 1);
    render_ui(vcx);
    assert!(
        status_shows(vcx, "Installing Lumina…"),
        "the page says the update is being installed"
    );
    // A second Restart to Update must not start a second install: the two
    // would interleave their renames over the same bundle.
    view.update(vcx, |app, cx| app.restart_to_update(cx));
    assert_eq!(installs(), 1, "only one install runs");
    RELEASE_INSTALL.store(true, Ordering::SeqCst);
    wait_for_phase(&view, vcx, UpdatePhase::Idle);
    assert_eq!(installs(), 1, "still only one install");
}

#[core::prelude::v1::test]
fn a_failed_install_at_quit_keeps_the_update_staged() {
    let (view, vcx, _dir, _guard) = about_with(
        "update_quit_install_fails",
        UpdateBackend {
            install: broken,
            ..backend()
        },
    );
    click(vcx, "preferences-check-updates");
    wait_for_attempt(&view, vcx);
    focus_app(vcx, &view);
    vcx.dispatch_action(crate::actions::QuitApp);
    vcx.run_until_parked();
    assert_eq!(installs(), 1, "the quit tried the install once");
    assert!(
        matches!(phase(&view, vcx), UpdatePhase::Ready(_)),
        "the staged update survives a failed install, so the next launch can retry it"
    );
}

#[core::prelude::v1::test]
fn about_tab_walk_reaches_check_and_restart() {
    let (view, vcx, _dir, _guard) = about_with("update_tab_walk", backend());
    focus_app(vcx, &view);
    keystrokes(vcx, "tab tab tab");
    let focus = |view: &Entity<LuminaApp>, vcx: &mut VisualTestContext| {
        view.update(vcx, |app, _| app.settings_focus.map(|b| b.id()))
    };
    assert_eq!(
        focus(&view, vcx),
        Some("preferences-check-updates"),
        "Tab walks License, Acknowledgements, then Check for Updates"
    );
    keystrokes(vcx, "enter");
    wait_for_attempt(&view, vcx);
    assert!(matches!(phase(&view, vcx), UpdatePhase::Ready(_)));
    assert_eq!(
        focus(&view, vcx),
        Some("preferences-restart-to-update"),
        "the focus follows the button as it becomes Restart to Update"
    );
    keystrokes(vcx, "tab space");
    view.update(vcx, |app, _| {
        assert!(
            app.config.auto_update_check,
            "Space on Check Daily turns it on"
        )
    });
    keystrokes(vcx, "shift-tab enter");
    wait_for_phase(&view, vcx, UpdatePhase::Idle);
    assert_eq!(installs(), 1, "↵ on Restart to Update installs");
}
