// Raw H.264 (Annex-B) decoding through VideoToolbox for libSceVideodec: the decoder object, the
// output callback that copies a decoded biplanar NV12 picture into the title's frame buffer at
// the console's pitch (align64) and height (align16), and the session opened from the parameter
// sets `videodec_macos_avcc.m` collects. `videodec_macos_decode.m` holds the calls that use it.

#include "videodec_macos_internal.h"

// A decoded picture: copy the two planes into `dst` as NV12, repeating the last row and column
// so the console's padding is defined.
static void psxrs_videodec_frame(void *ref, void *source, OSStatus status, VTDecodeInfoFlags flags,
                                 CVImageBufferRef image, CMTime pts, CMTime duration) {
    PsxrsVideodec *v = (PsxrsVideodec *)ref;
    (void)flags;
    (void)duration;
    if (status != noErr || image == NULL || v->dst == NULL) {
        return;
    }
    CVPixelBufferRef pixel = (CVPixelBufferRef)image;
    CVPixelBufferLockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly);
    size_t width = CVPixelBufferGetWidthOfPlane(pixel, 0);
    size_t height = CVPixelBufferGetHeightOfPlane(pixel, 0);
    size_t luma_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel, 0);
    size_t chroma_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel, 1);
    const uint8_t *luma = CVPixelBufferGetBaseAddressOfPlane(pixel, 0);
    const uint8_t *chroma = CVPixelBufferGetBaseAddressOfPlane(pixel, 1);
    size_t pitch = (width + 63) & ~(size_t)63;
    size_t padded = (height + 15) & ~(size_t)15;
    size_t needed = pitch * padded * 3 / 2;
    if (v->dst_cap >= needed && luma != NULL && chroma != NULL) {
        for (size_t y = 0; y < height; y++) {
            memcpy(v->dst + y * pitch, luma + y * luma_stride, width);
        }
        for (size_t y = height; y < padded; y++) {
            memcpy(v->dst + y * pitch, v->dst + (height - 1) * pitch, width);
        }
        uint8_t *chroma_out = v->dst + pitch * padded;
        for (size_t y = 0; y < height / 2; y++) {
            memcpy(chroma_out + y * pitch, chroma + y * chroma_stride, width);
        }
        for (size_t y = height / 2; y < padded / 2; y++) {
            memcpy(chroma_out + y * pitch, chroma_out + (height / 2 - 1) * pitch, width);
        }
        v->out_width = (int)width;
        v->out_height = (int)height;
        v->out_pitch = (int)pitch;
        v->out_padded = (int)padded;
        v->out_pts = (uint64_t)pts.value;
        v->out_attached = (uint64_t)(uintptr_t)source;
        v->got = 1;
    }
    CVPixelBufferUnlockBaseAddress(pixel, kCVPixelBufferLock_ReadOnly);
}

int psxrs_videodec_session(PsxrsVideodec *v) {
    if (v->session != NULL || v->sps_len == 0 || v->pps_len == 0) {
        return 0;
    }
    const uint8_t *sets[2] = {v->sps, v->pps};
    size_t sizes[2] = {v->sps_len, v->pps_len};
    if (CMVideoFormatDescriptionCreateFromH264ParameterSets(kCFAllocatorDefault, 2, sets, sizes, 4,
                                                            &v->format) != noErr) {
        return -1;
    }
    NSDictionary *attrs = @{
        (id)kCVPixelBufferPixelFormatTypeKey : @(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange),
        (id)kCVPixelBufferIOSurfacePropertiesKey : @{},
    };
    VTDecompressionOutputCallbackRecord record = {
        .decompressionOutputCallback = psxrs_videodec_frame,
        .decompressionOutputRefCon = v,
    };
    if (VTDecompressionSessionCreate(kCFAllocatorDefault, v->format, NULL,
                                     (__bridge CFDictionaryRef)attrs, &record,
                                     &v->session) != noErr) {
        return -1;
    }
    return 0;
}

void *psxrs_videodec_create(int width, int height) {
    PsxrsVideodec *v = calloc(1, sizeof(PsxrsVideodec));
    if (v == NULL) {
        return NULL;
    }
    v->width = width;
    v->height = height;
    return v;
}
