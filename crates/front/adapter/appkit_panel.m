/* appkit_panel.m — the content view, window delegate and object, plus the string/icon helpers
 * (docs/13 §4.5). The panel is drawn by AppKit here; the CAMetalLayer is the window's layer. */

#import "appkit_internal.h"
#import <QuartzCore/CATransaction.h>

@implementation PsxrsView

- (void)layout {
    [super layout];
    NSRect b = self.bounds;
    self.choice.frame = NSInsetRect(b, b.size.width * 0.15, b.size.height * 0.15);
}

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

int psxrs_choice_draw(PsxrsWindow *window, const char *heading, const char *row,
                      int back, uint8_t *pixels, size_t length) {
    CALayer *layer = WINDOW_CAST(window).view.choice;
    if (!layer) return PSXRS_ERR_WINDOW;
    @autoreleasepool {
        enum { W = 640, H = 200 };
        NSBitmapImageRep *rep = nil;
        if (heading) {
            if (!row || !pixels || length != W * H * 4) return PSXRS_ERR_ARGUMENT;
            rep = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:W
                pixelsHigh:H bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO
                colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:W * 4 bitsPerPixel:32];
            NSGraphicsContext *ctx = [NSGraphicsContext graphicsContextWithBitmapImageRep:rep];
            if (!ctx || !rep.bitmapData) return PSXRS_ERR_WINDOW;
            [NSGraphicsContext saveGraphicsState];
            NSGraphicsContext.currentContext = ctx;
            [[NSColor colorWithWhite:0.08 alpha:1] setFill];
            NSRectFill(NSMakeRect(0, 0, W, H));
            [[NSColor colorWithRed:0.97 green:0.73 blue:0.18 alpha:1] setFill];
            NSRectFill(NSMakeRect(24, 68, W - 48, 60));
            NSArray *lines = @[@(heading), @(row), back ? @"✕ / X   Select       ○ / Z   Back"
                                                        : @"✕ / X   Select"];
            for (int i = 0; i < 3; i++) {
                NSDictionary *attrs = @{
                    NSFontAttributeName: [NSFont boldSystemFontOfSize:i == 2 ? 21 : 28],
                    NSForegroundColorAttributeName: i == 1 ? NSColor.blackColor : NSColor.whiteColor
                };
                [lines[i] drawAtPoint:NSMakePoint(40, 144 - i * 63) withAttributes:attrs];
            }
            [NSGraphicsContext restoreGraphicsState];
            const uint8_t *src = rep.bitmapData;
            for (size_t i = 0; i < length; i += 4) {
                pixels[i] = src[i + 2]; pixels[i + 1] = src[i + 1];
                pixels[i + 2] = src[i]; pixels[i + 3] = 255;
            }
            if (!rep.CGImage) return PSXRS_ERR_WINDOW;
        }
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        layer.contents = (__bridge id)rep.CGImage;
        layer.hidden = !heading;
        [CATransaction commit];
        [CATransaction flush];
        return PSXRS_OK;
    }
}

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
