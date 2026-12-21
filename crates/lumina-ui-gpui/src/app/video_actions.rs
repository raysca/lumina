use gpui::*;
use lumina_core::{MediaId, MediaItem, MediaType};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::app::types::UiMessage;
use crate::app::LuminaApp;
use crate::bridge::video_frame_to_gpui_image;
use crate::config::resume_start_time;
use crate::player::VideoPlayerBackend;

/// Minimum interval between scrubbing seeks.
///
/// A drag emits pointer moves at display rate. AVFoundation seek plus frame
/// fetch is not free, so seeks are coalesced to this cadence while the visible
/// destination time and playhead still update on every move. Releasing the
/// pointer always commits the final destination immediately.
const SCRUB_SEEK_INTERVAL: Duration = Duration::from_millis(50);

/// How close to the end a paused clip counts as finished, so Play restarts
/// it. A player rarely reports exactly the duration.
const END_REWIND_SECS: f64 = 0.05;

/// Playback progress (in seconds) between background resume-point updates.
///
/// Frame ticks arrive at display rate; writing the resume map every frame would
/// be pointless churn. A fixed playback-progress interval keeps updates
/// deterministic and free of wall-clock timers, and pause/stop/close always
/// commit the final position.
const RESUME_PROGRESS_INTERVAL: f64 = 5.0;

/// The UI's playback preferences, applied to each newly loaded player.
#[derive(Clone, Copy)]
pub(crate) struct VideoSettings {
    looping: bool,
    volume: f32,
    muted: bool,
    rate: f32,
}

impl VideoSettings {
    pub(crate) fn of(video: &super::state::VideoPlaybackState) -> Self {
        Self {
            looping: video.is_looping,
            volume: video.volume,
            muted: video.is_muted,
            rate: video.playback_speed,
        }
    }

    pub(super) fn apply(self, player: &mut impl VideoPlayerBackend) {
        player.set_looping(self.looping);
        player.set_volume(self.volume);
        player.set_muted(self.muted);
        player.set_rate(self.rate);
    }
}

/// How long a paused player is polled for the frame at a seek destination.
///
/// `AVPlayer.seekToTime` with zero tolerance completes asynchronously, so the
/// destination frame is not guaranteed to exist when the seek returns. The
/// viewer therefore polls for a bounded window after a seek instead of
/// blocking or leaving a timer running forever. Long-GOP and 4K clips can
/// take well over 300 ms to decode the destination, which left the old
/// frame on screen, so the window covers a slow decode. Polling stops as
/// soon as the frame lands. Playback keeps its normal continuous frame loop
/// and does not use this window.
const SEEK_REFRESH_WINDOW: Duration = Duration::from_secs(2);

/// Resolve a 0..=1 scrub fraction against the playback duration.
fn scrub_target_time(duration: f64, pct: f64) -> f64 {
    let duration = duration.max(0.0);
    (duration * pct.clamp(0.0, 1.0)).clamp(0.0, duration)
}

/// AVPlayer does not rewind a clip that played to its end (the item's end
/// action is "none"): Play there would report playing with nothing moving.
/// Every Play path calls this first to start over, as QuickTime does. A loop
/// range wraps on the tick instead.
pub(super) fn rewind_if_ended(
    player: &mut crate::player::NativeVideoPlayer,
    playback_time: &mut f64,
    duration: f64,
    loop_range: &super::loop_range::LoopRange,
) {
    if !loop_range.is_set() && duration > 0.0 && player.position() >= duration - END_REWIND_SECS {
        player.seek(0.0);
        *playback_time = 0.0;
    }
}

/// Maximum time app quit waits for background player teardown threads to
/// finish before exiting. Long enough for VideoToolbox to detach cleanly,
/// bounded so a wedged decoder cannot hang quit indefinitely.
const QUIT_TEARDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// Counts background `lumina-player-teardown` threads so app quit can wait
/// for every retired player to finish tearing down before the process exits.
#[derive(Default)]
pub(crate) struct PlayerRetireTracker {
    in_flight: Mutex<usize>,
    done: Condvar,
}

struct RetireGuard {
    tracker: Arc<PlayerRetireTracker>,
}

impl Drop for RetireGuard {
    fn drop(&mut self) {
        let mut count = self
            .tracker
            .in_flight
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *count = count.saturating_sub(1);
        if *count == 0 {
            self.tracker.done.notify_all();
        }
    }
}

