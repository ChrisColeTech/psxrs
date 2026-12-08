/* psxrs_input.h — the GameController + IOHID pad adapter's C ABI (docs/13 §4.3/§4.5).
 *
 * A plain Obj-C dylib owns the GameController controllers and an IOHIDManager for the raw
 * DualShock 4 / DualSense reports, and exposes them to Rust as opaque data behind these C
 * functions. Every entry returns one error code: PSXRS_INPUT_OK on success, or one of the
 * PSXRS_INPUT_ERR_* codes, so the Rust side maps each failure to a named error. C types only; no
 * Obj-C type crosses the boundary. The whole surface is one C-ABI table (`psxrs_input_table`) the
 * input crate consumes [osxrs D-10].
 */

#ifndef PSXRS_INPUT_H
#define PSXRS_INPUT_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* One error code per entry. */
enum {
    PSXRS_INPUT_OK = 0,
    /* A bad index, a null or out-of-range pointer, or an over-long buffer. */
    PSXRS_INPUT_ERR_ARGUMENT = 1,
    /* Nothing is queued for that device right now (read again later). */
    PSXRS_INPUT_ERR_EMPTY = 2,
    /* The framework reached nothing: no extended profile, or the device cannot be driven. */
    PSXRS_INPUT_ERR_UNAVAILABLE = 3
};

/* A gamepad's buttons as one bitmask, in the adapter's own order (mapped to PlayStation buttons by
 * the input crate). These bits mirror the positions in GCExtendedGamepad. */
enum {
    PSXRS_GC_A = 1 << 0,
    PSXRS_GC_B = 1 << 1,
    PSXRS_GC_X = 1 << 2,
    PSXRS_GC_Y = 1 << 3,
    PSXRS_GC_L1 = 1 << 4,
    PSXRS_GC_R1 = 1 << 5,
    PSXRS_GC_L2 = 1 << 6,
    PSXRS_GC_R2 = 1 << 7,
    PSXRS_GC_L3 = 1 << 8,
    PSXRS_GC_R3 = 1 << 9,
    PSXRS_GC_OPTIONS = 1 << 10,
    PSXRS_GC_MENU = 1 << 11,
    PSXRS_GC_HOME = 1 << 12,
    PSXRS_GC_DPAD_UP = 1 << 13,
    PSXRS_GC_DPAD_DOWN = 1 << 14,
    PSXRS_GC_DPAD_LEFT = 1 << 15,
    PSXRS_GC_DPAD_RIGHT = 1 << 16,
    PSXRS_GC_TOUCHPAD = 1 << 17
};

/* One controller's buttons, sticks and triggers. Sticks are -1..1 with up (and right) positive;
 * triggers 0..1; the name is the controller's `vendorName`. */
typedef struct {
    uint32_t buttons;
    float left_x;
    float left_y;
    float right_x;
    float right_y;
    float left_trigger;
    float right_trigger;
    char name[64];
} PsxrsGamepadState;

/* One raw-report device the IOHID manager currently sees (vendor 0x054c). */
typedef struct {
    uint64_t location;
    uint16_t vendor_id;
    uint16_t product_id;
    char name[64];
} PsxrsHidDevice;

/* The adapter's whole surface, as function pointers. */
typedef struct {
    /* GameController: the number of connected controllers, and one controller's state. */
    int (*gc_count)(int *out_count);
    int (*gc_state)(int index, PsxrsGamepadState *out);
    /* A connect/disconnect counter the source watches to rescan on arrival or removal. */
    int (*gc_generation)(int *out);

    /* IOHIDManager: start the capture thread (idempotent), list the Sony pads, and read/write
     * their raw reports. */
    int (*iohid_start)(void);
    int (*iohid_count)(int *out_count);
    int (*iohid_device)(int index, PsxrsHidDevice *out);
    int (*iohid_read)(uint64_t location, uint8_t *out, size_t capacity, size_t *out_len);
    int (*iohid_write)(uint64_t location, const uint8_t *report, size_t len);
    void (*iohid_stop)(void);
} PsxrsInputTable;

/* The adapter's one table, never NULL. */
const PsxrsInputTable *psxrs_input_table(void);

#ifdef __cplusplus
}
#endif

#endif /* PSXRS_INPUT_H */
