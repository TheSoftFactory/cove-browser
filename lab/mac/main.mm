// The Chromium UI thread owns AppKit. A separate GPUI view belongs to every
// browser window. All updates into GPUI occur outside the browser view's draw.
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import "cove-appkit/src/lib.rs.h"
#include <unistd.h>
#include <string>
extern "C" int ChromeMain(int,const char**);
extern "C" void AperitifCheckInitialized(void);

@interface CoveSurface : NSObject
@property(nonatomic,weak) NSWindow *browser;
@property(nonatomic,strong) NSWindow *backing;
@property(nonatomic,strong) NSView *panel;
@property(nonatomic,strong) NSView *page,*viewport,*documents;
@property(nonatomic) CGFloat trim;
@property(nonatomic) uint32_t token;
@property(nonatomic) BOOL hidden;
@property(nonatomic) BOOL resizing;
@property(nonatomic) CGFloat width, inset;
@property(nonatomic) uint32_t mode;
@property(nonatomic) NSUInteger tries;
@end
@implementation CoveSurface
@end

// The renderer uses window-relative bottom-left coordinates. Keep its input
// views in a translated coordinate system and leave the browser toolbar alone.
@interface CoveDocuments : NSView
@end
@implementation CoveDocuments
- (NSView *)hitTest:(NSPoint)point {
    NSView *target=[super hitTest:point];
    return target==self ? nil : target;
}
@end

// Chromium's bridged view implements its own hit test. Keep clicks that are
// outside its visible frame in GPUI, including after tab and window changes.
@interface CoveRoot : NSView
@property(nonatomic,weak) CoveSurface *surface;
@end
@implementation CoveRoot
- (void)addSubview:(NSView *)child {
    if(self.surface.documents && [child isKindOfClass:NSClassFromString(@"WebContentsViewCocoa")]){
        [self.surface.documents addSubview:child];return;
    }
    [super addSubview:child];
}
- (void)addSubview:(NSView *)child positioned:(NSWindowOrderingMode)order relativeTo:(NSView *)relative {
    if(self.surface.documents && [child isKindOfClass:NSClassFromString(@"WebContentsViewCocoa")]){
        [self.surface.documents addSubview:child positioned:order relativeTo:relative.superview==self.surface.documents?relative:nil];return;
    }
    [super addSubview:child positioned:order relativeTo:relative];
}
- (NSView *)hitTest:(NSPoint)point {
    CoveSurface *s=self.surface;
    if(s.panel && (s.mode!=0 || !NSPointInRect(point,s.viewport.frame)))return s.panel;
    return [super hitTest:point];
}
@end

