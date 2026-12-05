#import <AppKit/AppKit.h>
#import <QuartzCore/CAMetalLayer.h>

static void find_layers(CALayer *layer, NSMutableOrderedSet *result) {
    if ([layer isKindOfClass:CAMetalLayer.class]) {
        [result addObject:layer];
    }
    for (CALayer *child in layer.sublayers) { find_layers(child, result); }
}

static void find_views(NSView *view, NSMutableOrderedSet *layers) {
    find_layers(view.layer, layers);
    for (NSView *child in view.subviews) { find_views(child, layers); }
}

// NSScreen coordinates are in logical points. Moving the normal window keeps
// the user's display mode and Spaces configuration intact.
bool vesper_wgpui_place_window(void *raw_view, size_t index) {
    @autoreleasepool {
        NSWindow *window = ((__bridge NSView *)raw_view).window;
        NSArray<NSScreen *> *screens = NSScreen.screens;
        if (!window || index >= screens.count) { return false; }
        NSRect available = screens[index].visibleFrame;
        NSRect frame = window.frame;
        [window setFrameOrigin:NSMakePoint(NSMidX(available) - NSWidth(frame) / 2,
                                           NSMidY(available) - NSHeight(frame) / 2)];
        return window.screen == screens[index];
    }
}

static NSArray *metal_layers(NSView *view) {
    NSMutableOrderedSet *layers = [NSMutableOrderedSet orderedSet];
    find_views(view, layers);
    NSMutableArray *result = [NSMutableArray array];
    for (CAMetalLayer *metal in layers) {
        NSString *color = metal.colorspace
            ? CFBridgingRelease(CGColorSpaceCopyName(metal.colorspace)) : nil;
        [result addObject:@{@"pixel_format": @(metal.pixelFormat),
            @"color_space": color ?: [NSNull null],
            @"wants_edr": @(metal.wantsExtendedDynamicRangeContent)}];
    }
    return result;
}

// Called on AppKit's main thread while the host owns the NSView.
size_t vesper_wgpui_display(void *raw_view, uint8_t *out, size_t capacity) {
    @autoreleasepool {
        NSView *view = (__bridge NSView *)raw_view;
        NSWindow *window = view.window;
        NSScreen *screen = window.screen;
        if (!screen) { return 0; }
        NSDictionary *state = @{@"screen": screen.localizedName,
            @"display_index": @([NSScreen.screens indexOfObject:screen]),
            @"maximum_refresh_hz": @(screen.maximumFramesPerSecond),
            @"current_edr": @(screen.maximumExtendedDynamicRangeColorComponentValue),
            @"potential_edr": @(screen.maximumPotentialExtendedDynamicRangeColorComponentValue),
            @"native_fullscreen": @((window.styleMask & NSWindowStyleMaskFullScreen) != 0),
            @"metal_layers": metal_layers(window.contentView)};
        NSData *data = [NSJSONSerialization dataWithJSONObject:state options:0 error:nil];
        if (!data || data.length > capacity) { return 0; }
        [data getBytes:out length:data.length];
        return data.length;
    }
}