impl PlayerRetireTracker {
    /// Drops `value` on a background thread tracked until `Drop` finishes.
    /// If thread creation fails, `spawn` drops the closure inline, releasing
    /// `value` and decrementing the counter immediately.
    pub(crate) fn retire<T: Send + 'static>(self: &Arc<Self>, value: T) {
        {
            let mut count = self
                .in_flight
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *count += 1;
        }
        let guard = RetireGuard {
            tracker: Arc::clone(self),
        };
        if let Err(err) = std::thread::Builder::new()
            .name("lumina-player-teardown".to_string())
            .spawn(move || {
                drop(value);
                drop(guard);
            })
        {
            log::warn!("could not spawn player teardown thread: {err}; dropped inline");
        }
    }

    /// Waits up to `timeout` for every tracked teardown thread to finish.
    /// Returns `true` when none remain in flight.
    pub(crate) fn wait_all(&self, timeout: Duration) -> bool {
        let guard = self
            .in_flight
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (remaining, _) = self
            .done
            .wait_timeout_while(guard, timeout, |count| *count > 0)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *remaining == 0
    }

    /// Number of retired players currently tearing down in the background.
    pub(crate) fn in_flight(&self) -> usize {
        *self
            .in_flight
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Retires a player off the UI thread so AVFoundation teardown (`dispatch_sync`
/// on the frame pump and `replaceCurrentItemWithPlayerItem:nil`) never blocks
/// the main thread when VideoToolbox is busy. Tracked on `tracker` so app quit
/// can wait for teardown to finish before exiting. Tests drop inline for
/// determinism.
pub(super) fn retire_video_player(
    tracker: &Arc<PlayerRetireTracker>,
    player: Option<crate::player::NativeVideoPlayer>,
) {
    let Some(mut player) = player else {
        return;
    };
    player.pause();
    #[cfg(test)]
    {
        let _ = tracker;
        drop(player);
    }
    #[cfg(not(test))]
    {
        tracker.retire(player);
    }
}

/// How often the fallback tick checks for a stalled display-frame loop.
/// A hidden window (minimised, covered, another Space, app hidden) gets no
/// display frames, but audio plays on, so the loop range, end of clip and
/// resume progress still need ticks.
const FALLBACK_TICK: Duration = Duration::from_millis(100);

/// Runs one frame tick on `window`'s next display frame, then schedules the
/// next while ticks are still needed there. Stops on its own when playback
/// stops or the video moves to the other window. While the window is hidden
/// the fallback tick (`ensure_fallback_tick`) takes over.
fn schedule_video_frame(window: &mut Window, app: WeakEntity<LuminaApp>) {
    window.on_next_frame(move |window, cx| {
        let id = window.window_handle().window_id();
        let (again, refresh_here) = app
            .update(cx, |app, cx| {
                // A loop superseded by one on another window (the video moved
                // while this callback waited) ends without touching state.
                if app.video.frame_loop_window != Some(id) {
                    return (false, false);
                }
                if !app.video.ticker_active {
                    app.video.frame_loop_window = None;
                    return (false, false);
                }
                if !app.presents_video(window) {
                    // The video moved windows: the other one arms on repaint.
                    app.video.frame_loop_window = None;
                    app.repaint_for_video_frame(cx);
                    return (false, false);
                }
                app.video.last_display_tick = Some(Instant::now());
                // This is the PiP window when in PiP. It is leased to this
                // callback, so a repaint must come back here as a flag.
                if app.video.in_pip {
                    app.video.pip_tick_repaint = Some(false);
                }
                app.video_frame_tick(cx);
                let refresh_here = app.video.pip_tick_repaint.take() == Some(true);
                let again = app.video.ticker_active && app.presents_video(window);
                if !again {
                    app.video.frame_loop_window = None;
                }
                (again, refresh_here)
            })
            .unwrap_or((false, false));
        if refresh_here {
            window.refresh();
        }
        if again {
            schedule_video_frame(window, app);
        }
    });
}

impl LuminaApp {
    /// Duration used to validate a resume position: player metadata first,
    /// then the session item's catalog duration before the player loads.
    fn resume_duration(&self) -> f64 {
        if self.video.duration.is_finite() && self.video.duration > 0.0 {
            return self.video.duration;
        }
        self.video
            .item
            .as_ref()
            .or(self.selected_item.as_ref())
            .filter(|item| item.media_type == MediaType::Video)
            .map(|item| item.duration_secs())
            .filter(|secs| secs.is_finite() && *secs > 0.0)
            .unwrap_or(0.0)
    }

    /// Media id whose player owns the current resume point.
    ///
    /// The grid tracks the id that was actually loaded, so switching videos
    /// cannot attribute the old position to the new selection. Tests that run
    /// without a catalog fall back to the selected video; production always has
    /// a grid state while a library is open.
    fn active_resume_media_id(&self) -> Option<MediaId> {
        if let Some(state) = self.grid_state.as_ref() {
            return state.video_resume.current();
        }
        #[cfg(test)]
        {
            self.selected_item
                .as_ref()
                .filter(|item| item.media_type == MediaType::Video)
                .map(|item| item.id)
        }
        #[cfg(not(test))]
        {
            None
        }
    }

    /// Best known current playback position. The tracked playback time wins
    /// while an async seek is in flight so rapid relative/chapter seeks
    /// accumulate; otherwise the backend position wins when usable.
    pub(crate) fn current_player_position(&self) -> f64 {
        if self.video.seek_refresh_until.is_some() {
            return self.video.playback_time;
        }
        match self.video.player.as_ref().map(|player| player.position()) {
            Some(position) if position.is_finite() && position > 0.0 => position,
            _ => self.video.playback_time,
        }
    }

    /// Records a resume point for the active video. Returns false when the
    /// value is invalid, the duration is unknown, or there is no active media.
    fn record_video_resume(&self, seconds: f64) -> bool {
        let duration = self.resume_duration();
        if !seconds.is_finite() || seconds <= 0.0 || duration <= 0.0 {
            return false;
        }
        if let Some(state) = self.grid_state.as_ref() {
            return state.video_resume.record_current(seconds, duration);
        }
        #[cfg(test)]
        {
            let Some(id) = self.active_resume_media_id() else {
                return false;
            };
            self.config.resume_positions.record(id, seconds, duration);
            true
        }
        #[cfg(not(test))]
        {
            false
        }
    }

    /// Commits the current playback position to the resume map.
    fn persist_video_resume_now(&self) -> bool {
        self.record_video_resume(self.current_player_position())
    }

    /// Throttled resume update during playback, called from the frame tick.
    ///
    /// Updates only when the position moved by at least RESUME_PROGRESS_INTERVAL
    /// since the last saved point, then persists through the normal config save
    /// path so a quit or crash loses at most one interval. A position inside the
    /// end margin clears the stale point once so a finished video does not
    /// reopen near the end.
    pub(crate) fn note_video_resume_progress(&mut self) {
        let position = self.video.playback_time;
        if !position.is_finite() || position <= 0.0 {
            return;
        }
        let duration = self.resume_duration();
        let Some(id) = self.active_resume_media_id() else {
            return;
        };
        let saved = self
            .grid_state
            .as_ref()
            .and_then(|state| state.video_resume.saved(id))
            .or_else(|| self.config.resume_positions.get(id));

        if resume_start_time(Some(position), duration) <= 0.0 {
            // At the start (first second) or inside the end margin the saved
            // point is stale for this playback; clear it once.
            if saved.is_some() && self.record_video_resume(position) {
                self.save_config();
            }
            return;
        }
        if let Some(saved) = saved {
            if (position - saved).abs() < RESUME_PROGRESS_INTERVAL {
                return;
            }
        }
        if self.record_video_resume(position) {
            self.save_config();
        }
    }

    /// The open clip cannot play: a failed load, or a decode error mid-clip.
    /// Drops the player and shows the playback-failed card (or the missing
    /// card when the file is gone). Keeps `video.item` so Try Again and
    /// Reveal work.
    pub(crate) fn record_video_failure(&mut self, error: String) {
        self.stop_video_ticker();
        // A mid-clip failure keeps the position reached, as every stop does
        // (a failed load has no player and no position to keep).
        if self.video.player.is_some() && self.persist_video_resume_now() {
            self.save_config();
        }
        retire_video_player(&self.video.retire_tracker, self.video.player.take());
        self.video.surface = None;
        // A failed clip has no resume point to finish.
        if let Some(state) = self.grid_state.as_ref() {
            state.video_resume.finish();
        }
        self.video.is_playing = false;
        self.video.load_error = Some(error);
        // ponytail: one stat on the UI thread, where the load already
        // failed; the catalog marks it missing when the watcher sees it.
        self.video.load_file_gone = !self
            .video
            .item
            .as_ref()
            .is_some_and(|item| item.path.exists());
        // No popover left open above the dimmed transport.
        self.video.speed_menu_open = false;
        self.video.tracks.audio_menu_open = false;
        self.close_bookmarks_menu();
    }

    pub fn stop_video_player(&mut self) {
        self.stop_video_player_inner(false);
    }

    /// Stops playback, closes PiP if active, and waits for both the active
    /// player and any previously retired players to finish tearing down before
    /// the process exits. Exiting with AVFoundation mid-decode into GPU-shared
    /// IOSurfaces can freeze macOS or trigger a GPU restart.
    pub(crate) fn stop_video_player_for_quit(&mut self, cx: &mut Context<Self>) {
        self.stop_video_player_inner(true);
        if self.video.in_pip {
            self.video.in_pip = false;
            self.remove_pip_window(cx);
        }
        if !self.video.retire_tracker.wait_all(QUIT_TEARDOWN_TIMEOUT) {
            log::warn!(
                "timed out waiting for {} video player teardown(s) before exit",
                self.video.retire_tracker.in_flight(),
            );
        }
    }

    fn stop_video_player_inner(&mut self, sync_teardown: bool) {
        self.video.load_generation = self.video.load_generation.wrapping_add(1);
        self.stop_video_ticker();
        if let Some(ref mut player) = self.video.player {
            player.pause();
        }
        // Commit the position before dropping the handle. This runs on viewer
        // close, media change, floating-PiP close, and library shutdown.
        self.persist_video_resume_now();
        if !self.is_fullscreen_viewer {
            // The viewer is closing (or PiP is): drop resume points whose media
            // left the catalog. The save that follows this stop persists the
            // pruned map. Keep the set bounded so this stays a short batch.
            if let Some(state) = self
                .grid_state
                .as_ref()
                .filter(|state| !state.video_resume.positions.is_empty())
            {
                let engine = state.engine.clone();
                state
                    .video_resume
                    .prune_missing(|id| engine.get_item_by_id(id).is_some());
            }
        }
        if let Some(state) = self.grid_state.as_ref() {
            state.video_resume.finish();
        }
        let player = self.video.player.take();
        if sync_teardown {
            drop(player);
        } else {
            retire_video_player(&self.video.retire_tracker, player);
        }
        self.video.surface = None;
        if let Some(frame) = self.video.pip_frame.take() {
            self.retire_image(frame);
        }
        self.video.item = None;
        self.video.pending_load_seek = None;
        self.video.is_playing = false;
        // Closing the viewer, changing media, or otherwise stopping playback
        // must never leave a scrub drag armed against a stale destination.
        self.video.is_scrubbing = false;
        self.video.scrub_time = None;
        self.video.last_scrub_seek = None;
        self.video.seek_refresh_until = None;
        self.video.resume_after_scrub = false;
        // A range, tracks, menus and bookmarks belong to one open video.
        self.video.loop_range = Default::default();
        self.video.tracks = Default::default();
        self.video.speed_menu_open = false;
        self.video.bookmarks = Default::default();
        // And its load failure.
        self.video.load_error = None;
        self.video.load_file_gone = false;
        self.video.failed_focus = None;
        self.clear_scrub_strip();
    }

    /// Shows a decoded video frame wherever the session is presented.
    pub(crate) fn show_video_frame(&mut self, image: Arc<RenderImage>) {
        if !self.video.in_pip {
            self.set_viewer_image(Some(image));
            return;
        }
        if let Some(old) = self.video.pip_frame.replace(image) {
            self.retire_image(old);
        }
    }

    /// Starts frame ticks only when they are not already running.
    ///
    /// The paused post-seek refresh arms a deadline on every coalesced seek;
    /// restarting each time would queue a redundant first tick. `ticker_active`
    /// is the authoritative flag (cleared by `stop_video_ticker`).
    fn ensure_video_ticker(&mut self) {
        if !self.video.ticker_active {
            self.start_video_ticker();
        }
    }

    /// Arms the bounded post-seek frame refresh for a paused player.
    ///
    /// While playing, the normal playback ticker already refreshes frames, so
    /// this is a no-op. Seek code calls it after every real seek (including the
    /// coalesced seeks issued during a scrub drag) so the picture can catch up
    /// without blocking the UI thread.
    pub(super) fn arm_seek_refresh(&mut self) {
        if self.video.is_playing || self.video.player.is_none() {
            return;
        }
        self.video.seek_refresh_until = Some(Instant::now() + SEEK_REFRESH_WINDOW);
        self.video.step_from = None;
        self.ensure_video_ticker();
    }

    /// Starts frame ticks. The window presenting the video runs them on its
    /// display frames (see [`Self::arm_video_frame_loop`]); this first tick
    /// goes through the UI channel, whose handler repaints that window so
    /// its render arms the loop and starts the fallback tick. So callers
    /// need no window, but must start ticks here, not by setting the flag.
    pub fn start_video_ticker(&mut self) {
        self.video.ticker_active = true;
        // A stamp from an earlier run must not hold off the fallback.
        self.video.last_display_tick = None;
        // Unbounded, so this never blocks; a closed receiver means the app
        // is gone.
        let _ = self.ui_tx.try_send(UiMessage::VideoFrameTick);
    }

    /// Keeps a slow timer ticking while ticks are needed, for the times the
    /// presenting window is hidden and gets no display frames. It does
    /// nothing while the display-frame loop is ticking.
    pub(crate) fn ensure_fallback_tick(&mut self, cx: &mut Context<Self>) {
        if self.video.fallback_tick.is_some() {
            return;
        }
        self.video.fallback_tick = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(FALLBACK_TICK).await;
            let go = this
                .update(cx, |app, cx| {
                    if !app.video.ticker_active {
                        app.video.fallback_tick = None;
                        return false;
                    }
                    let stalled = app
                        .video
                        .last_display_tick
                        .is_none_or(|at| at.elapsed() >= FALLBACK_TICK);
                    if stalled {
                        app.video_frame_tick(cx);
                    }
                    true
                })
                .unwrap_or(false);
            if !go {
                break;
            }
        }));
    }

    pub fn stop_video_ticker(&mut self) {
        // A scheduled display-frame tick sees this and does not reschedule.
        self.video.ticker_active = false;
    }

    /// True when `window` is where the video shows: the PiP window while in
    /// PiP, otherwise the main window.
    fn presents_video(&self, window: &Window) -> bool {
        let is_pip_window = self
            .floating_pip_window
            .is_some_and(|pip| pip.window_id() == window.window_handle().window_id());
        is_pip_window == self.video.in_pip
    }

    /// Schedules the frame tick on `window`'s next display frame while
    /// ticks are needed and the window presents the video. Both windows'
    /// renders call it. A tick polled from a timer thread instead drifted
    /// against the display and held frames for one or three refreshes.
    pub(crate) fn arm_video_frame_loop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = window.window_handle().window_id();
        if self.video.ticker_active
            && self.video.frame_loop_window != Some(id)
            && self.presents_video(window)
        {
            // Keyed by window, not a flag: closing PiP drops its pending
            // callback, which would otherwise leave the loop marked armed.
            self.video.frame_loop_window = Some(id);
            schedule_video_frame(window, cx.entity().downgrade());
        }
    }

    pub fn toggle_video_play(&mut self, cx: &mut Context<Self>) {
        // A clip that failed to load has nothing to play.
        if self.video_unplayable() {
            return;
        }
        // A play/pause the user chose (Space mid-drag, PiP controls) wins
        // over the scrub's own resume on release.
        self.video.resume_after_scrub = false;
        if let Some(ref mut player) = self.video.player {
            if self.video.is_playing {
                player.pause();
                self.video.is_playing = false;
                self.stop_video_ticker();
                // Pausing is a deliberate stopping point: commit the position
                // through the normal config save path instead of waiting for
                // the next periodic save.
                self.persist_video_resume_now();
                self.save_config();
            } else {
                rewind_if_ended(
                    player,
                    &mut self.video.playback_time,
                    self.video.duration,
                    &self.video.loop_range,
                );
                player.play();
                self.video.is_playing = true;
                // Continuous playback owns frame updates; a paused seek refresh
                // must not race the play ticker.
                self.video.seek_refresh_until = None;
                self.start_video_ticker();
            }
            if self.is_fullscreen_viewer && !self.video.in_pip && self.slideshow.is_none() {
                self.trigger_stage_cue(
                    if self.video.is_playing {
                        crate::motion::StageCueKind::Play
                    } else {
                        crate::motion::StageCueKind::Pause
                    },
                    cx,
                );
            }
            cx.notify();
        } else {
            self.video.is_playing = !self.video.is_playing;
            if self.is_fullscreen_viewer && !self.video.in_pip && self.slideshow.is_none() {
                self.trigger_stage_cue(
                    if self.video.is_playing {
                        crate::motion::StageCueKind::Play
                    } else {
                        crate::motion::StageCueKind::Pause
                    },
                    cx,
                );
            }
            cx.notify();
        }
    }

    pub fn seek_video_relative(&mut self, delta_secs: f64, cx: &mut Context<Self>) {
        if self.video.player.is_none() {
            // Still loading: the seek lands when the player does.
            if self.video.item.is_some() && self.video.load_error.is_none() {
                let duration = self.video_scrub_duration();
                let maximum = if duration > 0.0 { duration } else { 3600.0 };
                let target = (self.video.playback_time + delta_secs).clamp(0.0, maximum);
                self.seek_video_to_time(target);
                if self.is_fullscreen_viewer
                    && !self.video.in_pip
                    && self.slideshow.is_none()
                    && delta_secs.abs() > 0.0
                {
                    self.trigger_stage_cue(
                        if delta_secs < 0.0 {
                            crate::motion::StageCueKind::SeekBack
                        } else {
                            crate::motion::StageCueKind::SeekForward
                        },
                        cx,
                    );
                }
                cx.notify();
            }
            return;
        }
        let max_d = if self.video.duration > 0.0 {
            self.video.duration
        } else {
            3600.0
        };
        let base = self.current_player_position();
        let target = (base + delta_secs).clamp(0.0, max_d);
        self.seek_video_to_time(target);
        if self.is_fullscreen_viewer
            && !self.video.in_pip
            && self.slideshow.is_none()
            && delta_secs.abs() > 0.0
        {
            self.trigger_stage_cue(
                if delta_secs < 0.0 {
                    crate::motion::StageCueKind::SeekBack
                } else {
                    crate::motion::StageCueKind::SeekForward
                },
                cx,
            );
        }
        cx.notify();
    }

    /// Test helper: seek to `pct` of the duration (PiP now scrubs through
    /// `begin_video_scrub` like the viewer).
    #[cfg(test)]
    pub fn seek_video_percent(&mut self, pct: f64, cx: &mut Context<Self>) {
        if self.video.player.is_none() {
            return;
        }
        let target = scrub_target_time(self.video.duration, pct);
        self.seek_video_to_time(target);
        cx.notify();
    }

    /// Duration used for scrub math: player metadata when loaded, otherwise the
    /// selected item's catalog duration (the transport shows the same value).
    pub(crate) fn video_scrub_duration(&self) -> f64 {
        if self.video.duration > 0.0 {
            self.video.duration
        } else {
            self.selected_item
                .as_ref()
                .map(|item| item.duration_secs())
                .unwrap_or(0.0)
        }
    }

    /// Moves the player and the tracked position to target without fetching a
    /// frame. This is the cheap half of a seek, used for coalesced drag
    /// updates: a chasing seek, so a long-GOP clip lands each one instead of
    /// cancelling it. The player may still be on an earlier target, so the
    /// refresh takes the first frame after the position moves (as frame
    /// stepping does); release seeks exactly.
    fn apply_video_scrub_position(&mut self, target: f64) {
        self.video.playback_time = target;
        let mut from = None;
        if let Some(ref mut player) = self.video.player {
            from = Some(player.position());
            player.seek_scrub(target);
        } else if self.video.item.is_some() && self.video.load_error.is_none() {
            self.video.pending_load_seek = Some(target);
        }
        if let Some(from) = from {
            self.arm_seek_refresh();
            self.video.step_from = Some(from);
        }
    }

    /// Seeks and renders the resulting frame. This is the existing click/keyboard
    /// seek behavior and also runs when a scrub drag is committed on release.
    pub(crate) fn seek_video_to_time(&mut self, target: f64) {
        self.video.playback_time = target;
        let mut rendered = false;
        let mut seeked = false;
        let mut frame = None;
        if let Some(ref mut player) = self.video.player {
            player.seek(target);
            seeked = true;
            // Fast path: AVFoundation sometimes has the destination frame
            // ready synchronously (for example when it is already decoded).
            if let Some(img) = player
                .next_frame()
                .and_then(|frame| video_frame_to_gpui_image(frame).ok())
            {
                frame = Some(img);
            }
            if let Some(surface) = player.take_surface() {
                self.video.surface = Some(surface);
            }
        } else if self.video.item.is_some() && self.video.load_error.is_none() {
            self.video.pending_load_seek = Some(target);
        }
        if let Some(img) = frame {
            self.show_video_frame(img);
            rendered = true;
        }
        if rendered {
            self.video.seek_refresh_until = None;
        } else if seeked {
            self.arm_seek_refresh();
        }
    }

    /// Starts a direct scrub at pct (0..=1) and seeks the player there.
    ///
    /// Called on pointer-down over the timeline. The destination is tracked in
    /// scrub_time so the transport can render time/playhead feedback even when
    /// the backend is not loaded (for example while a video is still opening).
    pub fn begin_video_scrub(&mut self, pct: f64, cx: &mut Context<Self>) {
        let target = scrub_target_time(self.video_scrub_duration(), pct);
        // Scrubbing a playing video pauses it (no audio thrash); release
        // resumes. Not toggle_video_play: a press is no stopping point to save.
        if self.video.is_playing {
            if let Some(ref mut player) = self.video.player {
                player.pause();
            }
            self.video.is_playing = false;
            self.stop_video_ticker();
            self.video.resume_after_scrub = true;
        }
        // A press on a full-screen transport that is fading out brings the
        // HUD back; the scrub then keeps it up until release.
        self.wake_immersive_hud(cx);
        self.video.is_scrubbing = true;
        self.video.scrub_time = Some(target);
        self.video.last_scrub_seek = Some(Instant::now());
        self.apply_video_scrub_position(target);
        cx.notify();
    }

    /// Updates the scrub destination while the pointer moves.
    ///
    /// scrub_time always follows the pointer; the player seek is coalesced to
    /// at most one per SCRUB_SEEK_INTERVAL so a drag cannot queue a seek per
    /// display frame. The final destination is committed by
    /// Self::end_video_scrub on release.
    pub fn update_video_scrub(&mut self, pct: f64, cx: &mut Context<Self>) {
        if !self.video.is_scrubbing {
            return;
        }
        let target = scrub_target_time(self.video_scrub_duration(), pct);
        self.video.scrub_time = Some(target);

        let now = Instant::now();
        let seek_due = self
            .video
            .last_scrub_seek
            .map(|last| now.saturating_duration_since(last) >= SCRUB_SEEK_INTERVAL)
            .unwrap_or(true);
        if seek_due {
            self.video.last_scrub_seek = Some(now);
            self.apply_video_scrub_position(target);
        }
        cx.notify();
    }

    /// Ends the scrub drag and commits the last destination as a real seek.
    ///
    /// A no-op when no drag is active, so releasing the pointer elsewhere in
    /// the app can safely call this.
    pub fn end_video_scrub(&mut self, cx: &mut Context<Self>) {
        if !self.video.is_scrubbing {
            return;
        }
        self.video.is_scrubbing = false;
        self.video.last_scrub_seek = None;
        let committed = self.video.scrub_time.take();
        if let Some(target) = committed {
            self.seek_video_to_time(target);
        }
        if std::mem::take(&mut self.video.resume_after_scrub)
            && !self.video.is_playing
            && !self.video_unplayable()
        {
            let at_end = committed.is_some_and(|t| {
                self.video.duration > 0.0 && t >= self.video.duration - END_REWIND_SECS
            });
            if committed.is_some() && !at_end {
                if let Some(ref mut player) = self.video.player {
                    player.play();
                    self.video.is_playing = true;
                    self.video.seek_refresh_until = None;
                    self.start_video_ticker();
                } else {
                    self.video.is_playing = true;
                }
            } else {
                self.toggle_video_play(cx);
            }
        }
        cx.notify();
    }

    /// Steps whole frames at the video's real frame rate, then shows the
    /// frame the player landed on.
    pub fn step_video_frame(&mut self, frames: isize, cx: &mut Context<Self>) {
        // Frame stepping is a paused operation (QuickTime pauses too).
        if self.video.is_playing {
            self.toggle_video_play(cx);
        }
        let Some(player) = self.video.player.as_mut() else {
            return;
        };
        let from = player.position();
        player.step_frames(frames as i32);
        // Stepping is asynchronous in AVFoundation; re-seeking here could undo
        // it, so poll until the position moves off `from` (see the ticker).
        self.video.playback_time = player.position();
        self.arm_seek_refresh();
        self.video.step_from = Some(from);
        cx.notify();
    }

    /// Test helper: the next speed, through the real (saving) path.
    #[cfg(test)]
    pub fn cycle_video_speed(&mut self, cx: &mut Context<Self>) {
        let next = match self.video.playback_speed {
            s if s < 0.75 => 1.0,
            s if s < 1.25 => 1.5,
            s if s < 1.75 => 2.0,
            _ => 0.5,
        };
        self.set_video_speed(next, cx);
    }

    /// Mute or unmute. A clip that failed to load is left alone.
    pub fn toggle_video_mute(&mut self, cx: &mut Context<Self>) {
        if self.video_unplayable() {
            return;
        }
        self.video.is_muted = !self.video.is_muted;
        if let Some(ref mut player) = self.video.player {
            player.set_muted(self.video.is_muted);
        }
        self.config.video_muted = self.video.is_muted;
        self.save_config();
        cx.notify();
    }

    /// Loop on or off. A clip that failed to load is left alone.
    pub fn toggle_video_loop(&mut self, cx: &mut Context<Self>) {
        if self.video_unplayable() {
            return;
        }
        self.video.is_looping = !self.video.is_looping;
        self.sync_player_looping();
        cx.notify();
    }

    pub fn set_video_speed(&mut self, speed: f32, cx: &mut Context<Self>) {
        self.video.playback_speed = speed;
        self.video.speed_menu_open = false;
        if let Some(ref mut player) = self.video.player {
            player.set_rate(speed);
        }
        self.config.video_speed = Some(speed);
        self.save_config();
        cx.notify();
    }

    pub fn toggle_video_speed_menu(&mut self, cx: &mut Context<Self>) {
        self.video.speed_menu_open = !self.video.speed_menu_open;
        self.video.tracks.audio_menu_open = false;
        self.close_bookmarks_menu();
        cx.notify();
    }

    pub fn set_video_hover_scrub(&mut self, hover_pct: Option<f32>, cx: &mut Context<Self>) {
        if let Some(pct) = hover_pct {
            let duration = self.video_scrub_duration();
            let pct_clamped = pct.clamp(0.0, 1.0);
            self.video.hover_pct = Some(pct_clamped);
            self.video.hover_time = Some(duration * (pct_clamped as f64));
        } else {
            self.video.hover_pct = None;
            self.video.hover_time = None;
        }
        cx.notify();
    }
}

