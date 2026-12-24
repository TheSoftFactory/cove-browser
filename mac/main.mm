// The Chromium UI thread owns AppKit. A separate GPUI view belongs to every
// browser window. All updates into GPUI occur outside the browser view's draw.
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import "cove-appkit/src/lib.rs.h"
#include <unistd.h>
#include <string>
extern "C" int ChromeMain(int,const char**);
extern "C" void AperitifCheckInitialized(void);

@class CoveInput;
@interface CoveSurface : NSObject
@property(nonatomic,strong) CoveInput *input;
@property(nonatomic,weak) NSWindow *browser;
@property(nonatomic,strong) NSWindow *backing;
@property(nonatomic,strong) NSView *panel;
@property(nonatomic,strong) NSView *page,*viewport,*documents;
@property(nonatomic) CGFloat trim;
@property(nonatomic) BOOL isPrivate,transition,ready;
@property(nonatomic) CFTimeInterval nextSync,nextPinsCheck,nextFrameCheck;
// Weak references are only invalidation hints. A click always retrieves
// its target from the current frame, never from a previous observation.
@property(nonatomic,weak) id addressField,pinGroup;
@property(nonatomic) BOOL localRows;
@property(nonatomic,copy) NSDictionary *lastControls;
@property(nonatomic) uint32_t token;
@property(nonatomic) BOOL hidden;
@property(nonatomic) BOOL resizing;
@property(nonatomic) CGFloat width, inset;
@property(nonatomic) uint32_t mode;
@property(nonatomic) NSUInteger tries;
@end
@implementation CoveSurface
@end

static void fitDocument(CoveSurface *s);

// The renderer uses window-relative bottom-left coordinates. Keep its input
// views in a translated coordinate system consistent with the clipped page.
@interface CoveDocuments : NSView
@property(nonatomic,weak) CoveSurface *surface;
@property(nonatomic) BOOL pendingFit;
@end
@implementation CoveDocuments
// Observe only this window's web documents. Chromium can reapply its
// full-display frame after AppKit's last window resize notification.
- (void)didAddSubview:(NSView *)view {
    [super didAddSubview:view];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(documentChanged:)
        name:NSViewFrameDidChangeNotification object:view];
    view.postsFrameChangedNotifications=YES;
}
- (void)willRemoveSubview:(NSView *)view {
    [NSNotificationCenter.defaultCenter removeObserver:self name:NSViewFrameDidChangeNotification object:view];
    [super willRemoveSubview:view];
}
- (void)documentChanged:(NSNotification *)note {
    CoveSurface *s=self.surface;
    if(!s || s.transition || s.resizing || self.pendingFit || !(s.browser.styleMask & NSWindowStyleMaskFullScreen))return;
    NSView *doc=note.object;
    if(NSWidth(doc.frame)!=NSWidth(s.browser.contentView.bounds))return;
    self.pendingFit=YES;
    dispatch_async(dispatch_get_main_queue(),^{
        self.pendingFit=NO;
        if(s.panel && s.ready && s.browser.visible)fitDocument(s);
    });
}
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
    if(s.panel && (s.viewport.alphaValue==0 || !NSPointInRect(point,s.viewport.frame)))return s.panel;
    return [super hitTest:point];
}
@end

static NSMapTable<NSWindow*, CoveSurface*> *surfaces;
static uint32_t nextToken=0;
static BOOL creating=NO;
#import "toolbar.h"
#import "input.h"
#import "links.h"

