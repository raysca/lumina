#import <Foundation/Foundation.h>
#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import "macos_frames.h"
#include <stdlib.h>
#include <string.h>

@interface LuminaPlayerBridge : NSObject
@property (nonatomic, strong) AVPlayer *player;
@property (nonatomic, strong) AVPlayerItem *playerItem;
@property (nonatomic, assign) BOOL isLooping;
@property (nonatomic, assign) double duration;
@property (nonatomic, assign) int naturalWidth;
@property (nonatomic, assign) int naturalHeight;
@property (nonatomic, assign) int scaledWidth;
@property (nonatomic, assign) int scaledHeight;
@property (nonatomic, assign) float targetRate;
@property (nonatomic, assign) BOOL isPlayingState;
@property (nonatomic, assign) float volume;
@property (nonatomic, assign) BOOL isMuted;
/// Alternative audio tracks of the loaded file; nil when it offers none.
@property (nonatomic, strong) AVMediaSelectionGroup *audioGroup;
/// Chapter starts (NSNumber seconds) and titles, read once per load.
@property (nonatomic, strong) NSArray<NSNumber *> *chapterStarts;
@property (nonatomic, strong) NSArray<NSString *> *chapterTitles;
@end

@implementation LuminaPlayerBridge {
    float _volume;
    BOOL _isMuted;
    /// Tokens of the end-of-item and failed-to-play-to-end observers,
    /// removed in teardown.
    id _endObserver;
    id _failedObserver;
    /// Pulls the item's frames off the UI thread (macos_frames.m).
    LuminaFramePump *_pump;
    /// The mid-clip playback error not yet taken by the app. Written by the
    /// notification on AVFoundation's thread, read on the UI thread. Under
    /// its own lock: the end-of-item block calls AVPlayer while holding
    /// self's, and must never wait on a thread that waits on it.
    NSString *_playbackError;
    NSObject *_errorLock;
    /// The item's failed status was already reported, so it is not again.
    BOOL _statusErrorTaken;
    /// Scrub seek chasing (Apple QA1820): one exact seek in flight, plus the
    /// latest target to seek to when it completes. Guarded by self.
    BOOL _chasing;
    BOOL _hasChaseTarget;
    double _chaseTarget;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        _isLooping = YES;
        _errorLock = [NSObject new];
        _targetRate = 1.0f;
        _isPlayingState = NO;
        _volume = 1.0f;
        _isMuted = NO;
        _duration = 0.0;
        _naturalWidth = 0;
        _naturalHeight = 0;
        _scaledWidth = 0;
        _scaledHeight = 0;
    }
    return self;
}

- (void)dealloc {
    [self teardown];
}

- (void)teardown {
    // The app retires players on a background thread while the end-of-item
    // block can be running on the main thread. Detach under the lock that
    // block takes, then do the slow work on local references, so the block
    // either sees nil or holds its own strong references, and the main
    // thread never waits on AVFoundation teardown.
    id endObserver, failedObserver;
    LuminaFramePump *pump;
    AVPlayer *player;
    AVPlayerItem *item;
    @synchronized (self) {
        endObserver = _endObserver;
        failedObserver = _failedObserver;
        pump = _pump;
        player = _player;
        item = _playerItem;
        _endObserver = nil;
        _failedObserver = nil;
        _pump = nil;
        _player = nil;
        _playerItem = nil;
        // A reload starts with no chase in flight, whether or not the
        // cancelled seek's completion has run yet.
        _chasing = NO;
        _hasChaseTarget = NO;
        // Under the lock too: the end-of-item block reads and writes the
        // playing state on the main thread.
        _isPlayingState = NO;
        _audioGroup = nil;
        _chapterStarts = nil;
        _chapterTitles = nil;
    }
    @synchronized (_errorLock) {
        _playbackError = nil;
    }
    if (endObserver) {
        [[NSNotificationCenter defaultCenter] removeObserver:endObserver];
    }
    if (failedObserver) {
        [[NSNotificationCenter defaultCenter] removeObserver:failedObserver];
    }
    [pump stop];
    _statusErrorTaken = NO;
    if (player) {
        [player pause];
        // Detach the item so decoding stops now, not whenever the player is
        // finally released (which can be after the process starts exiting).
        [player replaceCurrentItemWithPlayerItem:nil];
    }
    for (AVPlayerItemOutput *output in [item.outputs copy]) {
        [item removeOutput:output];
    }
}

