/* appkit_window.m — the window ledger: create, show, present the CAMetalLayer, and set the
 * visible content (docs/13 §4.5). The window object and view live in appkit_panel.m. */

#import <string.h>
#import "appkit_internal.h"

int psxrs_choice_prepare(PsxrsWindow *window) {
    PsxrsView *view = WINDOW_CAST(window).view;
    if (!view.metal) return PSXRS_ERR_WINDOW;
    @autoreleasepool {
        view.choice = [CALayer layer];
        view.choice.contentsGravity = kCAGravityResizeAspect;
        view.choice.hidden = YES;
        [view.metal addSublayer:view.choice];
        view.needsLayout = YES;
        [view layoutSubtreeIfNeeded];
        return view.choice.superlayer == view.metal && !CGRectIsEmpty(view.choice.bounds)
            ? PSXRS_OK : PSXRS_ERR_WINDOW;
    }
}

int psxrs_choice_focus(PsxrsWindow *window) {
    NSWindow *w = WINDOW_CAST(window).window;
    if (!w.isVisible || w.isMiniaturized) return 0;
    return w.isKeyWindow && NSApp.isActive ? 2 : 1;
}

int psxrs_window_create(PsxrsApp *app, const char *title, double width, double height,
                        PsxrsWindow **out) {
    if (app == NULL || title == NULL || out == NULL || width <= 0.0 || height <= 0.0) {
        return PSXRS_ERR_ARGUMENT;
    }
    @autoreleasepool {
        NSRect frame = NSMakeRect(0, 0, width, height);
        NSUInteger mask = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
                          NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable;
        NSWindow *window = [[NSWindow alloc] initWithContentRect:frame
                                                       styleMask:mask
                                                         backing:NSBackingStoreBuffered
                                                           defer:NO];
        if (window == nil) {
            return PSXRS_ERR_WINDOW;
        }
        PsxrsView *view = [[PsxrsView alloc] initWithFrame:frame];
        if (view == nil) {
            return PSXRS_ERR_WINDOW;
        }
        window.contentView = view;
        window.collectionBehavior = NSWindowCollectionBehaviorFullScreenPrimary;
        /* The object owns the window: closing must not release it (the object does). */
        window.releasedWhenClosed = NO;
        window.title = PsxrsFrontString(title, strlen(title));

        PsxrsWindowObject *object = [[PsxrsWindowObject alloc] init];
        if (object == nil) {
            return PSXRS_ERR_WINDOW;
        }
        object.window = window;
        object.view = view;
        object.delegate = [[PsxrsWindowDelegate alloc] init];
        window.delegate = object.delegate;

        /* __bridge_retained: the opaque pointer takes the object's one strong reference, so the
         * object outlives this function; psxrs_window_release balances it. */
        *out = (__bridge_retained PsxrsWindow *)object;
        return PSXRS_OK;
    }
}

void *psxrs_window_layer(PsxrsWindow *window) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil) {
        return NULL;
    }
    return (__bridge void *)object.view.metal;
}

static int setString(PsxrsWindow *window, NSString *value, int which) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil || value == nil) {
        return PSXRS_ERR_ARGUMENT;
    }
    @autoreleasepool {
        switch (which) {
        case 0:
            object.window.title = value;
            break;
        case 1:
            object.view.details = value;
            object.view.needsDisplay = YES;
            break;
        default:
            object.view.runState = value;
            object.view.needsDisplay = YES;
            break;
        }
    }
    return PSXRS_OK;
}

int psxrs_window_set_title(PsxrsWindow *window, const char *text, size_t len) {
    return setString(window, PsxrsFrontString(text, len), 0);
}

int psxrs_window_set_details(PsxrsWindow *window, const char *text, size_t len) {
    return setString(window, PsxrsFrontString(text, len), 1);
}

int psxrs_window_set_run_state(PsxrsWindow *window, const char *text, size_t len) {
    return setString(window, PsxrsFrontString(text, len), 2);
}

int psxrs_window_set_icon(PsxrsWindow *window, const uint8_t *bgra, uint32_t width,
                          uint32_t height) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil) {
        return PSXRS_ERR_ARGUMENT;
    }
    NSImage *icon = PsxrsFrontIcon(bgra, width, height);
    if (icon == nil) {
        return PSXRS_ERR_ARGUMENT;
    }
    @autoreleasepool {
        object.view.icon = icon;
        object.view.needsDisplay = YES;
        [NSApp setApplicationIconImage:icon];
    }
    return PSXRS_OK;
}

int psxrs_window_show(PsxrsWindow *window) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil) {
        return PSXRS_ERR_ARGUMENT;
    }
    @autoreleasepool {
        [object.window makeKeyAndOrderFront:nil];
        [object.window center];
        NSRect content = object.view.bounds;
        double scale = object.window.backingScaleFactor;
        object.view.metal.drawableSize =
            CGSizeMake(content.size.width * scale, content.size.height * scale);
    }
    return PSXRS_OK;
}

double psxrs_window_scale(PsxrsWindow *window) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil || object.window == nil) {
        return 1.0;
    }
    return object.window.backingScaleFactor;
}

void psxrs_layer_set_size(PsxrsWindow *window, double width, double height) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil || object.view.metal == nil) {
        return;
    }
    object.view.metal.drawableSize = CGSizeMake(width, height);
}

int psxrs_window_toggle_fullscreen(PsxrsWindow *window) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil) {
        return PSXRS_ERR_ARGUMENT;
    }
    @autoreleasepool {
        [object.window toggleFullScreen:nil];
    }
    return PSXRS_OK;
}

void psxrs_window_close(PsxrsWindow *window) {
    PsxrsWindowObject *object = WINDOW_CAST(window);
    if (object == nil) {
        return;
    }
    @autoreleasepool {
        /* Force the close: the delegate's windowShouldClose: returns YES now, where it deferred
         * the user's close button. */
        object.delegate.closing = YES;
        [object.window close];
    }
}

void psxrs_window_release(PsxrsWindow *window) {
    /* __bridge_transfer: the opaque pointer's ownership returns to ARC; it is released here. */
    PsxrsWindowObject *object = (__bridge_transfer PsxrsWindowObject *)window;
    if (object == nil) {
        return;
    }
    @autoreleasepool {
        object.window.delegate = nil;
        object.window.contentView = nil;
    }
}
