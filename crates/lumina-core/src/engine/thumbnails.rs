//! Thumbnail and viewer decode requests through the disk cache.

use crate::*;

/// Largest decode written to the disk cache: the biggest grid thumbnail
/// (`THUMBNAIL_SIZE_MAX` in the UI). Larger decodes (the 2048 px viewer,
/// edit and two-up compare frames) are 12-17 MB raw each and are only ever
/// shown for the item open, so they are decoded per request instead of
/// filling the cache. A cached copy of that size is still read.
const MAX_CACHED_DECODE: u32 = 1280;

/// Which queue a video tile's uncached decode waits in.
#[derive(Clone, Copy)]
enum VideoLane {
    InOrder,
    NewestFirst,
}

/// One tile decode: what it reads and where a video's uncached decode waits.
struct TileJob {
    catalog: Catalog,
    cache: DiskCache,
    decoder: DecoderPipeline,
    item: MediaItem,
    target_size: u32,
    video_lane: VideoLane,
}

impl TileJob {
    /// A tile's decode, run on the general pool. A cache hit (the common
    /// case once a library has been browsed) answers here; only a video
    /// that misses moves to the bounded video lane, so cached video tiles
    /// never queue behind slow AVFoundation decodes. `wanted` is asked
    /// again before that decode, since the video lane can be backed up.
    fn run<W, S, F>(self, wanted: W, skipped: S, callback: F)
    where
        W: Fn() -> bool + Send + 'static,
        S: FnOnce() + Send + 'static,
        F: FnOnce(Option<DecodedFrame>) + Send + 'static,
    {
        if !wanted() {
            skipped();
            return;
        }
        let TileJob {
            catalog,
            cache,
            decoder,
            item,
            target_size,
            video_lane,
        } = self;
        let plan = ThumbnailPlan::new(&catalog, &item, target_size);
        if let Some(frame) = cache.get_cached(
            item.id,
            &item.path,
            item.file_size,
            item.mtime_epoch_ms,
            plan.decode_size,
        ) {
            callback(Some(edits::apply_edits(frame, &plan.edits)));
            return;
        }
        let is_video = item.media_type == MediaType::Video;
        let decode = move || {
            let frame = LuminaEngine::decode_and_cache(
                &catalog,
                &cache,
                &item,
                plan.decode_size,
                plan.cacheable,
            );
            callback(frame.map(|frame| edits::apply_edits(frame, &plan.edits)));
        };
        if !is_video {
            decode();
            return;
        }
        let job = move || {
            if wanted() {
                decode();
            } else {
                skipped();
            }
        };
        match video_lane {
            VideoLane::InOrder => decoder.spawn_video(job),
            VideoLane::NewestFirst => decoder.spawn_video_newest_first(job),
        }
    }
}

/// The edits a tile shows and the decode they need, read once per request.
struct ThumbnailPlan {
    edits: Edits,
    decode_size: u32,
    cacheable: bool,
}

impl ThumbnailPlan {
    fn new(catalog: &Catalog, item: &MediaItem, target_size: u32) -> Self {
        let id = item.id;
        // One read: get_edits joins rotation and the side row.
        let edits = match catalog.get_edits(&[id]) {
            Ok(mut edits) => edits.remove(&id).unwrap_or_default(),
            Err(err) => {
                log::warn!("failed to read edits for {id:?}: {err:?}");
                Edits::default()
            }
        };
        let edits = edits::effective_edits(item.media_type, edits);
        let decode_size =
            edits::edit_decode_size(target_size, edits.crop, (item.width, item.height));
        let cacheable = edits::edit_decode_is_cacheable(target_size, decode_size);
        Self {
            edits,
            decode_size,
            cacheable,
        }
    }
}

impl LuminaEngine {
    pub fn request_thumbnail<F>(&self, id: MediaId, target_size: u32, callback: F)
    where
        F: FnOnce(Option<DecodedFrame>) + Send + 'static,
    {
        let (catalog, cache, decoder) = (
            self.catalog.clone(),
            self.cache.clone(),
            self.decoder.clone(),
        );
        self.decoder.spawn(move || {
            let item = match catalog.get_item_by_id(id) {
                Ok(Some(it)) => it,
                _ => {
                    callback(None);
                    return;
                }
            };
            let job = TileJob {
                catalog,
                cache,
                decoder,
                item,
                target_size,
                video_lane: VideoLane::InOrder,
            };
            job.run(|| true, || {}, callback);
        });
    }

    /// Requests a thumbnail using an already-fetched `MediaItem`, bypassing the
    /// initial catalog query and eliminating SQLite connection lock contention.
    pub fn request_thumbnail_item<F>(&self, item: MediaItem, target_size: u32, callback: F)
    where
        F: FnOnce(Option<DecodedFrame>) + Send + 'static,
    {
        let (catalog, cache, decoder) = (
            self.catalog.clone(),
            self.cache.clone(),
            self.decoder.clone(),
        );
        self.decoder.spawn(move || {
            let job = TileJob {
                catalog,
                cache,
                decoder,
                item,
                target_size,
                video_lane: VideoLane::InOrder,
            };
            job.run(|| true, || {}, callback);
        });
    }