/// Loads `path` and waits up to `waitSecs` for the item to be ready to play.
/// Runs on a background thread: AVFoundation reports the item status through
/// the main queue, so a wait on the main thread could never finish (it is
/// skipped there, as with `waitSecs` 0). On failure `*outError` describes the
/// cause for the log.
- (BOOL)loadFile:(NSString *)path
        waitSecs:(double)waitSecs
       duration:(double *)outDuration
          width:(int *)outWidth
         height:(int *)outHeight
           error:(NSString **)outError {
    [self teardown];

    if (!path || path.length == 0) {
        return NO;
    }
    if (![[NSFileManager defaultManager] fileExistsAtPath:path]) {
        return NO;
    }

    NSURL *url = [NSURL fileURLWithPath:path];
    if (!url) {
        return NO;
    }

    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
    if (!asset) {
        return NO;
    }

    // Verify video track exists
    NSArray<AVAssetTrack *> *tracks = [asset tracksWithMediaType:AVMediaTypeVideo];
    if (tracks.count == 0) {
        return NO;
    }

    // Retrieve asset duration
    CMTime dur = [asset duration];
    if (!CMTIME_IS_VALID(dur) || dur.timescale <= 0) {
        return NO;
    }
    _duration = CMTimeGetSeconds(dur);
    if (_duration <= 0.0) {
        return NO;
    }

    // Retrieve video dimensions and handle track rotation (e.g. portrait
    // iPhone videos). A composition renders every frame again, so it is only
    // applied to a rotated track.
    BOOL rotated = !CGAffineTransformIsIdentity([tracks[0] preferredTransform]);
    AVVideoComposition *composition =
        rotated ? [AVVideoComposition videoCompositionWithPropertiesOfAsset:asset] : nil;
    if (composition) {
        _naturalWidth = (int)composition.renderSize.width;
        _naturalHeight = (int)composition.renderSize.height;
    } else {
        AVAssetTrack *track = tracks[0];
        CGSize sz = [track naturalSize];
        CGAffineTransform t = [track preferredTransform];
        if (t.b != 0.0 || t.c != 0.0) {
            _naturalWidth = (int)sz.height;
            _naturalHeight = (int)sz.width;
        } else {
            _naturalWidth = (int)sz.width;
            _naturalHeight = (int)sz.height;
        }
    }

    // The BGRA snapshot is capped at 1080p (it becomes a GPUI image); the
    // surface the viewer paints stays at native size.
    int targetW = _naturalWidth;
    int targetH = _naturalHeight;
    const int MAX_W = 1920;
    const int MAX_H = 1080;
    if (targetW > MAX_W || targetH > MAX_H) {
        float scale = fminf((float)MAX_W / targetW, (float)MAX_H / targetH);
        targetW = (int)roundf(targetW * scale);
        targetH = (int)roundf(targetH * scale);
    }
    targetW = (targetW + 1) & ~1;
    targetH = (targetH + 1) & ~1;
    _scaledWidth = targetW;
    _scaledHeight = targetH;

    _playerItem = [AVPlayerItem playerItemWithAsset:asset];
    if (composition) {
        _playerItem.videoComposition = composition;
    }
    LuminaFramePump *pump = [[LuminaFramePump alloc] initWithItem:_playerItem
                                                    snapshotWidth:_scaledWidth
                                                           height:_scaledHeight];
    @synchronized (self) {
        _pump = pump;
    }

    // The UI thread (the main thread) drives the player; the loop seek and
    // the playing state must not race it, so the end is handled there.
    __weak LuminaPlayerBridge *weakSelf = self;
    _endObserver = [[NSNotificationCenter defaultCenter]
        addObserverForName:AVPlayerItemDidPlayToEndTimeNotification
                    object:_playerItem
                     queue:[NSOperationQueue mainQueue]
                usingBlock:^(NSNotification *__unused note) {
                    [weakSelf onItemEnd];
                }];

    _failedObserver = [[NSNotificationCenter defaultCenter]
        addObserverForName:AVPlayerItemFailedToPlayToEndTimeNotification
                    object:_playerItem
                     queue:nil
                usingBlock:^(NSNotification *note) {
                    NSError *err = note.userInfo[AVPlayerItemFailedToPlayToEndTimeErrorKey];
                    [weakSelf notePlaybackError:err];
                }];

    AVPlayer *player = [AVPlayer playerWithPlayerItem:_playerItem];
    @synchronized (self) {
        _player = player;
    }
    _player.actionAtItemEnd = AVPlayerActionAtItemEndNone;

    // The asset reads above can succeed for a file the item still cannot
    // play (an unsupported container, a damaged index): wait for its verdict.
    if (waitSecs > 0 && ![NSThread isMainThread]) {
        NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:waitSecs];
        while (_playerItem.status == AVPlayerItemStatusUnknown) {
            if (deadline.timeIntervalSinceNow <= 0) {
                if (outError) *outError = @"the player item was not ready in time";
                [self teardown];
                return NO;
            }
            usleep(5000);
        }
    }
    if (_playerItem.status == AVPlayerItemStatusFailed) {
        if (outError) *outError = _playerItem.error.description ?: @"the player item failed";
        [self teardown];
        return NO;
    }

    // Synchronous reads, like duration and tracks above: the asset is local.
    _audioGroup = [asset mediaSelectionGroupForMediaCharacteristic:AVMediaCharacteristicAudible];
    [self readChaptersOfAsset:asset];
    _player.volume = _volume;
    _player.muted = _isMuted;

    if (outDuration) *outDuration = _duration;
    if (outWidth) *outWidth = _naturalWidth;
    if (outHeight) *outHeight = _naturalHeight;

    return YES;
}

