/* iohid_internal.h — the state and helpers the three iohid `.m` files share (docs/13 §4.3).
 *
 * The public C ABI is `include/psxrs_input.h`; this header is the adapter's own seam for the
 * IOHID capture thread, its report queue and the device enumeration, split so each `.m` stays
 * within its line limit. Not part of the public boundary.
 */

#ifndef PSXRS_IOHID_INTERNAL_H
#define PSXRS_IOHID_INTERNAL_H

#import <pthread.h>
#import "input_internal.h"

#define PSXRS_IO_REPORT_CAP 80
#define PSXRS_IO_QUEUE_MAX 256
#define PSXRS_IO_SLOTS 32

struct psxrs_io_report {
    uint64_t location;
    size_t length;
    uint8_t bytes[PSXRS_IO_REPORT_CAP];
};

struct psxrs_io_device {
    uint64_t location;
    int used;
    uint8_t buffer[PSXRS_IO_REPORT_CAP];
};

extern pthread_mutex_t psxrs_io_lock;
extern pthread_cond_t psxrs_io_ready;
extern pthread_t psxrs_io_thread;
extern CFRunLoopRef psxrs_io_loop;
extern IOHIDManagerRef psxrs_io_manager;
extern int psxrs_io_started;
extern struct psxrs_io_report psxrs_io_queue[PSXRS_IO_QUEUE_MAX];
extern size_t psxrs_io_count;
extern struct psxrs_io_device psxrs_io_devices[PSXRS_IO_SLOTS];

uint64_t psxrs_location_of(IOHIDDeviceRef device);
void psxrs_capture(uint64_t location, uint32_t report_id, const uint8_t *report, CFIndex length);
struct psxrs_io_device *psxrs_slot_for(IOHIDDeviceRef device);
NSArray *psxrs_sony_devices(void);

#endif /* PSXRS_IOHID_INTERNAL_H */
