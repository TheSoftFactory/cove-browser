// Entry point for the lab's own browser bundle. Keep Chromium's normal event loop,
// renderer sandbox and extension UI. The original framework and helpers are unchanged.
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import "cove-appkit/src/lib.rs.h"
#include <unistd.h>
#include <string>

extern "C" int ChromeMain(int, const char **);
extern "C" void AperitifCheckInitialized(void);

static NSView *content;
static NSWindow *backing;
static NSView *panel;
static __weak NSWindow *browser;
static CGFloat width = 284;
static BOOL hidden = NO;
static BOOL resizing = NO;
static BOOL starting = NO;

static void layout(void) {
    NSWindow *window = browser;
    if (!window || !panel || resizing) return;
    NSView *page = content;
    NSView *surface = page.superview;
    if (!surface) return;
    resizing = YES;
    NSRect rect = surface.bounds;
    CGFloat inset = hidden || rect.size.width < width+550 || (window.styleMask & NSWindowStyleMaskFullScreen) ? 0 : width;
    NSRect right = NSMakeRect(inset,0,rect.size.width-inset,rect.size.height);
    if (!NSEqualRects(page.frame,right)) page.frame = right;
    if (panel.superview != surface) {
        [panel removeFromSuperview];
        [surface addSubview:panel positioned:NSWindowAbove relativeTo:page];
    }
    panel.hidden = inset == 0;
    if (inset) {
        NSSize size = NSMakeSize(width, rect.size.height-34);
        if (!NSEqualSizes(size,backing.contentView.bounds.size)) [backing setContentSize:size];
        panel.frame = NSMakeRect(0,0,width,rect.size.height-34);
        panel.needsDisplay = YES;
    }
    resizing = NO;
}
static void mount(NSWindow *w) {
    if (starting || !w || ![w isKindOfClass:NSClassFromString(@"BrowserNativeWidgetWindow")] ||
        w.frame.size.width < 700 || !w.isVisible || w.attachedSheet) return;
    if (browser && browser != w && browser.visible) return;
    starting = YES;
    if (!panel) {
        attach_panel();
        for (NSWindow *candidate in NSApp.windows) {
            if (![candidate isKindOfClass:NSClassFromString(@"GPUIWindow")]) continue;
            for(NSView *view in candidate.contentView.subviews) {
                if ([view isKindOfClass:NSClassFromString(@"GPUIView")]) {
                    backing = candidate;
                    panel = view;
                    break;
                }
            }
        }
    }
    if (!panel) {
        static int tries = 0;
        if (++tries < 40) dispatch_after(dispatch_time(DISPATCH_TIME_NOW,50*NSEC_PER_MSEC),dispatch_get_main_queue(),^{ mount(w); });
        starting=NO;
        return;
    }
    if (!content) {
        content = w.contentView;
        NSView *container=[[NSView alloc] initWithFrame:content.frame];
        container.wantsLayer=YES;
        w.contentView=container;
        [container addSubview:content];
        content.autoresizingMask=NSViewNotSizable;
    }
    browser = w;
    layout();
    starting = NO;
}
static void observe(void) {
    // The GPUI backing window is never shown and therefore has no running
    // display link. Let AppKit paint the reparented layer on actual changes.
    CFRunLoopObserverRef changes = CFRunLoopObserverCreateWithHandler(NULL,
        kCFRunLoopBeforeWaiting, true, 0, ^(CFRunLoopObserverRef, CFRunLoopActivity){
            if (panel && !panel.hidden && take_panel_damage()) [panel.layer setNeedsDisplay];
        });
    CFRunLoopAddObserver(CFRunLoopGetMain(), changes, kCFRunLoopCommonModes);
    CFRelease(changes);
    [NSEvent addLocalMonitorForEventsMatchingMask:(NSEventMaskMouseMoved | NSEventMaskLeftMouseDown |
        NSEventMaskLeftMouseDragged | NSEventMaskLeftMouseUp | NSEventMaskScrollWheel) handler:^NSEvent*(NSEvent *e) {
        if(panel && !panel.hidden && e.window==browser && e.locationInWindow.x<=width)
            dispatch_async(dispatch_get_main_queue(),^{ [panel.layer setNeedsDisplay]; });
        return e;
    }];
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
    for(NSNotificationName name in @[NSWindowDidBecomeKeyNotification,NSWindowDidResizeNotification,
          NSWindowDidExitFullScreenNotification,NSWindowDidEnterFullScreenNotification]) {
        [center addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *n){
            NSWindow *w = n.object;
            if (w == backing || starting || resizing) return;
            if (w == browser) dispatch_async(dispatch_get_main_queue(),^{ layout(); });
            else if (!browser) dispatch_async(dispatch_get_main_queue(),^{ mount(w); });
        }];
    }
    [center addObserverForName:NSWindowWillCloseNotification object:nil queue:nil usingBlock:^(NSNotification *n){
        if (n.object == browser) {
            [panel removeFromSuperview];
            content=nil;
            browser = nil;
            dispatch_async(dispatch_get_main_queue(),^{ mount(NSApp.mainWindow); });
        }
    }];
    [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown handler:^NSEvent*(NSEvent *e){
        if (browser && e.window==browser && (e.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask)==NSEventModifierFlagCommand &&
            [e.charactersIgnoringModifiers isEqualToString:@"s"]) {
            hidden=!hidden;
            layout();
            return nil;
        }
        return e;
    }];
}
int main(int argc, const char **argv) {
    AperitifCheckInitialized();
    char directory[]="/private/tmp/cove.XXXXXXXXXXXX";
    if (!mkdtemp(directory)) return 1;
    std::string socket=std::string(directory)+"/panel";
    if (setenv("COVE_PANEL_SOCKET",socket.c_str(),1)!=0) return 1;
    @autoreleasepool { observe(); }
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC),dispatch_get_main_queue(),^{
        for (NSWindow *w in [NSApp.windows copy]) mount(w);
    });
