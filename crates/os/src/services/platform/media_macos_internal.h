// Shared between the adapter translation units: the decoder classes and helper prototypes.

#import <AVFoundation/AVFoundation.h>
#import <CoreVideo/CoreVideo.h>

#import "media_macos_adapter.h"

// Writes `error` as a NUL-terminated message, truncated to `capacity`.
void psxrs_write_error(char *error, size_t capacity, NSString *message);

// One track's reader output and its described shape.
@interface PsxrsTrack : NSObject
@property(nonatomic, strong) AVAssetTrack *avTrack; // for rebuilding the reader on rewind
@property(nonatomic, strong) AVAssetReaderTrackOutput *output;
@property(nonatomic) uint32_t kind; // 0 video, 1 audio, 2 other
@property(nonatomic) psxrs_media_stream stream;
@property(nonatomic) void *scratch; // decoder-owned mutable buffer, reused per call
@property(nonatomic) size_t scratch_size;
@end

// The opened movie.
@interface PsxrsMedia : NSObject
@property(nonatomic, strong) AVURLAsset *asset;
@property(nonatomic, strong) AVAssetReader *reader;
@property(nonatomic, strong) NSMutableArray<PsxrsTrack *> *tracks;
@property(nonatomic, copy) NSString *path; // temporary file, removed on close
// Recreates `reader` from `asset`, wiring each track's output.
- (BOOL)buildReader:(NSError **)error;
@end

// The codec a format description names, or NULL when there is none (a static buffer: the text is
// used once, for a refusal message, under the player's lock).
const char *psxrs_codec_name(CMFormatDescriptionRef description);

// Zero when `description`'s media subtype is decoded by this host (H.264 video, AAC or linear PCM
// audio); otherwise the media subtype (a nonzero FourCharCode) the caller refuses by name.
FourCharCode psxrs_codec_refused(CMFormatDescriptionRef description);
