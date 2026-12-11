/* iohid.m — the IOHID state: the capture thread's shared state, the report queue and the raw
 * report read the monitor drains (docs/13 §4.3). The report id is kept as the first byte, so the
 * portable sony readers see the same report shape the Windows path hands them. */
#import <string.h>
#import "iohid_internal.h"

pthread_mutex_t psxrs_io_lock = PTHREAD_MUTEX_INITIALIZER;
pthread_cond_t psxrs_io_ready = PTHREAD_COND_INITIALIZER;
pthread_t psxrs_io_thread = 0;
CFRunLoopRef psxrs_io_loop = NULL;
IOHIDManagerRef psxrs_io_manager = NULL;
int psxrs_io_started = 0;
struct psxrs_io_report psxrs_io_queue[PSXRS_IO_QUEUE_MAX];
size_t psxrs_io_count = 0;
struct psxrs_io_device psxrs_io_devices[PSXRS_IO_SLOTS];

uint64_t psxrs_location_of(IOHIDDeviceRef device) {
    CFTypeRef value = IOHIDDeviceGetProperty(device, CFSTR(kIOHIDLocationIDKey));
    uint64_t location = 0;
    if (value != NULL) {
        CFNumberGetValue((CFNumberRef)value, kCFNumberSInt64Type, &location);
    }
    return location;
}

void psxrs_capture(uint64_t location, uint32_t report_id, const uint8_t *report,
                   CFIndex length) {
    if (length <= 0) {
        return;
    }
    pthread_mutex_lock(&psxrs_io_lock);
    if (psxrs_io_count < PSXRS_IO_QUEUE_MAX) {
        struct psxrs_io_report *slot = &psxrs_io_queue[psxrs_io_count];
        size_t at = 0;
        /* The sony readers expect the report id as the first byte, as the Windows report has it. */
        if (report[0] != report_id) {
            slot->bytes[at++] = (uint8_t)report_id;
        }
        size_t room = PSXRS_IO_REPORT_CAP - at;
        size_t copy = (size_t)length;
        if (copy > room) {
            copy = room;
        }
        memcpy(slot->bytes + at, report, copy);
        slot->location = location;
        slot->length = at + copy;
        psxrs_io_count++;
    }
    pthread_mutex_unlock(&psxrs_io_lock);
}

struct psxrs_io_device *psxrs_slot_for(IOHIDDeviceRef device) {
    uint64_t location = psxrs_location_of(device);
    for (int index = 0; index < PSXRS_IO_SLOTS; index++) {
        if (psxrs_io_devices[index].used && psxrs_io_devices[index].location == location) {
            return &psxrs_io_devices[index];
        }
    }
    for (int index = 0; index < PSXRS_IO_SLOTS; index++) {
        if (!psxrs_io_devices[index].used) {
            psxrs_io_devices[index].location = location;
            psxrs_io_devices[index].used = 1;
            return &psxrs_io_devices[index];
        }
    }
    return NULL;
}

int psxrs_iohid_read(uint64_t location, uint8_t *out, size_t capacity, size_t *out_len) {
    if (out == NULL || out_len == NULL) {
        return PSXRS_INPUT_ERR_ARGUMENT;
    }
    pthread_mutex_lock(&psxrs_io_lock);
    for (size_t index = 0; index < psxrs_io_count; index++) {
        if (psxrs_io_queue[index].location != location) {
            continue;
        }
        size_t length = psxrs_io_queue[index].length;
        if (length > capacity) {
            length = capacity;
        }
        memcpy(out, psxrs_io_queue[index].bytes, length);
        for (size_t tail = index + 1; tail < psxrs_io_count; tail++) {
            psxrs_io_queue[tail - 1] = psxrs_io_queue[tail];
        }
        psxrs_io_count--;
        pthread_mutex_unlock(&psxrs_io_lock);
        *out_len = length;
        return PSXRS_INPUT_OK;
    }
    pthread_mutex_unlock(&psxrs_io_lock);
    return PSXRS_INPUT_ERR_EMPTY;
}
