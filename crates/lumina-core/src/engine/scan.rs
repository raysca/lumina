//! Library scans and the one-time catalog backfills.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::*;

impl LuminaEngine {
    pub fn cancel_scan(&self) {
        let lock = self.active_scan_cancel.lock();
        lock.store(true, Ordering::SeqCst);
    }

    pub fn rescan(&self) {
        let new_flag = Arc::new(AtomicBool::new(false));
        let generation = {
            let mut lock = self.active_scan_cancel.lock();
            lock.store(true, Ordering::SeqCst);
            *lock = new_flag.clone();
            self.scan_generation.fetch_add(1, Ordering::SeqCst) + 1
        };
        let engine = self.clone();
        let cancel_flag = new_flag;
        let spawned = std::thread::Builder::new()
            .name("lumina-rescan".to_string())
            .spawn(move || {
                engine.run_scan_for_generation(cancel_flag, generation);
            });
        if let Err(err) = spawned {
            log::error!("could not start the rescan thread: {err}");
            let _ = self.event_tx.send(EngineEvent::Error(format!(
                "Could not start the rescan: {err}"
            )));
        }
    }

    #[cfg(test)]
    pub(crate) fn run_scan(&self, cancel_flag: Arc<AtomicBool>) {
        let generation = self.scan_generation.load(Ordering::SeqCst);
        self.run_scan_for_generation(cancel_flag, generation);
    }

    pub(crate) fn run_scan_for_generation(&self, cancel_flag: Arc<AtomicBool>, expected_gen: u64) {
        self.run_scan_with(cancel_flag, expected_gen, dims::read_displayed_size);
    }

    /// [`Self::run_scan`] with the photo-size reader for the one-time size
    /// backfill injected, so tests can hold it.
    fn run_scan_with(
        &self,
        cancel_flag: Arc<AtomicBool>,
        expected_gen: u64,
        measure_photo: impl Fn(&Path) -> Option<(u32, u32)>,
    ) {
        // An unmounted or deleted library folder would make every file look
        // gone; report it instead of marking the library missing.
        if !self.library_root.is_dir() {
            let _ = self.event_tx.send(EngineEvent::Error(format!(
                "Library folder is not available: {}",
                self.library_root.display()
            )));
            if self.scan_generation.load(Ordering::SeqCst) == expected_gen {
                let total_items = self.catalog.total_count().unwrap_or(0);
                let _ = self
                    .event_tx
                    .send(EngineEvent::ScanComplete { total_items });
            }
            return;
        }
        // Before the walk, so a file moved while Lumina was closed is already
        // missing when the walk finds it at its new path, and reconnects.
        match self.catalog.reconcile_files() {
            Ok(missing) if !missing.is_empty() => {
                let _ = self.event_tx.send(EngineEvent::ItemsMissing(missing));
            }
            Ok(_) => {}
            Err(err) => log::warn!("checking catalogued files failed: {err:#}"),
        }
        let (batch_tx, batch_rx) = unbounded();
        // An empty map would re-insert every file and overwrite edited dates
        // and places, so a failed read stops the scan instead.
        let known_signatures = match self.catalog.get_file_signatures() {
            Ok(signatures) => signatures,
            Err(err) => {
                log::error!("scan aborted, catalog file list unreadable: {err:#}");
                let _ = self
                    .event_tx
                    .send(EngineEvent::Error(format!("Library scan failed: {err:#}")));
                // Not self.total_count(): its own banner would replace this one.
                if self.scan_generation.load(Ordering::SeqCst) == expected_gen {
                    let total_items = self.catalog.total_count().unwrap_or(0);
                    let _ = self
                        .event_tx
                        .send(EngineEvent::ScanComplete { total_items });
                }
                return;
            }
        };
        let scanner =
            Scanner::new_with_cancel(self.library_root.clone(), batch_tx, cancel_flag.clone())
                .with_known_signatures(known_signatures);

        let catalog = self.catalog.clone();
        let event_tx = self.event_tx.clone();

        // Ingestion worker thread to consume discovered items and commit into SQLite in batches
        let ingest_handle = std::thread::spawn(move || {
            let mut save_failure_reported = false;
            for event in batch_rx {
                match event {
                    EngineEvent::BatchDiscovered { items } => {
                        match catalog.insert_or_update_batch(&items) {
                            Ok(inserted) => {
                                let _ =
                                    event_tx.send(EngineEvent::BatchDiscovered { items: inserted });
                            }
                            Err(err) => {
                                log::error!("saving {} scanned items failed: {err:#}", items.len());
                                if !save_failure_reported {
                                    save_failure_reported = true;
                                    let _ = event_tx.send(EngineEvent::Error(format!(
                                        "Could not save scanned items: {err:#}"
                                    )));
                                }
                            }
                        }
                    }
                    counting @ EngineEvent::ScanCounting { .. } => {
                        let _ = event_tx.send(counting);
                    }
                    progress @ EngineEvent::ScanProgress { .. } => {
                        let _ = event_tx.send(progress);
                    }
                    // The scanner's unreadable-folder notice; a save
                    // failure's banner matters more and stays.
                    error @ EngineEvent::Error(_) if !save_failure_reported => {
                        let _ = event_tx.send(error);
                    }
                    EngineEvent::ScanComplete { .. } => {
                        break;
                    }
                    _ => {}
                }
            }
        });

        let scan_res = scanner.scan_files();
        let saw_xmp = scanner.saw_xmp();
        let _ = ingest_handle.join();

        if let Ok(total_items) = scan_res {
            if !cancel_flag.load(Ordering::Relaxed) {
                // Videos catalogued before the scanner read their size are
                // unchanged on disk, so the incremental scan skips them.
                if let Err(e) = self.catalog.fill_video_sizes(extract_video_size) {
                    log::warn!("video size backfill failed: {e:#}");
                }
                // If an uninterrupted full walk found no `.xmp` files, there
                // are no sidecars from a lost catalog to recover; clear the
                // marker before ScanComplete so post-scan edits/imports never
                // race with a stale recovery pass.
                if !saw_xmp {
                    match self
                        .catalog
                        .get_config(super::sidecars::SIDECAR_RECOVERY_KEY)
                    {
                        Ok(Some(value)) if value == "1" => {
                            if let Err(e) = self
                                .catalog
                                .set_config(super::sidecars::SIDECAR_RECOVERY_KEY, "0")
                            {
                                log::warn!("clearing empty sidecar recovery marker failed: {e:#}");
                            }
                        }
                        Ok(_) => {}
                        Err(e) => {
                            log::warn!("reading empty sidecar recovery marker failed: {e:#}")
                        }
                    }
                }
            }
            // Automatically recompute timeline buckets upon scan completion
            if let Err(e) = self.catalog.compute_timeline_buckets() {
                log::warn!("timeline bucket refresh failed: {e:#}");
            }
            // Only emit ScanComplete if this scan was not superseded by a newer
            // rescan(); a superseded scan must not mark the new scan complete.
            let is_current = self.scan_generation.load(Ordering::SeqCst) == expected_gen;
            if is_current {
                // Use the catalog's authoritative count: a cancelled scan stops
                // the walk early and returns only the partial count reached so far.
                let total_items = self.catalog.total_count().unwrap_or(total_items);
                let _ = self
                    .event_tx
                    .send(EngineEvent::ScanComplete { total_items });
                self.run_backfills(&cancel_flag, expected_gen, measure_photo);
            }
        }
    }

