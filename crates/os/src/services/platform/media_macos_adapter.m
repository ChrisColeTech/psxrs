// AVFoundation/VideoToolbox movie decoding (macOS), entry half: open a movie from bytes and lay
// out its streams (the other halves are the sibling `media_macos_*.m` files).
#import <stdio.h>
#import <unistd.h>

#import "media_macos_internal.h"

static const char *container_extension(const uint8_t *bytes, size_t length) {
    if (length >= 12 && memcmp(bytes + 4, "ftyp", 4) == 0) return "mp4";
    if (length >= 12 && memcmp(bytes, "RIFF", 4) == 0) {
        if (memcmp(bytes + 8, "WAVE", 4) == 0) return "wav";
        if (memcmp(bytes + 8, "AVI ", 4) == 0) return "avi";
    }
    if (length >= 4 && memcmp(bytes, "\x1A\x45\xDF\xA3", 4) == 0) return "mkv";
    return NULL;
}

// Writes `bytes` to a private temporary file with the recognized extension, or nil.
static NSString *write_temp(const uint8_t *bytes, size_t length, const char *extension) {
    char template[64];
    snprintf(template, sizeof(template), "/tmp/psxrs_media_XXXXXX.%s", extension);
    int fd = mkstemp(template);
    if (fd < 0) return nil;
    size_t written = 0;
    while (written < length) {
        ssize_t count = write(fd, bytes + written, length - written);
        if (count <= 0) break;
        written += (size_t)count;
    }
    close(fd);
    if (written != length) {
        unlink(template);
        return nil;
    }
    return [NSString stringWithUTF8String:template];
}

// The source PCM rate and channel count of an audio format description.
static void audio_shape(CMFormatDescriptionRef format, double *rate, uint32_t *channels) {
    *rate = 48000.0;
    *channels = 2;
    const AudioStreamBasicDescription *asbd = CMAudioFormatDescriptionGetStreamBasicDescription(format);
    if (asbd != NULL) {
        *rate = asbd->mSampleRate;
        *channels = asbd->mChannelsPerFrame;
    }
}

@implementation PsxrsTrack
@end

@implementation PsxrsMedia

// The output settings that turn a stream into what the player reads: full-range NV12 for video
// (AVAssetReader, through VideoToolbox, decodes H.264), 16-bit interleaved PCM for audio.
- (NSDictionary *)outputSettings:(PsxrsTrack *)track {
    if (track.kind == 0) {
        return @{(id)kCVPixelBufferPixelFormatTypeKey :
                     @(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange)};
    }
    CMFormatDescriptionRef format =
        (__bridge CMFormatDescriptionRef)track.avTrack.formatDescriptions.firstObject;
    double rate;
    uint32_t channels;
    audio_shape(format, &rate, &channels);
    return @{
        AVFormatIDKey : @(kAudioFormatLinearPCM),
        AVLinearPCMBitDepthKey : @(16),
        AVLinearPCMIsFloatKey : @(NO),
        AVLinearPCMIsBigEndianKey : @(NO),
        AVLinearPCMIsNonInterleaved : @(NO),
        AVSampleRateKey : @(rate),
        AVNumberOfChannelsKey : @(channels),
    };
}

- (BOOL)buildReader:(NSError **)error {
    self.reader = [AVAssetReader assetReaderWithAsset:self.asset error:error];
    if (self.reader == nil) return NO;
    for (PsxrsTrack *track in self.tracks) {
        track.output = [AVAssetReaderTrackOutput
            assetReaderTrackOutputWithTrack:track.avTrack
            outputSettings:[self outputSettings:track]];
        if (![self.reader canAddOutput:track.output]) {
            if (error) {
                *error = [NSError errorWithDomain:@"psxrs" code:-1
                                         userInfo:@{NSLocalizedDescriptionKey :
                                                   @"the reader cannot add this track"}];
            }
            return NO;
        }
        [self.reader addOutput:track.output];
    }
    return [self.reader startReading];
}

- (void)dealloc {
    if (self.path != nil) {
        unlink(self.path.fileSystemRepresentation);
    }
}

@end

