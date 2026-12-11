/* gamecontroller.m — the GameController section of the pad adapter (docs/13 §4.3), and the
 * adapter's one C-ABI table.
 *
 * Controllers are read synchronously from `[GCController controllers]`, so the source needs no
 * GameController run loop of its own; connect/disconnect notifications bump a generation counter
 * the source watches to rescan on arrival or removal. */
#import <string.h>
#import "input_internal.h"

static int generation = 0;
static id connect_token = nil;
static id disconnect_token = nil;

static void observe(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSNotificationCenter *center = [NSNotificationCenter defaultCenter];
        connect_token = [center addObserverForName:GCControllerDidConnectNotification
                                            object:nil
                                             queue:nil
                                        usingBlock:^(NSNotification *note) {
                                            generation++;
                                        }];
        disconnect_token = [center
            addObserverForName:GCControllerDidDisconnectNotification
                        object:nil
                         queue:nil
                    usingBlock:^(NSNotification *note) {
                        generation++;
                    }];
    });
}

int psxrs_gc_count(int *out_count) {
    observe();
    if (out_count == NULL) {
        return PSXRS_INPUT_ERR_ARGUMENT;
    }
    /* `controllers` is autoreleased: polled from a thread with no pool of its own, each call's
     * array would stay until the thread ends. */
    @autoreleasepool {
        *out_count = (int)[[GCController controllers] count];
    }
    return PSXRS_INPUT_OK;
}

int psxrs_gc_generation(int *out) {
    observe();
    if (out == NULL) {
        return PSXRS_INPUT_ERR_ARGUMENT;
    }
    *out = generation;
    return PSXRS_INPUT_OK;
}

int psxrs_gc_state(int index, PsxrsGamepadState *out) {
    observe();
    if (out == NULL) {
        return PSXRS_INPUT_ERR_ARGUMENT;
    }
    @autoreleasepool {
        NSArray<GCController *> *controllers = [GCController controllers];
        if (index < 0 || (NSUInteger)index >= controllers.count) {
            return PSXRS_INPUT_ERR_ARGUMENT;
        }
        GCController *controller = controllers[(NSUInteger)index];
        GCExtendedGamepad *gp = controller.extendedGamepad;
        if (gp == nil) {
            return PSXRS_INPUT_ERR_UNAVAILABLE;
        }
        memset(out, 0, sizeof(*out));
        uint32_t buttons = 0;
        if (gp.buttonA.pressed)
            buttons |= PSXRS_GC_A;
        if (gp.buttonB.pressed)
            buttons |= PSXRS_GC_B;
        if (gp.buttonX.pressed)
            buttons |= PSXRS_GC_X;
        if (gp.buttonY.pressed)
            buttons |= PSXRS_GC_Y;
        if (gp.leftShoulder.pressed)
            buttons |= PSXRS_GC_L1;
        if (gp.rightShoulder.pressed)
            buttons |= PSXRS_GC_R1;
        if (gp.leftTrigger.pressed)
            buttons |= PSXRS_GC_L2;
        if (gp.rightTrigger.pressed)
            buttons |= PSXRS_GC_R2;
        if (gp.leftThumbstickButton.pressed)
            buttons |= PSXRS_GC_L3;
        if (gp.rightThumbstickButton.pressed)
            buttons |= PSXRS_GC_R3;
        if (gp.buttonOptions != nil && gp.buttonOptions.pressed)
            buttons |= PSXRS_GC_OPTIONS;
        if (gp.buttonMenu.pressed)
            buttons |= PSXRS_GC_MENU;
        if (gp.buttonHome != nil && gp.buttonHome.pressed)
            buttons |= PSXRS_GC_HOME;
        if (gp.dpad.up.pressed)
            buttons |= PSXRS_GC_DPAD_UP;
        if (gp.dpad.down.pressed)
            buttons |= PSXRS_GC_DPAD_DOWN;
        if (gp.dpad.left.pressed)
            buttons |= PSXRS_GC_DPAD_LEFT;
        if (gp.dpad.right.pressed)
            buttons |= PSXRS_GC_DPAD_RIGHT;
        if ([gp isKindOfClass:[GCDualShockGamepad class]]) {
            GCDualShockGamepad *ds = (GCDualShockGamepad *)gp;
            if (ds.touchpadButton.pressed)
                buttons |= PSXRS_GC_TOUCHPAD;
        }
        out->buttons = buttons;
        out->left_x = gp.leftThumbstick.xAxis.value;
        out->left_y = gp.leftThumbstick.yAxis.value;
        out->right_x = gp.rightThumbstick.xAxis.value;
        out->right_y = gp.rightThumbstick.yAxis.value;
        out->left_trigger = gp.leftTrigger.value;
        out->right_trigger = gp.rightTrigger.value;
        const char *name = controller.vendorName != nil
                               ? controller.vendorName.UTF8String
                               : "";
        strlcpy(out->name, name, sizeof(out->name));
    }
    return PSXRS_INPUT_OK;
}

static const PsxrsInputTable table = {
    psxrs_gc_count,
    psxrs_gc_state,
    psxrs_gc_generation,
    psxrs_iohid_start,
    psxrs_iohid_count,
    psxrs_iohid_device,
    psxrs_iohid_read,
    psxrs_iohid_write,
    psxrs_iohid_stop,
};

const PsxrsInputTable *psxrs_input_table(void) {
    return &table;
}