- (void)readChaptersOfAsset:(AVAsset *)asset {
    NSMutableArray<NSNumber *> *starts = [NSMutableArray array];
    NSMutableArray<NSString *> *titles = [NSMutableArray array];
    NSArray<AVTimedMetadataGroup *> *groups =
        [asset chapterMetadataGroupsBestMatchingPreferredLanguages:[NSLocale preferredLanguages]];
    for (AVTimedMetadataGroup *group in groups) {
        CMTime start = group.timeRange.start;
        if (!CMTIME_IS_NUMERIC(start)) continue;
        NSArray<AVMetadataItem *> *items =
            [AVMetadataItem metadataItemsFromArray:group.items
                              filteredByIdentifier:AVMetadataCommonIdentifierTitle];
        NSString *title = items.firstObject.stringValue ?: @"";
        [starts addObject:@(CMTimeGetSeconds(start))];
        [titles addObject:title];
    }
    _chapterStarts = starts;
    _chapterTitles = titles;
}

- (void)notePlaybackError:(NSError *)err {
    @synchronized (_errorLock) {
        _playbackError = err.description ?: @"playback failed";
    }
}

/// A playback error after a successful load, once: the failed-to-play-to-end
/// notification, or the item's failed status. Nil when there is none.
- (NSString *)takePlaybackError {
    NSString *taken = nil;
    @synchronized (_errorLock) {
        taken = _playbackError;
        _playbackError = nil;
    }
    if (!taken && !_statusErrorTaken && _playerItem.status == AVPlayerItemStatusFailed) {
        _statusErrorTaken = YES;
        taken = _playerItem.error.description ?: @"the player item failed";
    }
    return taken;
}

- (NSInteger)selectedAudioIndex {
    if (!_audioGroup || !_playerItem) return -1;
    AVMediaSelectionOption *option =
        [_playerItem.currentMediaSelection selectedMediaOptionInMediaSelectionGroup:_audioGroup];
    if (!option) return -1;
    NSUInteger index = [_audioGroup.options indexOfObject:option];
    return index == NSNotFound ? -1 : (NSInteger)index;
}

- (void)selectAudioIndex:(NSInteger)index {
    if (!_audioGroup || !_playerItem) return;
    if (index < 0 || (NSUInteger)index >= _audioGroup.options.count) return;
    [_playerItem selectMediaOption:_audioGroup.options[index] inMediaSelectionGroup:_audioGroup];
}