    /// A grid tile's decode: runs before tiles asked for earlier, and only
    /// while `wanted()` still says the tile is on (or near) the screen. A
    /// tile scrolled past calls `skipped` instead and decodes nothing, so
    /// the asker can release its claim and ask again if it comes back.
    pub fn request_grid_thumbnail<W, S, F>(
        &self,
        item: MediaItem,
        target_size: u32,
        wanted: W,
        skipped: S,
        callback: F,
    ) where
        W: Fn() -> bool + Send + 'static,
        S: FnOnce() + Send + 'static,
        F: FnOnce(Option<DecodedFrame>) + Send + 'static,
    {
        let (catalog, cache, decoder) = (
            self.catalog.clone(),
            self.cache.clone(),
            self.decoder.clone(),
        );
        self.decoder.spawn_newest_first(move || {
            let job = TileJob {
                catalog,
                cache,
                decoder,
                item,
                target_size,
                video_lane: VideoLane::NewestFirst,
            };
            job.run(wanted, skipped, callback);
        });
    }

    /// The open item's frame (viewer, compare), on the viewer's own pool so
    /// it never queues behind grid tiles. Otherwise as [`Self::request_thumbnail`].
    pub fn request_viewer_frame<F>(&self, id: MediaId, target_size: u32, callback: F)
    where
        F: FnOnce(Option<DecodedFrame>) + Send + 'static,
    {
        let catalog = self.catalog.clone();
        let cache = self.cache.clone();
        self.decoder
            .spawn_viewer(move || match catalog.get_item_by_id(id) {
                Ok(Some(item)) => {
                    Self::process_thumbnail_request(catalog, cache, item, target_size, callback)
                }
                Ok(None) => callback(None),
                Err(err) => {
                    log::warn!("failed to read item {id:?} for the viewer: {err:?}");
                    callback(None);
                }
            });
    }

    /// Decodes `id` at `target_size` with no edits and no rotation: the
    /// source frame for edit mode's live preview.
    pub fn request_unedited_frame<F>(&self, id: MediaId, target_size: u32, callback: F)
    where
        F: FnOnce(Option<DecodedFrame>) + Send + 'static,
    {
        let catalog = self.catalog.clone();
        let cache = self.cache.clone();
        // The edit preview's source: shown now, so the viewer's lane.
        self.decoder
            .spawn_viewer(move || match catalog.get_item_by_id(id) {
                Ok(Some(item)) => callback(Self::decode_through_cache(
                    &catalog,
                    &cache,
                    &item,
                    target_size,
                    true,
                )),
                Ok(None) => callback(None),
                Err(err) => {
                    log::warn!("failed to read item {id:?} for an unedited frame: {err:?}");
                    callback(None);
                }
            });
    }

    fn process_thumbnail_request<F>(
        catalog: Catalog,
        cache: DiskCache,
        item: MediaItem,
        target_size: u32,
        callback: F,
    ) where
        F: FnOnce(Option<DecodedFrame>),
    {
        let plan = ThumbnailPlan::new(&catalog, &item, target_size);
        let frame =
            Self::decode_through_cache(&catalog, &cache, &item, plan.decode_size, plan.cacheable);
        callback(frame.map(|frame| edits::apply_edits(frame, &plan.edits)));
    }

    /// The unedited decode of `item` at `size`: from the disk cache when
    /// present, else decoded and written back only when `cacheable`.
    fn decode_through_cache(
        catalog: &Catalog,
        cache: &DiskCache,
        item: &MediaItem,
        size: u32,
        cacheable: bool,
    ) -> Option<DecodedFrame> {
        if let Some(frame) = cache.get_cached(
            item.id,
            &item.path,
            item.file_size,
            item.mtime_epoch_ms,
            size,
        ) {
            return Some(frame);
        }
        Self::decode_and_cache(catalog, cache, item, size, cacheable)
    }

    /// Decodes `item` at `size`, writing the result to the disk cache when
    /// `cacheable`. For callers that already missed the cache.
    fn decode_and_cache(
        catalog: &Catalog,
        cache: &DiskCache,
        item: &MediaItem,
        size: u32,
        cacheable: bool,
    ) -> Option<DecodedFrame> {
        let decoded = if item.media_type == MediaType::Video {
            let poster_ms = match catalog.video_poster_ms(item.id) {
                Ok(ms) => ms,
                Err(err) => {
                    log::warn!("failed to read video poster for {:?}: {err:?}", item.id);
                    None
                }
            };
            DecoderPipeline::decode_video_at(item.id, &item.path, poster_ms, size)
        } else {
            DecoderPipeline::decode_media(item.id, item.media_type, &item.path, size)
        };
        match decoded {
            Ok(frame) => {
                if cacheable && size <= MAX_CACHED_DECODE {
                    if let Err(err) = cache.put_cached(
                        &item.path,
                        item.file_size,
                        item.mtime_epoch_ms,
                        size,
                        &frame,
                    ) {
                        log::warn!("failed to cache the decode of {:?}: {err:#}", item.path);
                    }
                }
                Some(frame)
            }
            Err(err) => {
                log::warn!("failed to decode thumbnail for {:?}: {err:?}", item.path);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