// Full-screen Chromium reparents both bars into macOS titlebar accessories.
// Suppress those views even when AppKit reveals its menu bar at the top.
static void hideAccessories(NSWindow *w) {
    for(NSTitlebarAccessoryViewController *c in w.titlebarAccessoryViewControllers){
        if(![c.view isKindOfClass:NSClassFromString(@"ImmersiveModeView")] &&
           ![c.view isKindOfClass:NSClassFromString(@"TabTitlebarView")])continue;
        if(!c.view.hidden)c.view.hidden=YES;
        if(c.fullScreenMinHeight!=0)c.fullScreenMinHeight=0;
        if(!c.hidden)c.hidden=YES;
        if(w.toolbar.visible)w.toolbar.visible=NO;
    }
}
// Measure the document itself. This includes any bookmark bar and works for
// popup windows with a different frame. Never fall back to a visible strip.
static CGFloat documentInset(CoveSurface *s,const BrowserControls &bar){
    CGFloat measured=CGFLOAT_MAX;
    for(NSView *v in s.documents.subviews){
        if(v.hidden || NSIsEmptyRect(v.frame))continue;
        CGFloat top=NSHeight(s.page.frame)-NSHeight(v.frame);
        if(top>=0 && top<320)measured=MIN(measured,top);
    }
    BOOL full=(s.browser.styleMask & NSWindowStyleMaskFullScreen)!=0;
    if(full && measured==CGFLOAT_MAX && !s.transition){
        for(NSTitlebarAccessoryViewController *c in s.browser.titlebarAccessoryViewControllers){
            if(c.view.hidden && [c.view isKindOfClass:NSClassFromString(@"TabTitlebarView")])return 0;
        }
    }
    if(measured==CGFLOAT_MAX)return -1;
    if(!full && bar.tabs && measured<70)return -1;
    if(!full && bar.toolbar && measured<30)return -1;
    return ceil(measured);
}
// During an immersive transition Chromium may apply the whole display
// width to either the page or its renderer. The height can still exclude
// one or both of the outgoing title bars. Only repair a single document.
// Split panes and docked developer tools have their own layout.
static void fitDocument(CoveSurface *s){
    if(s.transition || !(s.browser.styleMask & NSWindowStyleMaskFullScreen) || s.trim>0)return;
    NSView *doc=nil;
    for(NSView *v in s.documents.subviews){
        if(v.hidden || NSIsEmptyRect(v.frame))continue;
        if(doc)return;
        doc=v;
    }
    if(!doc)return;
    NSSize full=s.browser.contentView.bounds.size;
    auto displaySized=[full](NSSize size){
        // The outgoing tab strip and toolbar occupy up to 88 points.
        return size.width==full.width && size.height>=full.height-88 && size.height<=full.height;
    };
    if(displaySized(doc.frame.size))doc.frame=s.documents.bounds;
    if(!NSEqualSizes(doc.frame.size,s.documents.bounds.size))return;
    for(NSView *widget in doc.subviews){
        if(displaySized(widget.frame.size) && [widget isKindOfClass:NSClassFromString(@"RenderWidgetHostViewCocoa")]){
            widget.frame=doc.bounds;
        }
    }
}
static void expose(CoveSurface *s){
    CGFloat opacity=(s.mode==0 && s.ready && !s.transition)?1:0;
    if(s.viewport.alphaValue!=opacity)s.viewport.alphaValue=opacity;
}
static void layout(CoveSurface *s) {
    NSWindow *w=s.browser;
    if (!w || !s.panel || s.resizing) return;
    s.resizing=YES;
    hideAccessories(w);
    BrowserControls bar;
    readFrame(s.page,0,bar);
    syncControls(s,bar);
    NSRect area=w.contentView.bounds;
    CGFloat inset=s.hidden?0:MIN(s.width,MAX(0,area.size.width-290));
    s.inset=inset;
    NSSize size=area.size;

    if(!NSEqualSizes(size,s.backing.contentView.bounds.size))[s.backing setContentSize:size];
    if(!NSEqualSizes(size,s.backing.contentView.frame.size))[s.backing.contentView setFrameSize:size];
    s.panel.autoresizingMask=NSViewNotSizable;
    NSRect panelFrame=NSMakeRect(0,0,size.width,size.height);
    if(!NSEqualRects(s.panel.frame,panelFrame))s.panel.frame=panelFrame;
    CGFloat trim=documentInset(s,bar);
    s.ready=trim>=0;
    s.trim=s.ready?trim:((w.styleMask & NSWindowStyleMaskFullScreen)?0:87);
    // Keep the compositor within the physical window. The engine's backing
    // layer is capped to that size even when its view is laid out taller.
    CGFloat footer=MAX(7,s.trim-45);
    NSRect right=NSMakeRect(inset,footer,MAX(1,area.size.width-inset-7),MAX(1,area.size.height-45-footer));
    if(!NSEqualRects(s.viewport.frame,right))s.viewport.frame=right;
    NSRect page=NSMakeRect(0,0,right.size.width,right.size.height+s.trim);
    if(!NSEqualRects(s.page.frame,page))s.page.frame=page;
    if(!NSEqualRects(s.documents.frame,page))s.documents.frame=page;
    NSPoint origin=NSMakePoint(0,NSHeight(area)-NSHeight(page));
    if(!NSEqualPoints(s.documents.bounds.origin,origin))[s.documents setBoundsOrigin:origin];
    if(s.ready)fitDocument(s);
    expose(s);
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
        // Keep the raw Chromium frame out of the first presentation while
        // GPUI constructs the window.
        w.contentView.alphaValue=0;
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
    s.viewport.alphaValue=0;
    [s.viewport addSubview:s.page];
    s.page.alphaValue=1;
    CoveDocuments *documents=[[CoveDocuments alloc]initWithFrame:s.page.bounds];
    documents.surface=s;
    s.documents=documents;
    [s.viewport addSubview:s.documents positioned:NSWindowAbove relativeTo:s.page];
    for(NSView *view in [s.page.subviews copy]){
        if([view isKindOfClass:NSClassFromString(@"WebContentsViewCocoa")])[s.documents addSubview:view];
    }
    s.page.autoresizingMask=NSViewNotSizable;

    [s.panel removeFromSuperview];
    [root addSubview:s.panel positioned:NSWindowBelow relativeTo:s.viewport];
    // The GPUI controls redraw on input. Keep their drawable pool separate
    // from Chromium's video, WebGPU and page compositor surfaces.
    if ([s.panel.layer isKindOfClass:CAMetalLayer.class]) {
        CAMetalLayer *controls=(CAMetalLayer *)s.panel.layer;
        controls.maximumDrawableCount=2;
#ifdef COVE_WINDOW_TEST
        fprintf(stderr,"COVE panel buffers=%lu\n",(unsigned long)controls.maximumDrawableCount);
#endif
    }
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
                BOOL damage=take_panel_damage(s.token);
                if(s.input && (!s.browser.keyWindow || (damage && !panel_key(s.token,"",16))))finishInput(s);
                if(s.mode!=mode){
                    s.mode=mode;
#ifdef COVE_WINDOW_TEST
                    static dispatch_once_t fixture;
                    if(mode==1 && s.token==1)dispatch_once(&fixture,^{proof();});
#endif
                    dispatch_async(dispatch_get_main_queue(),^{
                        if(!s.browser || !s.panel)return;
                        expose(s);
                        layout(s);
                        if(s.mode)[s.browser makeFirstResponder:s.panel];
                        else if(s.browser.firstResponder==s.panel)[s.browser makeFirstResponder:s.page];
                        [s.panel.layer setNeedsDisplay];
                    });
                }
                if(damage)[s.panel.layer setNeedsDisplay];
                CFTimeInterval now=CACurrentMediaTime();
                if(s.transition || (s.browser.styleMask & NSWindowStyleMaskFullScreen))hideAccessories(s.browser);
                // Regular navigation arrives over the workspace channel. Keep
                // checking the address between events without enumerating the
                // hidden toolbar and every tab on each pass. Private/local
                // windows have no worker, so retain their full refresh path.
                BOOL check=damage;
                if(now>=s.nextSync){
                    s.nextSync=now+(s.browser.keyWindow?0.20:1.0);
                    // A renderer can change independently of its parent view.
                    if(s.ready && s.browser.visible)fitDocument(s);
                    check=check || s.localRows || !s.ready || s.transition ||
                        now>=s.nextFrameCheck || !addressUnchanged(s) || pinsChanged(s,now);
                }
                if(check && s.browser.visible){
                    BrowserControls bar;
                    bar.includeRows=s.isPrivate || !rendered_tabs(s.token);
                    readFrame(s.page,0,bar);
                    syncControls(s,bar);
                    CGFloat trim=documentInset(s,bar);
                    if((trim>=0)!=s.ready || (trim>=0 && trim!=s.trim)){
                        s.ready=NO;
                        expose(s);
                        dispatch_async(dispatch_get_main_queue(),^{layout(s);});
                    }
                }
                rust::String raw=damage?take_toolbar_action(s.token):rust::String();
                if(!raw.empty()){
                    NSData *data=[NSData dataWithBytes:raw.data() length:raw.size()];
                    NSDictionary *msg=[NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
                    if(msg)dispatch_async(dispatch_get_main_queue(),^{toolbarCommand(s,msg);});
                }
                uint32_t op=take_menu_action(s.token);
                if(op)dispatch_async(dispatch_get_main_queue(),^{menuCommand(s.browser,op);});
            }
        });
    CFRunLoopAddObserver(CFRunLoopGetMain(),observer,kCFRunLoopCommonModes);
    CFRelease(observer);
    NSNotificationCenter *center=NSNotificationCenter.defaultCenter;
    for(NSNotificationName notice in @[NSApplicationWillFinishLaunchingNotification,NSApplicationDidFinishLaunchingNotification]){
        [center addObserverForName:notice object:nil queue:nil usingBlock:^(NSNotification *n){installReceiver();}];
    }
    for(NSNotificationName name in @[NSWindowWillEnterFullScreenNotification,NSWindowWillExitFullScreenNotification,
        NSWindowDidEnterFullScreenNotification,NSWindowDidExitFullScreenNotification]){
        [center addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *n){
            CoveSurface *s=[surfaces objectForKey:n.object];
            if(!s)return;
            s.transition=[n.name isEqual:NSWindowWillEnterFullScreenNotification]||[n.name isEqual:NSWindowWillExitFullScreenNotification];
            hideAccessories(s.browser);
            expose(s);
            dispatch_async(dispatch_get_main_queue(),^{layout(s);});
        }];
    }
    for(NSNotificationName name in @[NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification,
       NSWindowDidResizeNotification,NSWindowDidMoveNotification, NSWindowDidChangeOcclusionStateNotification,
       NSWindowDidEnterFullScreenNotification,NSWindowDidExitFullScreenNotification, NSWindowDidEndSheetNotification]) {
        [center addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *n){
            NSWindow *w=n.object;
            if(![w isKindOfClass:NSClassFromString(@"BrowserNativeWidgetWindow")])return;
            if(![surfaces objectForKey:w] && !creating)w.contentView.alphaValue=0;
            dispatch_async(dispatch_get_main_queue(),^{mount(w);});
        }];
    }
    [center addObserverForName:NSWindowWillCloseNotification object:nil queue:nil usingBlock:^(NSNotification *n){
        CoveSurface *s=[surfaces objectForKey:n.object];
        if(!s)return;
        finishInput(s);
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
            if(s.input.hasMarkedText)[s.input unmarkText];
            finishInput(s);
            if(s.mode!=2&&s.inset>0&&fabs(x-s.inset)<3){drag=s;return nil;}
            if(s.mode!=2 && ((x>76 && x<MAX(85,s.inset-163)) || (x>s.inset-125 && x<s.inset-94) || (s.mode==1 && x>MAX(s.inset,125) && x<s.panel.bounds.size.width-113)) && e.locationInWindow.y>s.panel.bounds.size.height-44){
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
        if(!k)k=@"";
        if(cmd&&!shift&&!opt&&[k isEqualToString:@"k"] && !s.mode){
            panel_key(s.token,"l",1);return nil;
        }
        if(cmd&&!shift&&!opt&&[k isEqualToString:@"s"]){
            s.hidden=!s.hidden;layout(s);return nil;
        }
        if(s.panel.hidden)return e;
        uint32_t mods=(cmd?1:0)|(shift?2:0)|(opt?4:0);
        BOOL editing=panel_key(s.token,"",16);
        if(editing && cmd && s.input.hasMarkedText)[s.input unmarkText];
        if(editing && !cmd){
            const unichar ch=k.length?[k characterAtIndex:0]:0;
            if(s.input.hasMarkedText || !k.length || (ch>=32 && ch!=127 && !(ch>=0xf700 && ch<=0xf8ff))){
                if(interpretInput(s,e))return nil;
            }
            if(s.input.hasMarkedText && ch==27){finishInput(s);return nil;}
        }
        if(cmd&&[k isEqualToString:@"v"]&&editing){
            NSString *value=[NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
            if(value.length)sendText(s,value,32);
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
    @autoreleasepool{[NSWindow setAllowsAutomaticWindowTabbing:NO];observe();}
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,NSEC_PER_SEC),dispatch_get_main_queue(),^{
        for(NSWindow *w in [NSApp.windows copy])mount(w);
    });

    int result=ChromeMain(argc,argv);
    unlink(socket.c_str());rmdir(directory);
    return result;
}