void *psxrs_media_open(const uint8_t *bytes, size_t length, int *unsupported, char *error,
                       size_t error_capacity) {
    const char *extension = container_extension(bytes, length);
    if (extension == NULL) {
        if (unsupported) *unsupported = 1;
        psxrs_write_error(error, error_capacity, @"the container is not recognized");
        return NULL;
    }
    NSString *path = write_temp(bytes, length, extension);
    if (path == nil) {
        if (unsupported) *unsupported = 0;
        psxrs_write_error(error, error_capacity, @"cannot write the movie to a temporary file");
        return NULL;
    }
    NSURL *url = [NSURL fileURLWithPath:path];
    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
    NSError *failed = nil;
    AVAssetReader *reader = [AVAssetReader assetReaderWithAsset:asset error:&failed];
    if (reader == nil) {
        unlink(path.fileSystemRepresentation);
        if (unsupported) *unsupported = 1;
        psxrs_write_error(error, error_capacity,
                          [NSString stringWithFormat:@"cannot read this container: %@",
                                                     failed.localizedDescription]);
        return NULL;
    }
    NSMutableArray<PsxrsTrack *> *tracks = [NSMutableArray array];
    for (AVAssetTrack *avTrack in asset.tracks) {
        NSString *type = avTrack.mediaType;
        uint32_t kind = 2;
        if ([type isEqualToString:AVMediaTypeVideo]) kind = 0;
        if ([type isEqualToString:AVMediaTypeAudio]) kind = 1;
        CMFormatDescriptionRef format =
            (__bridge CMFormatDescriptionRef)avTrack.formatDescriptions.firstObject;
        FourCharCode refused = psxrs_codec_refused(format);
        if (refused != 0) {
            unlink(path.fileSystemRepresentation);
            if (unsupported) *unsupported = 1;
            psxrs_write_error(error, error_capacity,
                              [NSString stringWithFormat:@"codec '%s' is not decoded",
                                                         psxrs_codec_name(format)]);
            return NULL;
        }
        PsxrsTrack *track = [[PsxrsTrack alloc] init];
        track.avTrack = avTrack;
        track.kind = kind;
        psxrs_media_stream stream = {0};
        double rate;
        uint32_t channels;
        audio_shape(format, &rate, &channels);
        Float64 duration = CMTimeGetSeconds(asset.duration);
        if (duration > 0.0) {
            stream.duration_ms = (uint64_t)(duration * 1000.0);
        }
        stream.kind = kind;
        stream.frame_rate = (uint32_t)avTrack.nominalFrameRate;
        stream.pixel_aspect = 1.0f;
        stream.channels = (uint16_t)channels;
        stream.sample_rate = (uint32_t)rate;
        NSString *language = avTrack.languageCode;
        if (language.length == 3) {
            const char *letters = language.UTF8String;
            stream.language[0] = (uint8_t)letters[0];
            stream.language[1] = (uint8_t)letters[1];
            stream.language[2] = (uint8_t)letters[2];
        }
        if (kind == 0) {
            CGSize size = avTrack.naturalSize;
            CGAffineTransform transform = avTrack.preferredTransform;
            if (transform.a == 0.0 && transform.d == 0.0) {
                size = CGSizeMake(size.height, size.width);
            }
            NSUInteger width = (NSUInteger)(size.width + 0.5) & ~(NSUInteger)1;
            NSUInteger height = (NSUInteger)(size.height + 0.5) & ~(NSUInteger)1;
            stream.width = (uint32_t)width;
            stream.height = (uint32_t)height;
        }
        track.stream = stream;
        [tracks addObject:track];
    }
    PsxrsMedia *media = [[PsxrsMedia alloc] init];
    media.asset = asset;
    media.tracks = tracks;
    media.path = path;
    if (![media buildReader:&failed]) {
        unlink(path.fileSystemRepresentation);
        if (unsupported) *unsupported = 1;
        psxrs_write_error(error, error_capacity,
                          [NSString stringWithFormat:@"cannot read this container: %@",
                                                     failed.localizedDescription]);
        return NULL;
    }
    if (unsupported) *unsupported = 0;
    return (__bridge_retained void *)media;
}
