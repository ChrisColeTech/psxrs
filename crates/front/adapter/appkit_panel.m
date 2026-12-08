/* appkit_panel.m — the content view, window delegate and object, plus the string/icon helpers
 * (docs/13 §4.5). The panel is drawn by AppKit here; the CAMetalLayer is the window's layer. */

#import "appkit_internal.h"

@implementation PsxrsView

- (instancetype)initWithFrame:(NSRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        self.wantsLayer = YES;
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (device == nil) {
            return nil;
        }
        CAMetalLayer *layer = [CAMetalLayer layer];
        layer.device = device;
        layer.opaque = YES;
        self.layer = layer;
        self.metal = layer;
        self.details = @"";
        self.runState = @"";
    }
    return self;
}

- (CALayer *)makeBackingLayer {
    return [CAMetalLayer layer];
}

- (BOOL)isOpaque {
    return YES;
}

- (void)drawRect:(NSRect)dirtyRect {
    [[NSColor whiteColor] setFill];
    NSRectFill(self.bounds);

    NSSize size = self.bounds.size;
    if (self.icon != nil) {
        NSSize icon = self.icon.size;
        double scale = 128.0 / MAX(icon.width, icon.height);
        double w = icon.width * scale;
        double h = icon.height * scale;
        NSRect rect = NSMakeRect((size.width - w) / 2.0, size.height - h - 48.0, w, h);
        [self.icon drawInRect:rect
                     fromRect:NSZeroRect
                    operation:NSCompositingOperationSourceOver
                     fraction:1.0
               respectFlipped:NO
                        hints:nil];
    }

    NSMutableString *text = [NSMutableString string];
    if (self.details.length > 0) {
        [text appendString:self.details];
    }
    if (self.runState.length > 0) {
        if (text.length > 0) {
            [text appendString:@"\n"];
        }
        [text appendString:self.runState];
    }
    if (text.length == 0) {
        return;
    }
    NSDictionary *attributes = @{
        NSFontAttributeName : [NSFont systemFontOfSize:18.0],
        NSForegroundColorAttributeName :
            [NSColor colorWithCalibratedWhite:0.15 alpha:1.0],
    };
    NSSize textSize = [text sizeWithAttributes:attributes];
    NSRect textRect = NSMakeRect((size.width - textSize.width) / 2.0,
                                 (size.height - textSize.height) / 2.0 - 56.0,
                                 textSize.width, textSize.height);
    [text drawInRect:textRect withAttributes:attributes];
}

@end

@implementation PsxrsWindowDelegate

- (BOOL)windowShouldClose:(NSWindow *)sender {
    /* The Rust side closes it once the host is ready: defer the user's close button, but let a
     * forced close through. */
    if (self.closing) {
        return YES;
    }
    self.closeRequested = YES;
    return NO;
}

- (void)windowDidResize:(NSNotification *)notification {
    NSWindow *window = notification.object;
    NSRect content = window.contentView.bounds;
    self.width = content.size.width;
    self.height = content.size.height;
    self.resized = YES;
}

@end

@implementation PsxrsWindowObject
@end

NSString *PsxrsFrontString(const char *text, size_t len) {
    if (text == NULL) {
        return nil;
    }
    return [[NSString alloc] initWithBytes:text length:len encoding:NSUTF8StringEncoding];
}

NSImage *PsxrsFrontIcon(const uint8_t *bgra, uint32_t width, uint32_t height) {
    if (bgra == NULL || width == 0 || height == 0) {
        return nil;
    }
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    if (space == NULL) {
        return nil;
    }
    CGDataProviderRef provider =
        CGDataProviderCreateWithData(NULL, bgra, (size_t)width * height * 4, NULL);
    if (provider == NULL) {
        CGColorSpaceRelease(space);
        return nil;
    }
    CGImageRef image = CGImageCreate(
        width, height, 8, 32, (size_t)width * 4, space,
        kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst, provider, NULL, YES,
        kCGRenderingIntentDefault);
    NSImage *result = nil;
    if (image != NULL) {
        result = [[NSImage alloc] initWithCGImage:image size:NSMakeSize(width, height)];
        CGImageRelease(image);
    }
    CGDataProviderRelease(provider);
    CGColorSpaceRelease(space);
    return result;
}
