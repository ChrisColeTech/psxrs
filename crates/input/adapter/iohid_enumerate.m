/* iohid_enumerate.m — the Sony devices the manager sees, their descriptors, and the output report
 * the monitor sends (docs/13 §4.3). It shares the manager with io_hid_thread and iohid. */
#import "iohid_internal.h"

NSArray *psxrs_sony_devices(void) {
    NSMutableArray *out = [NSMutableArray array];
    if (psxrs_io_manager == NULL) {
        return out;
    }
    CFSetRef set = IOHIDManagerCopyDevices(psxrs_io_manager);
    if (set == NULL) {
        return out;
    }
    for (id object in (__bridge NSSet *)set) {
        IOHIDDeviceRef device = (__bridge IOHIDDeviceRef)object;
        CFTypeRef value = IOHIDDeviceGetProperty(device, CFSTR(kIOHIDVendorIDKey));
        int vendor = 0;
        if (value != NULL) {
            CFNumberGetValue((CFNumberRef)value, kCFNumberSInt32Type, &vendor);
        }
        if (vendor == 0x054c) {
            [out addObject:(__bridge id)device];
        }
    }
    CFRelease(set);
    return out;
}

int psxrs_iohid_count(int *out_count) {
    if (out_count == NULL) {
        return PSXRS_INPUT_ERR_ARGUMENT;
    }
    @autoreleasepool {
        *out_count = (int)psxrs_sony_devices().count;
    }
    return PSXRS_INPUT_OK;
}

int psxrs_iohid_device(int index, PsxrsHidDevice *out) {
    if (out == NULL) {
        return PSXRS_INPUT_ERR_ARGUMENT;
    }
    @autoreleasepool {
        NSArray *devices = psxrs_sony_devices();
        if (index < 0 || (NSUInteger)index >= devices.count) {
            return PSXRS_INPUT_ERR_ARGUMENT;
        }
        IOHIDDeviceRef device = (__bridge IOHIDDeviceRef)devices[(NSUInteger)index];
        memset(out, 0, sizeof(*out));
        out->location = psxrs_location_of(device);
        out->vendor_id = 0x054c;
        CFTypeRef value = IOHIDDeviceGetProperty(device, CFSTR(kIOHIDProductIDKey));
        int product = 0;
        if (value != NULL) {
            CFNumberGetValue((CFNumberRef)value, kCFNumberSInt32Type, &product);
        }
        out->product_id = (uint16_t)product;
        CFStringRef name = IOHIDDeviceGetProperty(device, CFSTR(kIOHIDProductKey));
        if (name != NULL) {
            CFStringGetCString(name, out->name, sizeof(out->name), kCFStringEncodingUTF8);
        }
    }
    return PSXRS_INPUT_OK;
}

int psxrs_iohid_write(uint64_t location, const uint8_t *report, size_t len) {
    if (report == NULL || len == 0) {
        return PSXRS_INPUT_ERR_ARGUMENT;
    }
    @autoreleasepool {
        IOHIDDeviceRef found = NULL;
        for (id object in psxrs_sony_devices()) {
            IOHIDDeviceRef device = (__bridge IOHIDDeviceRef)object;
            if (psxrs_location_of(device) == location) {
                found = device;
                break;
            }
        }
        if (found == NULL || IOHIDDeviceOpen(found, kIOHIDOptionsTypeNone) != kIOReturnSuccess) {
            return PSXRS_INPUT_ERR_UNAVAILABLE;
        }
        IOReturn result =
            IOHIDDeviceSetReport(found, kIOHIDReportTypeOutput, report[0], report, (CFIndex)len);
        return result == kIOReturnSuccess ? PSXRS_INPUT_OK : PSXRS_INPUT_ERR_UNAVAILABLE;
    }
}