#ifdef COVE_WINDOW_TEST
    for (int delay=2; delay<=5; delay++) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,delay*NSEC_PER_SEC),dispatch_get_main_queue(),^{
            NSUInteger count=0;
            for (NSWindow *w in NSApp.windows) if (w.visible && w.frame.size.width>250 && w.frame.size.height>200) count++;
            fprintf(stderr,"layout %d visible=%lu mounted=%d tabs=%lu native=%s page=%s frame=%s\n",delay,
                (unsigned long)count,panel!=nil && panel.window==browser,(unsigned long)rendered_tabs(),
                NSStringFromRect(panel.frame).UTF8String,NSStringFromRect(content.frame).UTF8String,
                NSStringFromRect(browser.frame).UTF8String);
            for(NSView *child in content.subviews) fprintf(stderr,"view %s %s\n",NSStringFromClass(child.class).UTF8String,NSStringFromRect(child.frame).UTF8String);
            if (delay==3) [browser setContentSize:NSMakeSize(1100,750)];
            if (delay==4 && panel && browser) {
                NSPoint pt=[panel convertPoint:NSMakePoint(50,panel.isFlipped?111:panel.bounds.size.height-111) toView:nil];
                for(NSNumber *kind in @[@(NSEventTypeLeftMouseDown),@(NSEventTypeLeftMouseUp)]) {
                    NSEvent *event=[NSEvent mouseEventWithType:(NSEventType)kind.unsignedIntegerValue
                        location:pt modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime
                        windowNumber:browser.windowNumber context:nil eventNumber:1 clickCount:1 pressure:1];
                    [NSApp sendEvent:event];
                }
            }
        });
    }
#endif
    int result=ChromeMain(argc,argv);
    unlink(socket.c_str());
    rmdir(directory);
    return result;
}
