// The videodec adapter's calls that use the session: decode one access unit, flush, reset and
// delete. Each picture's fields go back to `startup_videodec` in the Rust player.

#include "videodec_macos_internal.h"

// Decodes one access unit. Returns: 0 with *valid set when a picture came out, 1 when none did,
// and -1 on a host failure. `frame` receives the NV12 picture at the padded pitch.
int psxrs_videodec_decode(void *handle, const uint8_t *au, size_t length, uint64_t pts,
                          uint64_t attached, uint8_t *frame, size_t frame_cap, int *out_width,
                          int *out_height, int *out_pitch, int *out_padded, uint64_t *out_pts,
                          uint64_t *out_attached, int *valid) {
    PsxrsVideodec *v = (PsxrsVideodec *)handle;
    v->dst = frame;
    v->dst_cap = frame_cap;
    v->got = 0;
    *valid = 0;
    size_t avcc_length = 0;
    uint8_t *avcc = psxrs_videodec_avcc(au, length, &avcc_length, v);
    if (avcc == NULL) {
        return -1;
    }
    if (psxrs_videodec_session(v) != 0) {
        free(avcc);
        return -1;
    }
    CMBlockBufferRef block = NULL;
    CMSampleBufferRef sample = NULL;
    // The block buffer owns a copy of the AVCC bytes (the callback may outlive this call).
    if (CMBlockBufferCreateWithMemoryBlock(kCFAllocatorDefault, NULL, avcc_length,
                                           kCFAllocatorDefault, NULL, 0, avcc_length, 0,
                                           &block) == noErr) {
        CMBlockBufferReplaceDataBytes(avcc, block, 0, avcc_length);
        CMSampleTimingInfo timing = {
            .duration = kCMTimeInvalid,
            .presentationTimeStamp = CMTimeMake((int64_t)pts, 1),
            .decodeTimeStamp = kCMTimeInvalid,
        };
        size_t sample_size = avcc_length;
        CMSampleBufferCreate(kCFAllocatorDefault, block, true, NULL, NULL, v->format, 1, 1,
                             &timing, 1, &sample_size, &sample);
    }
    if (sample == NULL) {
        if (block != NULL) {
            CFRelease(block);
        }
        free(avcc);
        return -1;
    }
    VTDecodeFrameFlags flags = 0;
    VTDecodeInfoFlags info = 0;
    OSStatus status = VTDecompressionSessionDecodeFrame(v->session, sample, flags,
                                                        (void *)(uintptr_t)attached, &info);
    CFRelease(sample);
    CFRelease(block);
    free(avcc);
    if (status != noErr) {
        return -1;
    }
    VTDecompressionSessionWaitForAsynchronousFrames(v->session);
    if (v->got) {
        *out_width = v->out_width;
        *out_height = v->out_height;
        *out_pitch = v->out_pitch;
        *out_padded = v->out_padded;
        *out_pts = v->out_pts;
        *out_attached = v->out_attached;
        *valid = 1;
        return 0;
    }
    return 1;
}

// Drains what the session still holds (the end of a stream).
int psxrs_videodec_flush(void *handle, uint8_t *frame, size_t frame_cap, int *out_width,
                         int *out_height, int *out_pitch, int *out_padded, uint64_t *out_pts,
                         uint64_t *out_attached, int *valid) {
    PsxrsVideodec *v = (PsxrsVideodec *)handle;
    v->dst = frame;
    v->dst_cap = frame_cap;
    v->got = 0;
    *valid = 0;
    if (v->session == NULL) {
        return 1;
    }
    VTDecompressionSessionWaitForAsynchronousFrames(v->session);
    if (v->got) {
        *out_width = v->out_width;
        *out_height = v->out_height;
        *out_pitch = v->out_pitch;
        *out_padded = v->out_padded;
        *out_pts = v->out_pts;
        *out_attached = v->out_attached;
        *valid = 1;
        return 0;
    }
    return 1;
}

void psxrs_videodec_reset(void *handle) {
    PsxrsVideodec *v = (PsxrsVideodec *)handle;
    if (v->session != NULL) {
        VTDecompressionSessionWaitForAsynchronousFrames(v->session);
    }
}

void psxrs_videodec_delete(void *handle) {
    PsxrsVideodec *v = (PsxrsVideodec *)handle;
    if (v == NULL) {
        return;
    }
    if (v->session != NULL) {
        VTDecompressionSessionInvalidate(v->session);
        CFRelease(v->session);
    }
    if (v->format != NULL) {
        CFRelease(v->format);
    }
    free(v);
}
