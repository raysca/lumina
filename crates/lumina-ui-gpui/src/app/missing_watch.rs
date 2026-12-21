//! Watching for an unreachable library to come back. While the "Can't
//! reach your library" state shows, its folder is looked for every
//! [`WATCH_EVERY`]; when it appears (the drive is plugged in, the folder put
//! back) Retry runs by itself, so the library just opens.

use std::path::PathBuf;
use std::time::Duration;

use gpui::*;

use crate::app::LuminaApp;

/// How often the missing folder is looked for. A `stat` is cheap, and it
/// runs off the UI thread, so a stalled network volume never blocks a frame.
pub(crate) const WATCH_EVERY: Duration = Duration::from_secs(2);

impl LuminaApp {
    /// Starts watching `path`, the library the unreachable state names. Any
    /// earlier watch ends, and so does this one once the user picks a
    /// library ([`Self::stop_missing_watch`]), the state is left or names
    /// another folder, or a library is open. While an open error shows, it
    /// only pauses: the folder is there but would not open, so it waits until
    /// a Retry finds the folder gone again (the error clears) before acting.
    // ponytail: a superseded watch stuck in a stalled network `stat` holds
    // one background worker until the stat returns; bounded, one per state.
    pub(crate) fn watch_missing_library(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.welcome.watch_ticket += 1;
        let ticket = self.welcome.watch_ticket;
        let executor = cx.background_executor().clone();
        let folder = path.clone();
        let alive = move |app: &LuminaApp| {
            app.welcome.watch_ticket == ticket
                && app.welcome.missing.as_ref() == Some(&path)
                && app.grid_state.is_none()
        };
        let acting =
            move |app: &LuminaApp| app.welcome.missing_error.is_none() && !app.welcome.retrying;
        cx.spawn(async move |this, cx| {
            loop {
                executor.timer(WATCH_EVERY).await;
                // The app may be gone; then the watch ends with it.
                let Ok((true, act)) = this.update(cx, |app, _| (alive(app), acting(app))) else {
                    return;
                };
                if !act {
                    continue;
                }
                let present = executor
                    .spawn({
                        let folder = folder.clone();
                        async move { folder.is_dir() }
                    })
                    .await;
                if !present {
                    continue;
                }
                let _ = this.update(cx, |app, cx| {
                    // Retry shows "Checking…" and opens it; one the user
                    // started is already doing so.
                    if alive(app) && acting(app) {
                        app.retry_missing_library(cx);
                    }
                });
            }
        })
        .detach();
    }

    /// Ends the watch: the user picked a library (Choose, ⌘O, a recent), so
    /// the old one coming back must not take over that open.
    pub(crate) fn stop_missing_watch(&mut self) {
        self.welcome.watch_ticket += 1;
    }
}