    /// Once per catalog, after ScanComplete so the library opens without
    /// waiting: re-dates items that got their import day as their date
    /// (candidates only, a header read each), then fixes photo sizes stored
    /// before the scanner applied EXIF orientation (re-reading every photo
    /// once, slow on a large RAW or external-disk library). When rows
    /// changed, a second ScanComplete refreshes counts and the timeline, as a
    /// rescan does. A cancelled or superseded scan sends nothing: the next
    /// scan runs the backfills again, and the UI drops a closed library's
    /// events by generation.
    fn run_backfills(
        &self,
        cancel_flag: &AtomicBool,
        expected_gen: u64,
        measure_photo: impl Fn(&Path) -> Option<(u32, u32)>,
    ) {
        if cancel_flag.load(Ordering::Relaxed) {
            return;
        }
        // First: until it runs, edits leave the old sidecars alone.
        let recovered = self
            .recover_library_sidecars(cancel_flag)
            .unwrap_or_else(|e| {
                log::warn!("reading back Lumina's sidecars failed: {e:#}");
                0
            });
        let redated = self
            .catalog
            // Guarded: a parser panic would end the scan thread before the
            // backfill is marked done, and every later scan would hit the
            // same file again.
            .backfill_capture_dates(
                |path| {
                    crate::decoder::catch_panic(path, || crate::scanner::capture_time(path))
                        .flatten()
                },
                cancel_flag,
            )
            .unwrap_or_else(|e| {
                log::warn!("capture date backfill failed: {e:#}");
                0
            });
        let redated = redated
            + self
                .catalog
                .backfill_wall_clock_dates(
                    |path| {
                        crate::decoder::catch_panic(path, || crate::scanner::capture_time(path))
                            .flatten()
                    },
                    cancel_flag,
                )
                .unwrap_or_else(|e| {
                    log::warn!("wall clock date backfill failed: {e:#}");
                    0
                });
        let resized = self
            .catalog
            .backfill_oriented_dims(
                |path| crate::decoder::catch_panic(path, || measure_photo(path)).flatten(),
                cancel_flag,
            )
            .unwrap_or_else(|e| {
                log::warn!("photo size backfill failed: {e:#}");
                0
            });
        match redated + resized + recovered {
            0 => {}
            _ if cancel_flag.load(Ordering::Relaxed)
                || self.scan_generation.load(Ordering::SeqCst) != expected_gen => {}
            _ => {
                let total_items = match self.catalog.total_count() {
                    Ok(total) => total,
                    Err(e) => {
                        log::warn!("counting items after the backfills failed: {e:#}");
                        return;
                    }
                };
                let _ = self
                    .event_tx
                    .send(EngineEvent::ScanComplete { total_items });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{temp_library, TEST_WAIT};
    use std::fs;
    use std::sync::mpsc;
    use std::time::Duration;

    /// Waits for the next ScanComplete, skipping other events.
    fn next_scan_complete(rx: &Receiver<EngineEvent>) {
        let deadline = std::time::Instant::now() + TEST_WAIT;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match rx.recv_timeout(left) {
                Ok(EngineEvent::ScanComplete { .. }) => return,
                Ok(_) => {}
                Err(err) => panic!("no ScanComplete: {err}"),
            }
        }
    }

    /// The size backfill must not hold up ScanComplete (session restore,
    /// counts and the timeline wait for it); a second ScanComplete after it
    /// refreshes counts once sizes changed.
    #[test]
    fn scan_complete_is_sent_before_the_photo_size_backfill() {
        let dir = temp_library("dims_after_scan");
        let media = dir.join("media");
        fs::create_dir_all(&media).expect("media dir");
        crate::decoder::tests::orientation_six_jpeg(&media.join("p.jpg"), 16, 8);
        let db = dir.join("catalog.db");
        let (engine, rx) =
            LuminaEngine::open_with_paths(media, db.clone(), Some(dir.join("cache")))
                .expect("engine opens");
        next_scan_complete(&rx);
        let id = engine.get_item_slice(0..1)[0].id;
        let size = || {
            let item = engine.catalog().get_item_by_id(id).unwrap().unwrap();
            (item.width, item.height)
        };
        assert_eq!(size(), (8, 16), "a new scan stores the displayed size");
        // The startup scan's own backfill must not see the seeded catalog.
        engine.cancel_scan();

        // What an older Lumina left: the unrotated size and no marker.
        rusqlite::Connection::open(&db)
            .and_then(|conn| {
                conn.busy_timeout(Duration::from_secs(5))?;
                conn.execute_batch(
                    "UPDATE media_items SET width = 16, height = 8;
                     DELETE FROM app_config WHERE key = 'dims_oriented_v1';",
                )
            })
            .expect("seed an old catalog");

        let (release, held) = mpsc::channel::<()>();
        let scan = {
            let engine = engine.clone();
            std::thread::spawn(move || {
                let generation = engine.scan_generation.load(Ordering::SeqCst);
                engine.run_scan_with(Arc::new(AtomicBool::new(false)), generation, move |path| {
                    held.recv_timeout(TEST_WAIT)
                        .expect("test releases the backfill");
                    dims::read_displayed_size(path)
                });
            })
        };
        next_scan_complete(&rx);
        assert_eq!(
            size(),
            (16, 8),
            "ScanComplete arrives while the backfill is still measuring"
        );
        release.send(()).expect("backfill waits");
        next_scan_complete(&rx);
        assert_eq!(
            size(),
            (8, 16),
            "the second ScanComplete follows the fixed sizes, so counts refresh"
        );
        scan.join().expect("scan thread");
        drop(engine);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_scan_after_rescan_sets_the_new_scans_flag() {
        let dir = temp_library("cancel_scan");
        let (engine, rx) = LuminaEngine::open_with_paths(dir.clone(), dir.join("catalog.db"), None)
            .expect("engine opens");
        loop {
            match rx.recv_timeout(TEST_WAIT) {
                Ok(EngineEvent::ScanComplete { .. }) => break,
                Ok(_) => {}
                Err(err) => panic!("the startup scan must complete: {err}"),
            }
        }
        let first = engine.active_scan_cancel.lock().clone();
        engine.rescan();
        let second = engine.active_scan_cancel.lock().clone();
        assert!(
            !Arc::ptr_eq(&first, &second),
            "rescan must give the new scan its own flag"
        );
        assert!(
            !second.load(Ordering::SeqCst),
            "the new scan must not start cancelled"
        );
        engine.cancel_scan();
        assert!(
            second.load(Ordering::SeqCst),
            "cancel_scan must set the flag the newest scan polls, or Retry cannot stop it"
        );
        drop(engine);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelled_rescan_reports_catalog_total_count() {
        let dir = temp_library("cancelled_rescan_total");
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode_image(&img)
            .expect("encode fixture");
        for i in 0..3 {
            fs::write(dir.join(format!("p_{i}.jpg")), &jpeg).expect("write fixture");
        }
        let (engine, rx) = LuminaEngine::open_with_paths(dir.clone(), dir.join("catalog.db"), None)
            .expect("engine opens");
        next_scan_complete(&rx);
        assert_eq!(engine.total_count(), 3);

        // Run a pre-cancelled scan: walk stops before visiting all 3 files,
        // yet ScanComplete must report the catalog's 3 items, not 0.
        let cancelled = Arc::new(AtomicBool::new(true));
        engine.run_scan(cancelled);
        loop {
            match rx.recv_timeout(TEST_WAIT) {
                Ok(EngineEvent::ScanComplete { total_items }) => {
                    assert_eq!(
                        total_items, 3,
                        "cancelled rescan must keep the catalog's true total_count"
                    );
                    break;
                }
                Ok(_) => {}
                Err(err) => panic!("expected ScanComplete after cancelled scan: {err}"),
            }
        }
        drop(engine);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_without_xmp_clears_sidecar_recovery_before_scan_complete() {
        let dir = temp_library("no_xmp_recovery");
        fs::write(dir.join("a.jpg"), b"test-jpeg-content").expect("fixture writes");
        let (engine, rx) = LuminaEngine::open_with_paths(dir.clone(), dir.join("catalog.db"), None)
            .expect("engine opens");
        next_scan_complete(&rx);
        engine.cancel_scan();

        // Re-arm recovery and hold `sidecar_writes` across the scan so
        // `recover_library_sidecars` would block if it still needed to run
        // after ScanComplete (fails without the `!saw_xmp` pre-clear).
        engine
            .catalog
            .set_config(super::super::sidecars::SIDECAR_RECOVERY_KEY, "1")
            .expect("re-arm sidecar recovery");

        let hold = engine.sidecar_writes.lock();
        let scan = {
            let engine = engine.clone();
            std::thread::spawn(move || {
                engine.run_scan(Arc::new(AtomicBool::new(false)));
            })
        };
        next_scan_complete(&rx);
        assert_eq!(
            engine
                .catalog
                .get_config(super::super::sidecars::SIDECAR_RECOVERY_KEY)
                .expect("read marker")
                .as_deref(),
            Some("0"),
            "a library without .xmp files clears sidecar_recovery before ScanComplete"
        );
        // Writing a Lumina-owned sidecar now must not trigger background recovery.
        let item = engine.get_item_slice(0..1).remove(0);
        write_sidecar(
            &item.path,
            &SidecarMetadata {
                rating: Some(5),
                ..Default::default()
            },
        )
        .expect("sidecar writes");
        drop(hold);
        scan.join().expect("scan thread");
        assert!(
            matches!(rx.try_recv(), Err(crossbeam_channel::TryRecvError::Empty)),
            "a sidecar written after ScanComplete must not trigger a backfill ScanComplete"
        );
        drop(engine);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn superseded_scan_backfill_does_not_emit_scan_complete() {
        let dir = temp_library("superseded_backfill");
        let media = dir.join("media");
        fs::create_dir_all(&media).expect("media dir");
        crate::decoder::tests::orientation_six_jpeg(&media.join("p.jpg"), 16, 8);
        let db = dir.join("catalog.db");
        let (engine, rx) =
            LuminaEngine::open_with_paths(media, db.clone(), Some(dir.join("cache")))
                .expect("engine opens");
        next_scan_complete(&rx);
        engine.cancel_scan();

        rusqlite::Connection::open(&db)
            .and_then(|conn| {
                conn.busy_timeout(Duration::from_secs(5))?;
                conn.execute_batch(
                    "UPDATE media_items SET width = 16, height = 8;
                     DELETE FROM app_config WHERE key = 'dims_oriented_v1';",
                )
            })
            .expect("seed unoriented dims");

        let (release, held) = mpsc::channel::<()>();
        let scan = {
            let engine = engine.clone();
            std::thread::spawn(move || {
                let generation = engine.scan_generation.load(Ordering::SeqCst);
                engine.run_scan_with(Arc::new(AtomicBool::new(false)), generation, move |path| {
                    held.recv_timeout(TEST_WAIT)
                        .expect("test releases the backfill");
                    dims::read_displayed_size(path)
                });
            })
        };
        next_scan_complete(&rx);
        // Simulate a newer rescan generation without tripping this scan's own flag.
        engine.scan_generation.fetch_add(1, Ordering::SeqCst);
        release.send(()).expect("release backfill");
        scan.join().expect("scan thread");
        assert!(
            matches!(rx.try_recv(), Err(crossbeam_channel::TryRecvError::Empty)),
            "a superseded scan's backfill must not emit ScanComplete"
        );
        drop(engine);
        let _ = fs::remove_dir_all(&dir);
    }
}
