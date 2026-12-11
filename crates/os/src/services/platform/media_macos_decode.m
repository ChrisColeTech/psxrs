// AVFoundation/VideoToolbox movie decoding (macOS), decode half: select streams, pull decoded
// NV12 pictures and PCM blocks, and rewind. AVAssetReader's output settings (set at open) make
// VideoToolbox decode H.264 to full-range NV12 and AVFoundation decode AAC to 16-bit PCM, so a
// read here is a copy out of the returned buffers.

#import "media_macos_internal.h"

// The presentation time in microseconds.
static int64_t pts_us(CMTime time) {
    if (time.timescale == 0) return 0;
    return time.value * (int64_t)1000000 / time.timescale;
}

int psxrs_media_select(void *decoder, size_t index, char *error, size_t error_capacity) {
    PsxrsMedia *media = (__bridge PsxrsMedia *)decoder;
    if (index >= media.tracks.count) {
        psxrs_write_error(error, error_capacity, @"no such stream");
        return -1;
    }
    uint32_t kind = media.tracks[index].kind;
    if (kind == 0 || kind == 1) return 0;
    psxrs_write_error(error, error_capacity,
                      [NSString stringWithFormat:@"stream %zu is neither video nor audio", index]);
    return -1;
}

int psxrs_media_video(void *decoder, size_t index, psxrs_media_frame *desc,
                      const uint8_t **nv12_out, char *error, size_t error_capacity) {
    PsxrsMedia *media = (__bridge PsxrsMedia *)decoder;
    if (index >= media.tracks.count) {
        psxrs_write_error(error, error_capacity, @"no such stream");
        return -1;
    }
    PsxrsTrack *track = media.tracks[index];
    CMSampleBufferRef sample = [track.output copyNextSampleBuffer];
    if (sample == NULL) return 1; // end of stream
    CVImageBufferRef pixel = CMSampleBufferGetImageBuffer(sample);
    CVPixelBufferLockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly);
    uint8_t *luma = CVPixelBufferGetBaseAddressOfPlane(pixel, 0);
    uint8_t *chroma = CVPixelBufferGetBaseAddressOfPlane(pixel, 1);
    size_t width = CVPixelBufferGetWidthOfPlane(pixel, 0);
    size_t height = CVPixelBufferGetHeightOfPlane(pixel, 0);
    size_t luma_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel, 0);
    size_t chroma_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel, 1);
    size_t chroma_rows = (height + 1) / 2;
    size_t needed = width * height + width * chroma_rows;
    if (track.scratch_size < needed) {
        track.scratch = realloc(track.scratch, needed);
        track.scratch_size = needed;
    }
    uint8_t *out = (uint8_t *)track.scratch;
    for (size_t row = 0; row < height; row++) {
        memcpy(out + row * width, luma + row * luma_stride, width);
    }
    uint8_t *out_chroma = out + width * height;
    for (size_t row = 0; row < chroma_rows; row++) {
        memcpy(out_chroma + row * width, chroma + row * chroma_stride, width);
    }
    CVPixelBufferUnlockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly);
    desc->width = (uint32_t)width;
    desc->height = (uint32_t)height;
    desc->timestamp_us = pts_us(CMSampleBufferGetPresentationTimeStamp(sample));
    desc->full_range = 1; // a full-range NV12 output was requested
    CFRelease(sample);
    *nv12_out = out;
    return 0;
}

int psxrs_media_audio(void *decoder, size_t index, psxrs_media_block *desc,
                      const int16_t **samples_out, char *error, size_t error_capacity) {
    PsxrsMedia *media = (__bridge PsxrsMedia *)decoder;
    if (index >= media.tracks.count) {
        psxrs_write_error(error, error_capacity, @"no such stream");
        return -1;
    }
    PsxrsTrack *track = media.tracks[index];
    CMSampleBufferRef sample = [track.output copyNextSampleBuffer];
    if (sample == NULL) return 1; // end of stream
    CMBlockBufferRef block = CMSampleBufferGetDataBuffer(sample);
    size_t length = block != NULL ? CMBlockBufferGetDataLength(block) : 0;
    if (track.scratch_size < length) {
        track.scratch = realloc(track.scratch, length);
        track.scratch_size = length;
    }
    if (length > 0) {
        CMBlockBufferCopyDataBytes(block, 0, length, track.scratch);
    }
    desc->timestamp_us = pts_us(CMSampleBufferGetPresentationTimeStamp(sample));
    desc->samples = length / 2;
    CFRelease(sample);
    *samples_out = (const int16_t *)track.scratch;
    return 0;
}

int psxrs_media_rewind(void *decoder, char *error, size_t error_capacity) {
    PsxrsMedia *media = (__bridge PsxrsMedia *)decoder;
    [media.reader cancelReading];
    NSError *failed = nil;
    if (![media buildReader:&failed]) {
        psxrs_write_error(error, error_capacity, failed.localizedDescription);
        return -1;
    }
    return 0;
}