- (void)onItemEnd {
    // Teardown can run on another thread. The whole transition holds its
    // lock: teardown detaches under it and pauses only after, so a retired
    // player is never restarted here. (Holding references and acting after
    // the lock let a loop's `play` land after teardown's `pause`.) Seek,
    // play and pause only queue work, so the lock is held briefly.
    @synchronized (self) {
        AVPlayer *player = _player;
        if (!player) {
            return;
        }
        if (_isLooping) {
            [player seekToTime:kCMTimeZero toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero];
            if (_isPlayingState) {
                [player play];
                player.rate = _targetRate;
            }
        } else {
            _isPlayingState = NO;
            [_pump setPlaying:NO];
            [player pause];
        }
    }
}

- (void)play {
    if (_player) {
        _isPlayingState = YES;
        [_pump setPlaying:YES];
        [_player play];
        _player.rate = _targetRate;
    }
}

- (void)pause {
    if (_player) {
        _isPlayingState = NO;
        [_pump setPlaying:NO];
        [_player pause];
    }
}

- (BOOL)isPlaying {
    if (!_player) return NO;
    return _player.rate > 0.0f;
}

- (void)seekTo:(double)seconds {
    [self dropChaseTarget];
    if (!_player) return;
    CMTime t = CMTimeMakeWithSeconds(seconds, 60000);
    [_pump discardPending];
    [_player seekToTime:t toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero];
}

/// A drag's seek (Apple QA1820): exact, but never issued while another is
/// in flight. A seek cancels the one before it, so exact seeks at drag rate
/// on a long-GOP clip never complete and the picture freezes; chasing lands
/// every seek and always heads for the latest pointer target. Completions
/// arrive on the main queue; a seek cancelled by a newer one completes
/// synchronously inside that newer `seekToTime` call.
- (void)seekChasing:(double)seconds {
    @synchronized (self) {
        _chaseTarget = seconds;
        _hasChaseTarget = YES;
        if (_chasing) return;
        _chasing = YES;
    }
    [self chaseNext];
}

/// Seeks to the pending chase target, or ends the chase when there is none.
/// Runs on the caller's thread first, then from each seek's completion.
- (void)chaseNext {
    AVPlayer *player;
    LuminaFramePump *pump;
    double target;
    @synchronized (self) {
        if (!_hasChaseTarget || !_player) {
            _chasing = NO;
            return;
        }
        target = _chaseTarget;
        _hasChaseTarget = NO;
        player = _player;
        pump = _pump;
    }
    [pump discardPending];
    __weak LuminaPlayerBridge *weakSelf = self;
    [player seekToTime:CMTimeMakeWithSeconds(target, 60000)
       toleranceBefore:kCMTimeZero
        toleranceAfter:kCMTimeZero
     completionHandler:^(BOOL __unused finished) {
         [weakSelf chaseNext];
     }];
}

/// An exact seek or step supersedes a drag still chasing: its pending
/// target must not land after it.
- (void)dropChaseTarget {
    @synchronized (self) {
        _hasChaseTarget = NO;
    }
}

- (void)stepFrames:(NSInteger)frames {
    [self dropChaseTarget];
    if (!_player || !_player.currentItem) return;
    _isPlayingState = NO;
    [_player pause];
    [_pump setPlaying:NO];
    [_pump discardPending];
    [_player.currentItem stepByCount:frames];
}

- (double)currentTime {
    if (!_player) return 0.0;
    CMTime t = [_player currentTime];
    if (CMTIME_IS_VALID(t) && t.timescale > 0) {
        return CMTimeGetSeconds(t);
    }
    return 0.0;
}

- (void)setPlaybackRate:(float)rate {
    _targetRate = rate;
    if (_player && _isPlayingState) {
        _player.rate = rate;
    }
}

- (float)playbackRate {
    return _targetRate;
}

- (void)setVolume:(float)vol {
    _volume = vol;
    if (_player) {
        _player.volume = vol;
    }
}

- (float)volume {
    return _player ? _player.volume : _volume;
}

- (void)setMuted:(BOOL)m {
    _isMuted = m;
    if (_player) {
        _player.muted = m;
    }
}