static NSMapTable<NSWindow*, CoveSurface*> *surfaces;
static uint32_t nextToken=0;
static BOOL creating=NO;
// Read only the frame roles of the local browser shell. Never descend into
// document content. An unknown layout keeps the complete browser toolbar.
struct TopBar { NSRect tabs=NSZeroRect, toolbar=NSZeroRect; int remaining=96; };
static void chromeFrames(id item,int depth,TopBar &bar) {
    if(depth>8 || --bar.remaining<0 || ![item respondsToSelector:@selector(accessibilityRole)])return;
    NSString *role=[item accessibilityRole];
    if([role isEqual:NSAccessibilityTabGroupRole]){bar.tabs=[item accessibilityFrame];return;}
    if([role isEqual:NSAccessibilityToolbarRole]){bar.toolbar=[item accessibilityFrame];return;}
    if(depth && ![role isEqual:NSAccessibilityGroupRole])return;
    if([item respondsToSelector:@selector(accessibilityChildren)])
        for(id child in [item accessibilityChildren])chromeFrames(child,depth+1,bar);
}
static CGFloat stripHeight(CoveSurface *s){
    if(!s.inset || !rendered_tabs(s.token) || (s.browser.styleMask & NSWindowStyleMaskFullScreen))return 0;
    TopBar bar;
    chromeFrames(s.page,0,bar);
    CGFloat strip=NSMaxY(bar.tabs)-NSMaxY(bar.toolbar);
    if(strip<25||strip>60||NSWidth(bar.toolbar)<NSWidth(s.page.frame)-4||
        NSHeight(bar.toolbar)<30||fabs(NSMinY(bar.tabs)-NSMaxY(bar.toolbar))>2||
        fabs(NSMaxY(s.browser.frame)-NSMaxY(bar.tabs))>2)return 0;
    return floor(strip);
}
static void layout(CoveSurface *s) {
    NSWindow *w=s.browser;
    if (!w || !s.panel || s.resizing) return;
    s.resizing=YES;
    NSRect area=w.contentView.bounds;
    CGFloat inset=s.hidden?0:MIN(s.width,MAX(0,area.size.width-290));
    s.inset=inset;
    NSSize size=area.size;

    if(!NSEqualSizes(size,s.backing.contentView.bounds.size))[s.backing setContentSize:size];
    if(!NSEqualSizes(size,s.backing.contentView.frame.size))[s.backing.contentView setFrameSize:size];
    s.panel.autoresizingMask=NSViewNotSizable;
    NSRect panelFrame=NSMakeRect(0,0,size.width,size.height);
    if(!NSEqualRects(s.panel.frame,panelFrame))s.panel.frame=panelFrame;
    s.trim=stripHeight(s);
    CGFloat footer=MAX(7,s.trim-7);
    NSRect right=NSMakeRect(inset,footer,MAX(1,area.size.width-inset-7),MAX(1,area.size.height-7-footer));
    if(!NSEqualRects(s.viewport.frame,right))s.viewport.frame=right;
    NSRect page=NSMakeRect(0,0,right.size.width,right.size.height+s.trim);
    if(!NSEqualRects(s.page.frame,page))s.page.frame=page;
    if(!NSEqualRects(s.documents.frame,page))s.documents.frame=page;
    NSPoint origin=NSMakePoint(0,NSHeight(area)-NSHeight(page));
    if(!NSEqualPoints(s.documents.bounds.origin,origin))[s.documents setBoundsOrigin:origin];
    [s.panel.layer setNeedsDisplay];
    NSRect f=w.frame;
    CGFloat top=NSMaxY(NSScreen.screens.firstObject.frame)-NSMaxY(f);
    panel_geometry(s.token,round(f.origin.x),round(top),round(f.size.width),round(f.size.height),round(inset),round(footer),w.keyWindow);
    s.resizing=NO;
}
static void tick(CoveSurface *s){
    if(!s.panel)return;
    NSDate *now=NSDate.date;
    NSDateFormatter *fmt=[NSDateFormatter new];
    fmt.locale=[NSLocale localeWithLocaleIdentifier:@"en_US_POSIX"];
    fmt.dateFormat=@"h:mm";
    NSString *a=[fmt stringFromDate:now];
    fmt.dateFormat=@"HH:mm";
    NSString *b=[fmt stringFromDate:now];
    fmt.locale=NSLocale.currentLocale;
    fmt.dateFormat=@"EEEE, MMMM d";
    set_clock(s.token,a.UTF8String,b.UTF8String,[fmt stringFromDate:now].UTF8String);
}
static void mount(NSWindow *w) {
    if(!w || creating || ![w isKindOfClass:NSClassFromString(@"BrowserNativeWidgetWindow")] ||
       !w.isVisible || !w.contentView || w.attachedSheet)return;
    CoveSurface *known=[surfaces objectForKey:w];
    if(known.panel){layout(known);return;}
    creating=YES;
    CoveSurface *s=known;
    if (!s){
        s=[CoveSurface new];
        s.token=++nextToken;
        s.browser=w;
        s.width=250;
        [surfaces setObject:s forKey:w];
        attach_panel(s.token);
    }
    NSString *title=[NSString stringWithFormat:@"Cove controls %u",s.token];
    for(NSWindow *candidate in NSApp.windows){
        if(![candidate isKindOfClass:NSClassFromString(@"GPUIWindow")] || ![candidate.title isEqualToString:title])continue;
        for(NSView *view in candidate.contentView.subviews){
            if([view isKindOfClass:NSClassFromString(@"GPUIView")]){
                s.backing=candidate;s.panel=view;break;
            }
        }
    }
    if(!s.panel){
        creating=NO;
        if (++s.tries<45) dispatch_after(dispatch_time(DISPATCH_TIME_NOW,35*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
            if([surfaces objectForKey:w]==s && !s.panel) mount(w);
        });
        return;
    }
    s.page=w.contentView;
    CoveRoot *root=[[CoveRoot alloc]initWithFrame:s.page.frame];
    root.surface=s;
    root.wantsLayer=YES;
    root.layer.backgroundColor=[NSColor colorWithSRGBRed:0.85 green:0.83 blue:0.93 alpha:1].CGColor;
    w.contentView=root;
    s.viewport=[[NSView alloc]initWithFrame:root.bounds];
    s.viewport.wantsLayer=YES;
    s.viewport.layer.cornerRadius=13;
    s.viewport.layer.masksToBounds=YES;
    s.viewport.clipsToBounds=YES;
    [root addSubview:s.viewport];
    [s.viewport addSubview:s.page];
    s.documents=[[CoveDocuments alloc]initWithFrame:s.page.bounds];
    [s.viewport addSubview:s.documents positioned:NSWindowAbove relativeTo:s.page];
    for(NSView *view in [s.page.subviews copy]){
        if([view isKindOfClass:NSClassFromString(@"WebContentsViewCocoa")])[s.documents addSubview:view];
    }
    s.page.autoresizingMask=NSViewNotSizable;

    [s.panel removeFromSuperview];
    [root addSubview:s.panel positioned:NSWindowBelow relativeTo:s.viewport];
    [surfaces setObject:s forKey:w];
    creating=NO;
    layout(s);
    tick(s);
}
static void menuCommand(NSWindow *w,uint32_t op){
    if(!w.keyWindow || !op)return;
    if(op==11){
        CoveSurface *s=[surfaces objectForKey:w];
        s.hidden=!s.hidden;layout(s);return;
    }
    NSArray<NSString*> *keys=@[@"",@"t",@"l",@"w",@"r",@"[",@"]",@"f",@"n",@"{",@"}"];
    if(op>=keys.count)return;
    NSEventModifierFlags mods=NSEventModifierFlagCommand;
    if(op>8)mods|=NSEventModifierFlagShift;
    NSEvent *e=[NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
        modifierFlags:mods timestamp:NSProcessInfo.processInfo.systemUptime
        windowNumber:w.windowNumber context:nil characters:keys[op] charactersIgnoringModifiers:keys[op] isARepeat:NO keyCode:0];
    [NSApp.mainMenu performKeyEquivalent:e];
}
#ifdef COVE_WINDOW_TEST
static void proof(void);
#endif
static void observe(void){
    surfaces=[NSMapTable weakToStrongObjectsMapTable];
    NSTimer *clock=[[NSTimer alloc] initWithFireDate:[NSDate dateWithTimeIntervalSince1970:(floor(NSDate.date.timeIntervalSince1970/60)+1)*60]
        interval:60 repeats:YES block:^(NSTimer *timer){
            for(CoveSurface *s in surfaces.objectEnumerator)tick(s);
        }];
    clock.tolerance=0.35;
    [[NSRunLoop mainRunLoop] addTimer:clock forMode:NSRunLoopCommonModes];
    CFRunLoopObserverRef observer=CFRunLoopObserverCreateWithHandler(NULL,kCFRunLoopBeforeWaiting,true,0,
        ^(CFRunLoopObserverRef,CFRunLoopActivity){
            for(CoveSurface *s in surfaces.objectEnumerator) {
                if(!s.panel)continue;
                uint32_t mode=panel_mode(s.token);
                if(s.mode!=mode){
                    s.mode=mode;
#ifdef COVE_WINDOW_TEST
                    static dispatch_once_t fixture;
                    if(mode==1 && s.token==1)dispatch_once(&fixture,^{proof();});
#endif
                    dispatch_async(dispatch_get_main_queue(),^{
                        if(!s.browser || !s.panel)return;
                        s.viewport.hidden=s.mode!=0;
                        layout(s);
                        if(s.mode)[s.browser makeFirstResponder:s.panel];
                        else if(s.browser.firstResponder==s.panel)[s.browser makeFirstResponder:s.page];
                        [s.panel.layer setNeedsDisplay];
                    });
                }
                if(take_panel_damage(s.token)){
                    [s.panel.layer setNeedsDisplay];
                    if(s.mode==0&&!s.trim)dispatch_async(dispatch_get_main_queue(),^{
                        if(s.browser && s.inset && rendered_tabs(s.token) && stripHeight(s))layout(s);
                    });
                }
                uint32_t op=take_menu_action(s.token);
                if(op)dispatch_async(dispatch_get_main_queue(),^{menuCommand(s.browser,op);});
            }
        });
    CFRunLoopAddObserver(CFRunLoopGetMain(),observer,kCFRunLoopCommonModes);
    CFRelease(observer);
    NSNotificationCenter *center=NSNotificationCenter.defaultCenter;
    for(NSNotificationName name in @[NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification,
       NSWindowDidResizeNotification,NSWindowDidMoveNotification, NSWindowDidChangeOcclusionStateNotification,
       NSWindowDidEnterFullScreenNotification,NSWindowDidExitFullScreenNotification]) {
        [center addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *n){
            NSWindow *w=n.object;
            if(![w isKindOfClass:NSClassFromString(@"BrowserNativeWidgetWindow")])return;
            dispatch_async(dispatch_get_main_queue(),^{mount(w);});
        }];
    }
    [center addObserverForName:NSWindowWillCloseNotification object:nil queue:nil usingBlock:^(NSNotification *n){
        CoveSurface *s=[surfaces objectForKey:n.object];
        if(!s)return;
        [surfaces removeObjectForKey:n.object];
        [s.panel removeFromSuperview];
        dispatch_async(dispatch_get_main_queue(),^{detach_panel(s.token);});
    }];
    [NSEvent addLocalMonitorForEventsMatchingMask:(NSEventMaskMouseMoved|NSEventMaskLeftMouseDown|NSEventMaskLeftMouseUp|
            NSEventMaskLeftMouseDragged|NSEventMaskScrollWheel) handler:^NSEvent*(NSEvent *e){
        CoveSurface *s=[surfaces objectForKey:e.window];
        if(!s.panel||s.panel.hidden)return e;
        static __weak CoveSurface *drag;
        CGFloat x=e.locationInWindow.x;
        if(e.type==NSEventTypeLeftMouseDown){
            if(s.mode!=2&&s.inset>0&&fabs(x-s.inset)<3){drag=s;return nil;}
            if(s.mode!=2 && ((x>76 && x<MAX(85,s.inset-163)) || (x>s.inset-125 && x<s.inset-94) || (s.mode==1 && x>s.inset && x<s.panel.bounds.size.width-113)) && e.locationInWindow.y>s.panel.bounds.size.height-44){
                [s.browser performWindowDragWithEvent:e];return nil;
            }
        }
        if(drag==s && e.type==NSEventTypeLeftMouseDragged){
            s.width=MAX(240,MIN(x,480));layout(s);return nil;
        }
        if(drag==s && e.type==NSEventTypeLeftMouseUp){drag=nil;return nil;}
        if(!NSPointInRect(e.locationInWindow,s.viewport.frame) || s.mode!=0)
            dispatch_async(dispatch_get_main_queue(),^{[s.panel.layer setNeedsDisplay];});
        return e;
    }];
    [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown handler:^NSEvent*(NSEvent *e){
        CoveSurface *s=[surfaces objectForKey:e.window];
        if(!s.panel||e.window.attachedSheet)return e;
        BOOL cmd=e.modifierFlags & NSEventModifierFlagCommand;
        BOOL shift=e.modifierFlags & NSEventModifierFlagShift;
        BOOL opt=e.modifierFlags & NSEventModifierFlagOption;
        NSString *k=cmd?e.charactersIgnoringModifiers.lowercaseString:e.characters;
        if(!k)return e;
        if(cmd&&!shift&&!opt&&[k isEqualToString:@"s"]){
            s.hidden=!s.hidden;layout(s);return nil;
        }
        if(s.panel.hidden)return e;
        uint32_t mods=(cmd?1:0)|(shift?2:0)|(opt?4:0);
        if(cmd&&[k isEqualToString:@"v"]&&panel_key(s.token,"",16)){
            NSString *value=[NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
            if(value&&value.length<=48000)panel_key(s.token,value.UTF8String,32);
            return nil;
        }
        if(panel_key(s.token,k.UTF8String,mods))return nil;
        if(s.mode!=0&&!cmd)return nil;
        return e;
    }];
}
#ifdef COVE_WINDOW_TEST
#import "window_test.h"
#endif
int main(int argc,const char **argv){
    AperitifCheckInitialized();
    char directory[]="/private/tmp/cove.XXXXXXXXXXXX";
    if(!mkdtemp(directory))return 1;
    std::string socket=std::string(directory)+"/panel";
    if(setenv("COVE_PANEL_SOCKET",socket.c_str(),1)!=0)return 1;
    @autoreleasepool{observe();}
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,NSEC_PER_SEC),dispatch_get_main_queue(),^{
        for(NSWindow *w in [NSApp.windows copy])mount(w);
    });

    int result=ChromeMain(argc,argv);
    unlink(socket.c_str());rmdir(directory);
    return result;
}