impl LuminaApp {
    /// Replaces the shown item with a fresh catalog copy, keeping the size the
    /// player reported for an open video (the catalog has none for videos).
    pub(crate) fn set_selected_from_catalog(&mut self, mut item: MediaItem) {
        if let Some(playing) = self.video.item.as_ref().filter(|v| v.id == item.id) {
            fill_missing_dimensions(&mut item, playing.width, playing.height);
        }
        self.selected_item = Some(item);
    }
}

/// Takes the player's frame size when the catalog has none.
pub(super) fn fill_missing_dimensions(item: &mut MediaItem, width: u32, height: u32) {
    if (item.width == 0 || item.height == 0) && width > 0 && height > 0 {
        item.width = width;
        item.height = height;
    }
}

impl LuminaApp {
    /// Returns the single selected video id (viewer item when open outside PiP,
    /// else single grid/viewer selection if it is a video).
    pub(crate) fn selected_video_id(&self) -> Option<MediaId> {
        if self.is_fullscreen_viewer {
            if !self.video.in_pip {
                if let Some(id) = self
                    .video
                    .item
                    .as_ref()
                    .filter(|item| item.media_type == MediaType::Video)
                    .map(|item| item.id)
                {
                    return Some(id);
                }
            }
            return self
                .selected_item
                .as_ref()
                .filter(|item| item.media_type == MediaType::Video)
                .map(|item| item.id);
        }
        let id = self.single_selected_id()?;
        self.selected_item
            .as_ref()
            .filter(|item| item.id == id && item.media_type == MediaType::Video)
            .map(|item| item.id)
    }

