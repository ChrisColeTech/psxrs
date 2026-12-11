/* appkit.m — the application and the event drain (docs/13 §4.5). The shared NSApplication is
 * created and activated once; `psxrs_next_event` dequeues one NSEvent and maps it to the C
 * event kinds in the public header. */

#import "appkit_internal.h"

/* The activity that keeps the process out of App Nap, held until the process ends. */
static id<NSObject> psxrs_activity;

int psxrs_stay_awake(void) {
    @autoreleasepool {
        @synchronized([NSProcessInfo class]) {
            if (psxrs_activity == nil) {
                NSActivityOptions options =
                    NSActivityUserInitiatedAllowingIdleSystemSleep | NSActivityLatencyCritical;
                psxrs_activity = [[NSProcessInfo processInfo]
                    beginActivityWithOptions:options
                                      reason:@"a game is running"];
            }
            return psxrs_activity != nil;
        }
    }
}

int psxrs_app_init(PsxrsApp **out) {
    if (out == NULL) {
        return PSXRS_ERR_ARGUMENT;
    }
    @autoreleasepool {
        NSApplication *app = [NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        [app activateIgnoringOtherApps:YES];
        (void)psxrs_stay_awake();
        *out = (__bridge PsxrsApp *)app;
        return PSXRS_OK;
    }
}

void psxrs_app_release(PsxrsApp *app) {
    (void)app;
    /* The shared NSApplication outlives the run; there is nothing to release. */
}

int psxrs_next_event(PsxrsWindow *window, double wait_ms, PsxrsEvent *out) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil || out == NULL) {
        return PSXRS_ERR_ARGUMENT;
    }
    if (object.delegate.closeRequested) {
        object.delegate.closeRequested = NO;
        out->kind = PSXRS_EVENT_CLOSE;
        out->key_code = 0;
        out->modifiers = 0;
        out->width = out->height = 0.0;
        return PSXRS_OK;
    }
    if (object.delegate.resized) {
        object.delegate.resized = NO;
        out->kind = PSXRS_EVENT_RESIZE;
        out->key_code = 0;
        out->modifiers = 0;
        out->width = object.delegate.width;
        out->height = object.delegate.height;
        return PSXRS_OK;
    }
    @autoreleasepool {
        NSEvent *event = [NSApp
            nextEventMatchingMask:NSEventMaskAny
                        untilDate:[NSDate dateWithTimeIntervalSinceNow:wait_ms / 1000.0]
                           inMode:NSDefaultRunLoopMode
                          dequeue:YES];
        switch (event.type) {
        case NSEventTypeKeyDown:
            /* A held key never repeats an action; report only the first down. */
            out->kind = event.isARepeat ? PSXRS_EVENT_NONE : PSXRS_EVENT_KEY_DOWN;
            out->key_code = event.keyCode;
            out->modifiers = (uint32_t)event.modifierFlags;
            break;
        case NSEventTypeKeyUp:
            out->kind = PSXRS_EVENT_KEY_UP;
            out->key_code = event.keyCode;
            out->modifiers = (uint32_t)event.modifierFlags;
            break;
        default:
            out->kind = PSXRS_EVENT_NONE;
            out->key_code = 0;
            out->modifiers = 0;
            out->width = out->height = 0.0;
            break;
        }
        [NSApp sendEvent:event];
    }
    return PSXRS_OK;
}
