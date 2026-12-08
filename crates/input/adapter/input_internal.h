/* input_internal.h — shared declarations for the pad adapter's Obj-C files (docs/13 §4.3/§4.5).
 *
 * The public C ABI is `include/psxrs_input.h`; this private header pulls the frameworks and
 * declares the entry points the split `.m` files define and the table wires together. Not part of
 * the public boundary.
 */

#ifndef PSXRS_INPUT_INTERNAL_H
#define PSXRS_INPUT_INTERNAL_H

#import <Foundation/Foundation.h>
#import <GameController/GameController.h>
#import <IOKit/hid/IOHIDManager.h>
#import "psxrs_input.h"

int psxrs_gc_count(int *out_count);
int psxrs_gc_state(int index, PsxrsGamepadState *out);
int psxrs_gc_generation(int *out);

int psxrs_iohid_start(void);
int psxrs_iohid_count(int *out_count);
int psxrs_iohid_device(int index, PsxrsHidDevice *out);
int psxrs_iohid_read(uint64_t location, uint8_t *out, size_t capacity, size_t *out_len);
int psxrs_iohid_write(uint64_t location, const uint8_t *report, size_t len);
void psxrs_iohid_stop(void);

#endif /* PSXRS_INPUT_INTERNAL_H */