    /// Sets the open video's custom thumbnail to the current playhead frame.
    pub fn set_video_thumbnail_at_playhead(&mut self, cx: &mut Context<Self>) {
        if !self.loop_range_applies() {
            return;
        }
        let Some(id) = self.bookmark_media() else {
            return;
        };
        let Some(engine) = self.grid_state.as_ref().map(|s| s.engine.clone()) else {
            return;
        };
        let at = self.current_player_position();
        let position_ms = if at.is_finite() && at > 0.0 {
            (at * 1000.0).round() as i64
        } else {
            0
        };
        let previous = match engine.set_video_poster(id, position_ms) {
            Ok(prev) => prev,
            Err(err) => {
                self.set_error(format!("Couldn't set video thumbnail: {err:#}"), cx);
                return;
            }
        };
        self.evict_grid_thumbnails(&[id]);
        self.push_undo(crate::app::undo::UndoAction::VideoPoster {
            id,
            before: previous,
            after: Some(position_ms),
        });
        let message = crate::i18n::t("video.thumbnail_set").replace(
            "{time}",
            &crate::app::video_bookmarks::bookmark_time(position_ms),
        );
        self.set_last_action(message.clone());
        self.show_undo_toast(message, cx);
        cx.notify();
    }

    /// Resets the selected or open video's custom thumbnail back to the
    /// default frame.
    pub fn reset_video_thumbnail(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected_video_id() else {
            return;
        };
        let Some(engine) = self.grid_state.as_ref().map(|s| s.engine.clone()) else {
            return;
        };
        let previous = match engine.clear_video_poster(id) {
            Ok(prev) => prev,
            Err(err) => {
                self.set_error(format!("Couldn't reset video thumbnail: {err:#}"), cx);
                return;
            }
        };
        let Some(prev_ms) = previous else {
            let message = crate::i18n::t("video.thumbnail_already_default");
            self.set_last_action(message.clone());
            self.show_toast(message, cx);
            cx.notify();
            return;
        };
        self.evict_grid_thumbnails(&[id]);
        self.push_undo(crate::app::undo::UndoAction::VideoPoster {
            id,
            before: Some(prev_ms),
            after: None,
        });
        let message = crate::i18n::t("video.thumbnail_reset");
        self.set_last_action(message.clone());
        self.show_undo_toast(message, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod dimension_tests {
    use super::{fill_missing_dimensions, PlayerRetireTracker};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    #[core::prelude::v1::test]
    fn player_dimensions_fill_only_missing_ones() {
        let mut item = crate::app::types::get_sample_items()
            .into_iter()
            .find(|i| i.media_type == lumina_core::MediaType::Video)
            .expect("the sample set has a video");
        item.width = 0;
        item.height = 0;
        fill_missing_dimensions(&mut item, 0, 0);
        assert_eq!(
            (item.width, item.height),
            (0, 0),
            "no size from the player keeps —"
        );
        fill_missing_dimensions(&mut item, 1920, 1080);
        assert_eq!(
            (item.width, item.height),
            (1920, 1080),
            "missing dims are filled"
        );
        fill_missing_dimensions(&mut item, 640, 480);
        assert_eq!(
            (item.width, item.height),
            (1920, 1080),
            "catalog dims are never overwritten"
        );
    }

    struct DropGate {
        entered: Option<mpsc::Sender<()>>,
        release: mpsc::Receiver<()>,
        finished: Arc<AtomicBool>,
    }

    impl Drop for DropGate {
        fn drop(&mut self) {
            if let Some(tx) = self.entered.take() {
                let _ = tx.send(());
            }
            let _ = self.release.recv();
            self.finished.store(true, Ordering::Release);
        }
    }

    #[core::prelude::v1::test]
    fn retire_tracker_waits_for_in_flight_teardown_and_respects_timeout() {
        let tracker = Arc::new(PlayerRetireTracker::default());
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let finished = Arc::new(AtomicBool::new(false));

        tracker.retire(DropGate {
            entered: Some(entered_tx),
            release: release_rx,
            finished: Arc::clone(&finished),
        });
        entered_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("teardown thread must enter Drop");

        assert_eq!(tracker.in_flight(), 1, "active teardown must be tracked");
        assert!(
            !tracker.wait_all(Duration::from_millis(15)),
            "wait_all must report false when teardown exceeds the timeout"
        );
        assert!(
            !finished.load(Ordering::Acquire),
            "blocked teardown has not finished yet"
        );

        let _ = release_tx.send(());
        assert!(
            tracker.wait_all(Duration::from_secs(2)),
            "wait_all must unblock once the teardown completes"
        );
        assert!(
            finished.load(Ordering::Acquire),
            "Drop must have run to completion before wait_all returned"
        );
        assert_eq!(tracker.in_flight(), 0, "counter must return to zero");
    }

    struct PanicOnDrop;

    impl Drop for PanicOnDrop {
        fn drop(&mut self) {
            panic!("simulated teardown panic");
        }
    }

    #[core::prelude::v1::test]
    fn retire_tracker_recovers_if_a_teardown_thread_panics() {
        let tracker = Arc::new(PlayerRetireTracker::default());
        tracker.retire(PanicOnDrop);
        assert!(
            tracker.wait_all(Duration::from_secs(2)),
            "a panicking teardown thread must still release its slot"
        );
        assert_eq!(tracker.in_flight(), 0);
    }
}
