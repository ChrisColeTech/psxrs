// Shared between the videodec adapter's translation units: the decoder struct and the helpers
// that parse one access unit and open the VideoToolbox session.

#pragma once

#import <Foundation/Foundation.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <VideoToolbox/VideoToolbox.h>
#include <stdlib.h>
#include <string.h>

typedef struct PsxrsVideodec {
    VTDecompressionSessionRef session;
    CMVideoFormatDescriptionRef format;
    uint8_t sps[1024];
    size_t sps_len;
    uint8_t pps[1024];
    size_t pps_len;
    int width;
    int height;
    // The caller's frame buffer for the current call.
    uint8_t *dst;
    size_t dst_cap;
    int got;
    int out_width;
    int out_height;
    int out_pitch;
    int out_padded;
    uint64_t out_pts;
    uint64_t out_attached;
} PsxrsVideodec;

// The AVCC picture the session expects: every NAL unit's length (4 bytes, big-endian) then its
// bytes, with the Annex-B start codes removed, and the SPS/PPS collected for the format
// description. `NULL` when the bytes cannot be allocated.
uint8_t *psxrs_videodec_avcc(const uint8_t *au, size_t length, size_t *out_length,
                             PsxrsVideodec *v);

// Opens the format description and the decompression session from the collected parameter sets;
// 0 when it exists, -1 on a host failure. A no-op once the session is open.
int psxrs_videodec_session(PsxrsVideodec *v);