- (BOOL)isMuted {
    return _player ? _player.isMuted : _isMuted;
}

/// Whether a snapshot newer than the last one copied is waiting.
- (BOOL)hasNewFrame {
    return [_pump hasSnapshot];
}

/// See -[LuminaFramePump copySnapshotInto:capacity:width:height:].
- (int)copyFrameInto:(uint8_t *)dst
            capacity:(size_t)capacity
               width:(int *)outWidth
              height:(int *)outHeight {
    if (!_pump) return 0;
    return [_pump copySnapshotInto:dst capacity:capacity width:outWidth height:outHeight];
}

/// The newest native-size surface not yet taken (+1 retained), or NULL.
- (CVPixelBufferRef)takeSurface CF_RETURNS_RETAINED {
    return [_pump takeSurface];
}

@end

// C FFI Interface
void* lumina_player_create(void) {
    @autoreleasepool {
        LuminaPlayerBridge *bridge = [[LuminaPlayerBridge alloc] init];
        return (__bridge_retained void *)bridge;
    }
}

void lumina_player_destroy(void* player) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge_transfer LuminaPlayerBridge *)player;
        [bridge teardown];
        // bridge will be deallocated at end of autoreleasepool
    }
}

static char *lumina_copy_utf8(NSString *text);

/// `*out_error`, when set, is a malloc'd description for the log; Rust frees
/// it with lumina_player_free_string.
int lumina_player_load(void* player, const char* path, double wait_secs, double* out_duration,
                       int* out_width, int* out_height, char** out_error) {
    if (out_error) *out_error = NULL;
    if (!player || !path || strlen(path) == 0) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        NSString *str = [NSString stringWithUTF8String:path];
        NSString *error = nil;
        BOOL ok = str && [bridge loadFile:str
                                 waitSecs:wait_secs
                                 duration:out_duration
                                    width:out_width
                                   height:out_height
                                    error:&error];
        if (!ok && error && out_error) *out_error = lumina_copy_utf8(error);
        return ok ? 1 : 0;
    }
}

/// The playback error not yet taken, malloc'd, or NULL when there is none.
char* lumina_player_take_error(void* player) {
    if (!player) return NULL;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        NSString *error = [bridge takePlaybackError];
        return error ? lumina_copy_utf8(error) : NULL;
    }
}

void lumina_player_play(void* player) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge play];
    }
}

void lumina_player_pause(void* player) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge pause];
    }
}

int lumina_player_is_playing(void* player) {
    if (!player) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return [bridge isPlaying] ? 1 : 0;
    }
}

void lumina_player_seek(void* player, double seconds) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge seekTo:seconds];
    }
}

void lumina_player_seek_chasing(void* player, double seconds) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge seekChasing:seconds];
    }
}

void lumina_player_step(void* player, int frames) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge stepFrames:frames];
    }
}

double lumina_player_get_position(void* player) {
    if (!player) return 0.0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return [bridge currentTime];
    }
}

void lumina_player_set_rate(void* player, float rate) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge setPlaybackRate:rate];
    }
}

float lumina_player_get_rate(void* player) {
    if (!player) return 1.0f;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return [bridge playbackRate];
    }
}

void lumina_player_set_volume(void* player, float volume) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge setVolume:volume];
    }
}

float lumina_player_get_volume(void* player) {
    if (!player) return 1.0f;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return [bridge volume];
    }
}

void lumina_player_set_muted(void* player, int muted) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge setMuted:(muted != 0)];
    }
}

int lumina_player_is_muted(void* player) {
    if (!player) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return [bridge isMuted] ? 1 : 0;
    }
}

void lumina_player_set_looping(void* player, int looping) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        bridge.isLooping = (looping != 0);
    }
}

int lumina_player_is_looping(void* player) {
    if (!player) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return bridge.isLooping ? 1 : 0;
    }
}

int lumina_player_has_new_frame(void* player) {
    if (!player) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return [bridge hasNewFrame] ? 1 : 0;
    }
}

