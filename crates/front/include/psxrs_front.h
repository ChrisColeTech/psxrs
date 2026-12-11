/* psxrs_front.h — the AppKit window adapter's C ABI (docs/13 §4.5).
 *
 * A plain Obj-C dylib owns NSApplication, NSWindow and the content view's CAMetalLayer, and
 * exposes them to Rust as opaque handles behind these C functions. Every entry returns an error
 * code: PSXRS_OK (0) on success, or one of the PSXRS_ERR_* codes, so the Rust side maps each
 * failure to a named error. C types only; no Obj-C type crosses the boundary.
 */

#ifndef PSXRS_FRONT_H
#define PSXRS_FRONT_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Opaque handles. */
typedef struct PsxrsApp PsxrsApp;
typedef struct PsxrsWindow PsxrsWindow;

/* One error code per entry. */
enum {
    PSXRS_OK = 0,
    /* NSApplication (sharedApplication) could not be created or activated. */
    PSXRS_ERR_APP = 1,
    /* The NSWindow or its content view could not be created. */
    PSXRS_ERR_WINDOW = 2,
    /* A null or otherwise invalid argument was passed. */
    PSXRS_ERR_ARGUMENT = 3
};

/* The event kinds `psxrs_next_event` fills in. */
enum {
    PSXRS_EVENT_NONE = 0,
    PSXRS_EVENT_KEY_DOWN = 1,
    PSXRS_EVENT_KEY_UP = 2,
    PSXRS_EVENT_FLAGS_CHANGED = 3,
    /* The user clicked the window's close button. */
    PSXRS_EVENT_CLOSE = 4,
    /* The window's content size changed; width/height are points. */
    PSXRS_EVENT_RESIZE = 5
};

typedef struct {
    int kind;
    /* The macOS virtual key code, when kind is a KEY_* event; 0 otherwise. */
    uint16_t key_code;
    /* Cocoa modifier flags, for a FLAGS_CHANGED event. */
    uint32_t modifiers;
    /* The content size in points, for a RESIZE event. */
    double width;
    double height;
} PsxrsEvent;

/* Creates the shared NSApplication and sets its activation policy. Returns the app handle. */
int psxrs_app_init(PsxrsApp **out);

/* Tells macOS the process is in use for as long as it runs, whether or not its window is in
 * front or covered: without it App Nap runs a covered game's threads at the background
 * priority, and First Light's frames took 1.6 times as long (docs/waves/FPS-FL.md step 13).
 * `psxrs_app_init` calls it. Returns 1 when the activity is held. Any thread. */
int psxrs_stay_awake(void);

/* Creates a window `width` x `height` points (the content area), titled `title`. */
int psxrs_window_create(PsxrsApp *app, const char *title, double width, double height,
                        PsxrsWindow **out);

/* The content view's CAMetalLayer, presented to Vulkan as a VK_EXT_metal_surface. */
void *psxrs_window_layer(PsxrsWindow *window);

/* The caption, and the details/run-state lines the view paints under the icon. */
int psxrs_window_set_title(PsxrsWindow *window, const char *text, size_t len);
int psxrs_window_set_details(PsxrsWindow *window, const char *text, size_t len);
int psxrs_window_set_run_state(PsxrsWindow *window, const char *text, size_t len);

/* The dock and window icon, from `width` x `height` BGRA8 bytes. */
int psxrs_window_set_icon(PsxrsWindow *window, const uint8_t *bgra, uint32_t width,
                          uint32_t height);

/* Orders the window front and makes it key. */
int psxrs_window_show(PsxrsWindow *window);

/* The content size in points: set, or read. Set also resizes the CAMetalLayer drawable. */
int psxrs_window_set_frame(PsxrsWindow *window, double width, double height);
void psxrs_window_get_frame(PsxrsWindow *window, double *width, double *height);

/* The content view's backing scale (2x on Retina). */
double psxrs_window_scale(PsxrsWindow *window);

/* Sets the CAMetalLayer drawable size in pixels (the content size times the scale). */
void psxrs_layer_set_size(PsxrsWindow *window, double width, double height);

int psxrs_window_is_fullscreen(PsxrsWindow *window);
int psxrs_window_toggle_fullscreen(PsxrsWindow *window);

/* Closes the window; the run loop then sees EVENT_CLOSE and the close drains. */
void psxrs_window_close(PsxrsWindow *window);

/* Drains one event from the app queue, waiting at most `wait_ms` milliseconds. Returns
 * PSXRS_OK and *out = the event (PSXRS_EVENT_NONE on timeout). */
int psxrs_next_event(PsxrsWindow *window, double wait_ms, PsxrsEvent *out);

void psxrs_app_release(PsxrsApp *app);
void psxrs_window_release(PsxrsWindow *window);

#ifdef __cplusplus
}
#endif

#endif /* PSXRS_FRONT_H */
