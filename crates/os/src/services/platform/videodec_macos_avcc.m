// The access-unit scan for the videodec adapter: the Annex-B start codes become the AVCC
// lengths VideoToolbox expects, and the SPS/PPS are kept for the format description.

#include "videodec_macos_internal.h"

uint8_t *psxrs_videodec_avcc(const uint8_t *au, size_t length, size_t *out_length,
                             PsxrsVideodec *v) {
    // Writing a 4-byte length for a 3-byte start code grows the picture by one byte per unit, and
    // a unit is at least a start code plus one byte, so the growth cannot pass length / 3 (a
    // 4-byte start code replaces itself and never grows).
    size_t capacity = length + length / 3 + 16;
    uint8_t *out = malloc(capacity);
    if (out == NULL) {
        return NULL;
    }
    size_t written = 0;
    size_t at = 0;
    while (at + 3 <= length) {
        size_t start;
        if (au[at] == 0 && au[at + 1] == 0 && au[at + 2] == 1) {
            start = at + 3;
        } else if (at + 4 <= length && au[at] == 0 && au[at + 1] == 0 && au[at + 2] == 0 &&
                   au[at + 3] == 1) {
            start = at + 4;
        } else {
            at += 1;
            continue;
        }
        size_t end = start;
        while (end + 3 <= length && !(au[end] == 0 && au[end + 1] == 0 && au[end + 2] <= 1)) {
            end += 1;
        }
        if (end + 3 > length) {
            end = length;
        }
        size_t unit = end - start;
        if (unit > 0) {
            if ((au[start] & 0x1f) == 7 && unit <= sizeof v->sps) {
                memcpy(v->sps, au + start, unit);
                v->sps_len = unit;
            } else if ((au[start] & 0x1f) == 8 && unit <= sizeof v->pps) {
                memcpy(v->pps, au + start, unit);
                v->pps_len = unit;
            }
            out[written + 0] = (uint8_t)(unit >> 24);
            out[written + 1] = (uint8_t)(unit >> 16);
            out[written + 2] = (uint8_t)(unit >> 8);
            out[written + 3] = (uint8_t)(unit);
            memcpy(out + written + 4, au + start, unit);
            written += 4 + unit;
        }
        at = end;
    }
    *out_length = written;
    return out;
}
