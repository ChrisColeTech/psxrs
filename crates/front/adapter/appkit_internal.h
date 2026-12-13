/* appkit_internal.h — shared declarations for the AppKit adapter's Obj-C files.
 *
 * The public C ABI is `include/psxrs_front.h`; this private header declares the objects that own
 * the NSApplication, NSWindow and CAMetalLayer, and the helpers the split `.m` files share. Not
 * part of the public boundary.
 */

#ifndef PSXRS_APPKIT_INTERNAL_H
#define PSXRS_APPKIT_INTERNAL_H

#import <Cocoa/Cocoa.h>
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>
#import "psxrs_front.h"

/* The window's content view: a CAMetalLayer backing plus the panel it paints (the icon and the
 * details and run-state lines under it). */
@interface PsxrsView : NSView
@property(nonatomic, strong) CAMetalLayer *metal;
@property(nonatomic, strong) CALayer *choice;
@property(nonatomic, strong) NSImage *icon;
@property(nonatomic, copy) NSString *details;
@property(nonatomic, copy) NSString *runState;
@end

/* Catches the close button and the resize, so the Rust loop closes the window only after the
 * presentation has detached (the Win32 WM_CLOSE flow). */
@interface PsxrsWindowDelegate : NSObject <NSWindowDelegate>
@property(nonatomic, assign) BOOL closeRequested;
/* True once the Rust side is closing the window: `windowShouldClose:` then returns YES, so the
 * deferred close (which returned NO for the user's close button) goes through. */
@property(nonatomic, assign) BOOL closing;
@property(nonatomic, assign) BOOL resized;
@property(nonatomic, assign) double width;
@property(nonatomic, assign) double height;
@end

/* The opaque PsxrsWindow* in the public header is really this object. */
@interface PsxrsWindowObject : NSObject
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) PsxrsView *view;
@property(nonatomic, strong) PsxrsWindowDelegate *delegate;
@end

/* UTF-8 bytes -> NSString, or nil on invalid input/empty. */
NSString *PsxrsFrontString(const char *text, size_t len);
/* BGRA8 bytes -> NSImage, or nil on allocation failure. */
NSImage *PsxrsFrontIcon(const uint8_t *bgra, uint32_t width, uint32_t height);

/* Private, nonmodal choice surface. The same BGRA bitmap is used for capture. */
int psxrs_choice_prepare(PsxrsWindow *window);
int psxrs_choice_focus(PsxrsWindow *window);
int psxrs_choice_draw(PsxrsWindow *window, const char *heading, const char *row,
                      int back, uint8_t *pixels, size_t length);

/* The public header declares `struct PsxrsApp` and `struct PsxrsWindow`; the casts below move
 * between the opaque tag and the real object types (all plain pointers). */
#define APP_CAST(app) ((__bridge NSApplication *)app)
#define WINDOW_CAST(window) ((__bridge PsxrsWindowObject *)window)

#endif /* PSXRS_APPKIT_INTERNAL_H */
