// Only built by the disposable window fixture. Capture our own test process only.
#import <ScreenCaptureKit/ScreenCaptureKit.h>
static void captureWindow(NSWindow *window,int second){
 if (!getenv("COVE_TEST_ART"))return;
 if (@available(macOS 14.4,*)){
    const NSInteger ident=window.windowNumber;
    [SCShareableContent getCurrentProcessShareableContentWithCompletionHandler:^(SCShareableContent *shareable,NSError *err){
        for(SCWindow *test in shareable.windows){
            if(test.windowID!=ident)continue;
            SCContentFilter *filter=[[SCContentFilter alloc]initWithDesktopIndependentWindow:test];
            SCStreamConfiguration *config=[SCStreamConfiguration new];
            config.width=round(test.frame.size.width);config.height=round(test.frame.size.height);
            config.ignoreShadowsSingleWindow=YES;config.ignoreGlobalClipSingleWindow=YES;config.showsCursor=NO;
            [SCScreenshotManager captureImageWithFilter:filter configuration:config completionHandler:^(CGImageRef img,NSError *error){
                if(!img){fprintf(stderr,"COVE own render error %ld\n",(long)error.code);return;}
                NSString *path=[NSString stringWithFormat:@"%s/app%d.png",getenv("COVE_TEST_ART"),second];
                NSBitmapImageRep *bitmap=[[NSBitmapImageRep alloc]initWithCGImage:img];
                [[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}]writeToFile:path atomically:YES];
            }];
        }
    }];
 }
}
static void clickTest(CoveSurface *s,CGFloat x,CGFloat top){
    for(NSNumber *kind in @[@(NSEventTypeLeftMouseDown),@(NSEventTypeLeftMouseUp)]){
        [NSApp sendEvent:[NSEvent mouseEventWithType:(NSEventType)kind.unsignedIntegerValue location:NSMakePoint(x,s.panel.bounds.size.height-top)
            modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:s.browser.windowNumber
            context:nil eventNumber:1 clickCount:1 pressure:1]];
    }
}
static void checkFullScreen(CoveSurface *s){
    BOOL hidden=YES;
    for(NSTitlebarAccessoryViewController *c in s.browser.titlebarAccessoryViewControllers){
        if([c.view isKindOfClass:NSClassFromString(@"ImmersiveModeView")] ||
           [c.view isKindOfClass:NSClassFromString(@"TabTitlebarView")])hidden &= c.view.hidden;
    }
    BOOL full=(s.browser.styleMask & NSWindowStyleMaskFullScreen)!=0;
    NSSize size=s.viewport.frame.size;
    fprintf(stderr,"COVE full=%d private=%d stripHidden=%d visible=%d width=%.0f height=%.0f sidebar=%.0f\n",
        full,s.isPrivate,hidden,s.viewport.alphaValue==1,size.width,size.height,s.inset);
    clickTest(s,s.inset+150,45+size.height-23);
}
static void proof(void){
    for(int delay=1;delay<=32;delay++){
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,delay*NSEC_PER_SEC),dispatch_get_main_queue(),^{
            for(CoveSurface *s in surfaces.objectEnumerator){
                if(!s.browser.visible || !s.panel)continue;
                if(s.token==1){
                    if(s.mode==1 && delay>=7)continue;
                    switch(delay){
                    case 8:
                        fprintf(stderr,"COVE chrome %.0f visible=%d\n",s.trim,s.viewport.alphaValue!=0);
                        // The navigation to /after is complete. Measure both
                        // locations on the same, stationary document.
                        clickTest(s,390,175);
                        clickTest(s,390,700);
                        break;
                    case 14:
                        [s.browser makeKeyAndOrderFront:nil];
                        captureWindow(s.browser,14);
                        clickTest(s,943,22);
                        break;
                    case 23:
                        [s.browser makeKeyAndOrderFront:nil];
                        menuCommand(s.browser,11);
                        break;
                    case 24:
                        captureWindow(s.browser,24);
                        [s.browser toggleFullScreen:nil];
                        break;
                    case 27:
                        captureWindow(s.browser,27);
                        checkFullScreen(s);
                        break;
                    case 28:[s.browser toggleFullScreen:nil];break;
                    case 31:
                        clickTest(s,390,22);
                        break;
                    case 32:
                        fprintf(stderr,"COVE toolbar editor=%d\n",panel_key(s.token,"",16));
                        panel_key(s.token,"\033",0);
                        break;
                    }
                }else if(s.token==3){
                    switch(delay){
                    case 13:case 15:{
                        [s.browser makeKeyAndOrderFront:nil];
                        panel_key(s.token,delay==13?"l":"t",1);
                        std::string link=std::string(getenv("COVE_TEST_LINK"))+(delay==13?"-private":"-private-tab");
                        panel_key(s.token,link.c_str(),32);
                        panel_key(s.token,"\r",0);
                        break;
                    }
                    case 16:
                        captureWindow(s.browser,16);
                        [s.browser makeKeyAndOrderFront:nil];
                        [s.browser toggleFullScreen:nil];
                        break;
                    case 18:clickTest(s,80,229);break;
                    case 19:
                        captureWindow(s.browser,19);
                        fprintf(stderr,"COVE privateRows=%lu switched=%d\n",
                            (unsigned long)[s.lastControls[@"tabs"]count],[s.lastControls[@"url"]hasSuffix:@"/typed-private"]);
                        break;
                    case 20:checkFullScreen(s);break;
                    case 21:[s.browser toggleFullScreen:nil];break;
                    }
                }
                if(delay==1){[s.browser setContentSize:NSMakeSize(1240,800)];layout(s);}
                if(s.token==1 && getenv("COVE_TEST_ART") && (delay==2||delay==5||delay==3)){
                    NSString *path=[NSString stringWithFormat:@"%s/%d.png",getenv("COVE_TEST_ART"),delay];
                    bool ok=render_fixture(s.token,path.UTF8String);
                    fprintf(stderr,"COVE render=%d mode=%u width=%.0f height=%.0f\n",ok,s.mode,s.panel.frame.size.width,s.panel.frame.size.height);
                }
                fprintf(stderr,"COVE window=%u second=%d key=%d linked=%d tabs=%lu panel=%.0f page=%.0f frame=%.0f\n",
                    s.token,delay,s.browser.keyWindow,s.panel.window==s.browser,(unsigned long)rendered_tabs(s.token),
                    s.inset,s.page.frame.size.width,s.browser.frame.size.width);
                if(s.token==1 && delay==12 && s.mode==0){
                    [s.browser makeKeyAndOrderFront:nil];
                    for(NSNumber *y in @[@444,@410,@312,@212,@211]){
                        NSEventType kind=y.intValue==444?NSEventTypeLeftMouseDown:(y.intValue==211?NSEventTypeLeftMouseUp:NSEventTypeLeftMouseDragged);
                        NSPoint pt=NSMakePoint(76,s.panel.bounds.size.height-y.intValue);
                        [NSApp sendEvent:[NSEvent mouseEventWithType:kind location:pt modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:s.browser.windowNumber context:nil eventNumber:4 clickCount:1 pressure:1]];
                    }
                }
                if(delay==5 && s.token==1 && getenv("COVE_TEST_LINK")){
                    bool editing=panel_key(s.token,"",16);
                    fprintf(stderr,"COVE command edit=%d\n",editing);
                    if(editing){
                        panel_key(s.token,getenv("COVE_TEST_LINK"),32);
                        panel_key(s.token,"\r",0);
                    }
                }
                if(delay==3 && s.token==1){
                    panel_key(s.token,"\033",0);
                    [s.browser setContentSize:NSMakeSize(1100,750)];
                }
                if(s.token==1 && delay==2)clickTest(s,60,s.panel.bounds.size.height-25);
                if(s.token==1 && delay==4)clickTest(s,60,68);
            }
        });
    }
}