int lumina_player_copy_frame(void* player, uint8_t* dst, size_t capacity, int* out_width, int* out_height) {
    if (!player || !out_width || !out_height) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return [bridge copyFrameInto:dst capacity:capacity width:out_width height:out_height];
    }
}

/// The newest IOSurface-backed frame not yet taken, +1 retained (Rust owns
/// it), or NULL.
void* lumina_player_take_surface(void* player) {
    if (!player) return NULL;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return (void *)[bridge takeSurface];
    }
}

// Strings below are malloc'd UTF-8; Rust frees them with lumina_player_free_string.
static char *lumina_copy_utf8(NSString *text) {
    const char *utf8 = (text ?: @"").UTF8String;
    return strdup(utf8 ? utf8 : "");
}

int lumina_player_audio_track_count(void* player) {
    if (!player) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return (int)bridge.audioGroup.options.count;
    }
}

char* lumina_player_audio_track_name(void* player, int index) {
    if (!player || index < 0) return NULL;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        NSArray<AVMediaSelectionOption *> *options = bridge.audioGroup.options;
        if ((NSUInteger)index >= options.count) return NULL;
        return lumina_copy_utf8(options[index].displayName);
    }
}

int lumina_player_selected_audio_track(void* player) {
    if (!player) return -1;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return (int)[bridge selectedAudioIndex];
    }
}

void lumina_player_select_audio_track(void* player, int index) {
    if (!player) return;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        [bridge selectAudioIndex:index];
    }
}

int lumina_player_chapter_count(void* player) {
    if (!player) return 0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        return (int)bridge.chapterStarts.count;
    }
}

double lumina_player_chapter_start(void* player, int index) {
    if (!player || index < 0) return 0.0;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        if ((NSUInteger)index >= bridge.chapterStarts.count) return 0.0;
        return bridge.chapterStarts[index].doubleValue;
    }
}

char* lumina_player_chapter_title(void* player, int index) {
    if (!player || index < 0) return NULL;
    @autoreleasepool {
        LuminaPlayerBridge *bridge = (__bridge LuminaPlayerBridge *)player;
        if ((NSUInteger)index >= bridge.chapterTitles.count) return NULL;
        return lumina_copy_utf8(bridge.chapterTitles[index]);
    }
}

void lumina_player_free_string(char* s) {
    free(s);
}

// Read once at startup by motion::reduce_motion().
int lumina_reduce_motion(void) {
    @autoreleasepool {
        return [[NSWorkspace sharedWorkspace] accessibilityDisplayShouldReduceMotion] ? 1 : 0;
    }
}

// Read once at startup by theme::increased_contrast().
int lumina_increase_contrast(void) {
    @autoreleasepool {
        return [[NSWorkspace sharedWorkspace] accessibilityDisplayShouldIncreaseContrast] ? 1 : 0;
    }
}

// Read once at startup by theme::appearance().
int lumina_system_is_dark(void) {
    @autoreleasepool {
        if (NSApp == nil) {
            return 1;
        }
        NSAppearance *appearance = [NSApp effectiveAppearance];
        NSAppearanceName match = [appearance bestMatchFromAppearancesWithNames:@[
            NSAppearanceNameDarkAqua,
            NSAppearanceNameAqua
        ]];
        return [match isEqualToString:NSAppearanceNameDarkAqua] ? 1 : 0;
    }
}

/// GPUI opens floating windows as NSPanels, which AppKit hides whenever the
/// app is inactive. A PiP must stay up while the user works in another app,
/// so turn that off, and show the panel if it opened while Lumina was
/// inactive (it was ordered front already, then hidden straight away).
/// The card draws its own Close and Expand, so the window buttons are hidden.
void lumina_window_set_up_pip(void *ns_view) {
    NSWindow *window = [(__bridge NSView *)ns_view window];
    if (window == nil) {
        return;
    }
    NSWindowButton kinds[] = {NSWindowCloseButton, NSWindowMiniaturizeButton, NSWindowZoomButton};
    for (size_t i = 0; i < sizeof kinds / sizeof *kinds; i++) {
        [[window standardWindowButton:kinds[i]] setHidden:YES];
    }
    window.hidesOnDeactivate = NO;
    if (!window.isVisible) {
        [window orderFront:nil];
    }
}
