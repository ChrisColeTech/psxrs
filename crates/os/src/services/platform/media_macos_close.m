// AVFoundation/VideoToolbox movie decoding (macOS), shape half: the decoder's disposal and its
// stream table (the two C entry points that expose the opened file rather than decode it).

#import "media_macos_internal.h"

void psxrs_media_close(void *decoder) {
    if (decoder == NULL) return;
    PsxrsMedia *media = (__bridge_transfer PsxrsMedia *)decoder;
    for (PsxrsTrack *track in media.tracks) {
        free(track.scratch);
    }
    [media.reader cancelReading];
}

int psxrs_media_streams(void *decoder, psxrs_media_stream *streams, size_t capacity) {
    PsxrsMedia *media = (__bridge PsxrsMedia *)decoder;
    size_t count = media.tracks.count;
    if (streams == NULL) return (int)count;
    if (capacity < count) return -1;
    for (size_t index = 0; index < count; index++) {
        streams[index] = media.tracks[index].stream;
    }
    return (int)count;
}
