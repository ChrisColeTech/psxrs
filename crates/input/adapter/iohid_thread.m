/* iohid_thread.m — the IOHID capture thread: a dedicated CFRunLoop with an IOHIDManager matching
 * Sony (0x054c) pads; each matching device's reports are copied into the shared queue (docs/13
 * §4.3). Start is idempotent; stop joins the thread. */
#import "iohid_internal.h"

static void report_incoming(void *context, IOReturn result, void *sender,
                            IOHIDReportType type, uint32_t report_id, uint8_t *report,
                            CFIndex length) {
    (void)sender;
    struct psxrs_io_device *slot = (struct psxrs_io_device *)context;
    if (result != kIOReturnSuccess || type != kIOHIDReportTypeInput) {
        return;
    }
    psxrs_capture(slot->location, report_id, report, length);
}

static void device_matched(void *context, IOReturn result, void *sender, IOHIDDeviceRef device) {
    (void)context;
    (void)sender;
    if (result != kIOReturnSuccess) {
        return;
    }
    pthread_mutex_lock(&psxrs_io_lock);
    struct psxrs_io_device *slot = psxrs_slot_for(device);
    pthread_mutex_unlock(&psxrs_io_lock);
    if (slot == NULL || IOHIDDeviceOpen(device, kIOHIDOptionsTypeNone) != kIOReturnSuccess) {
        return;
    }
    IOHIDDeviceRegisterInputReportCallback(device, slot->buffer, PSXRS_IO_REPORT_CAP,
                                           report_incoming, slot);
    if (psxrs_io_loop != NULL) {
        IOHIDDeviceScheduleWithRunLoop(device, psxrs_io_loop, kCFRunLoopDefaultMode);
    }
}

static void *run_loop(void *unused) {
    (void)unused;
    pthread_mutex_lock(&psxrs_io_lock);
    psxrs_io_loop = CFRunLoopGetCurrent();
    pthread_cond_signal(&psxrs_io_ready);
    pthread_mutex_unlock(&psxrs_io_lock);
    IOHIDManagerScheduleWithRunLoop(psxrs_io_manager, psxrs_io_loop, kCFRunLoopDefaultMode);
    IOHIDManagerOpen(psxrs_io_manager, kIOHIDOptionsTypeNone);
    CFRunLoopRun();
    IOHIDManagerClose(psxrs_io_manager, kIOHIDOptionsTypeNone);
    IOHIDManagerUnscheduleFromRunLoop(psxrs_io_manager, psxrs_io_loop, kCFRunLoopDefaultMode);
    return NULL;
}

int psxrs_iohid_start(void) {
    pthread_mutex_lock(&psxrs_io_lock);
    if (psxrs_io_started || psxrs_io_thread != 0) {
        pthread_mutex_unlock(&psxrs_io_lock);
        return PSXRS_INPUT_OK;
    }
    if (psxrs_io_manager == NULL) {
        psxrs_io_manager = IOHIDManagerCreate(kCFAllocatorDefault, kIOHIDOptionsTypeNone);
        if (psxrs_io_manager == NULL) {
            pthread_mutex_unlock(&psxrs_io_lock);
            return PSXRS_INPUT_ERR_UNAVAILABLE;
        }
        NSDictionary *matching = @{(__bridge NSString *)CFSTR(kIOHIDVendorIDKey) : @0x054c};
        IOHIDManagerSetDeviceMatching(psxrs_io_manager, (__bridge CFDictionaryRef)matching);
        IOHIDManagerRegisterDeviceMatchingCallback(psxrs_io_manager, device_matched, NULL);
    }
    if (pthread_create(&psxrs_io_thread, NULL, run_loop, NULL) != 0) {
        pthread_mutex_unlock(&psxrs_io_lock);
        return PSXRS_INPUT_ERR_UNAVAILABLE;
    }
    while (psxrs_io_loop == NULL) {
        pthread_cond_wait(&psxrs_io_ready, &psxrs_io_lock);
    }
    psxrs_io_started = 1;
    pthread_mutex_unlock(&psxrs_io_lock);
    return PSXRS_INPUT_OK;
}

void psxrs_iohid_stop(void) {
    pthread_mutex_lock(&psxrs_io_lock);
    if (psxrs_io_thread == 0) {
        pthread_mutex_unlock(&psxrs_io_lock);
        return;
    }
    if (psxrs_io_loop != NULL) {
        CFRunLoopStop(psxrs_io_loop);
    }
    pthread_mutex_unlock(&psxrs_io_lock);
    pthread_join(psxrs_io_thread, NULL);
    psxrs_io_thread = 0;
    pthread_mutex_lock(&psxrs_io_lock);
    psxrs_io_started = 0;
    psxrs_io_loop = NULL;
    psxrs_io_count = 0;
    pthread_mutex_unlock(&psxrs_io_lock);
    if (psxrs_io_manager != NULL) {
        CFRelease(psxrs_io_manager);
        psxrs_io_manager = NULL;
    }
}
