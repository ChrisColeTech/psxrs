// The C entry points the Rust `media_macos` module calls, and the plain-C types they exchange.
// The decoder handle is opaque; every function returns a small integer code (0 = done/ok,
// 1 = end of stream, -1 = an error whose message is written into `error`).

#ifndef PSXRS_MEDIA_MACOS_H
#define PSXRS_MEDIA_MACOS_H

#include <stddef.h>
#include <stdint.h>

// One stream of an opened movie, in the file's own order.
typedef struct psxrs_media_stream {
    int kind; // 0 = video, 1 = audio, 2 = other
    uint32_t width;
    uint32_t height;
    uint32_t frame_rate;
    float pixel_aspect;
    uint16_t channels;
    uint32_t sample_rate;
    uint64_t duration_ms;
    uint8_t language[4];
} psxrs_media_stream;

// One decoded picture, NV12 with no padding: width*height luma then interleaved chroma.
typedef struct psxrs_media_frame {
    uint32_t width;
    uint32_t height;
    uint64_t timestamp_us;
    uint8_t full_range;
} psxrs_media_frame;

// One decoded block of interleaved 16-bit PCM.
typedef struct psxrs_media_block {
    uint64_t timestamp_us;
    uint64_t samples; // count of int16 samples
} psxrs_media_block;

// Opens the movie in `bytes` (copied to a temporary file). Returns NULL on failure: `*unsupported`
// is 1 when the container or codec is one the host does not read, else 0, and `error` holds a
// message either way.
void *psxrs_media_open(const uint8_t *bytes, size_t length, int *unsupported, char *error,
                       size_t error_capacity);

// Frees the decoder and its temporary file.
void psxrs_media_close(void *decoder);

// Writes the stream table into `streams` (up to `capacity`), returning the count, or -1.
int psxrs_media_streams(void *decoder, psxrs_media_stream *streams, size_t capacity);

// Begins decoding `index`; 0 on success, -1 (with a message) otherwise.
int psxrs_media_select(void *decoder, size_t index, char *error, size_t error_capacity);

// The next picture of `index`; 0 with `desc` filled and `*nv12_out` pointing at decoder-owned,
// tightly packed NV12 (`width*height` luma then interleaved chroma) valid until the next call;
// 1 at the end; -1 on error.
int psxrs_media_video(void *decoder, size_t index, psxrs_media_frame *desc,
                      const uint8_t **nv12_out, char *error, size_t error_capacity);

// The next audio block of `index`; 0 with `desc` filled and `*samples_out` pointing at
// decoder-owned interleaved 16-bit PCM valid until the next call; 1 at the end; -1 on error.
int psxrs_media_audio(void *decoder, size_t index, psxrs_media_block *desc,
                      const int16_t **samples_out, char *error, size_t error_capacity);

// Back to the first sample; 0 on success, -1 otherwise.
int psxrs_media_rewind(void *decoder, char *error, size_t error_capacity);

#endif
