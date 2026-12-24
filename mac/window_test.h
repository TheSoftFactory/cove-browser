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
static void clickTest(CoveSurface *s,CGFloat x,CGFloat top,NSEventModifierFlags flags=0){
    for(NSNumber *kind in @[@(NSEventTypeLeftMouseDown),@(NSEventTypeLeftMouseUp)]){
        [NSApp sendEvent:[NSEvent mouseEventWithType:(NSEventType)kind.unsignedIntegerValue location:NSMakePoint(x,s.panel.bounds.size.height-top)
            modifierFlags:flags timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:s.browser.windowNumber
            context:nil eventNumber:1 clickCount:1 pressure:1]];
    }
}
// Model AppKit resetting an immersive document after the resize notification.
// The next click must reach the original viewport without another navigation.
static void resetFullScreenDocument(CoveSurface *s){
    if(!getenv("COVE_TEST_FULLSCREEN_RESET"))return;
    for(NSView *v in s.documents.subviews){
        if(v.hidden)continue;
        // Check a full display on the private window and a renderer
        // retaining the outgoing toolbar height on the regular window.
        NSRect stale=s.browser.contentView.bounds;
        if(s.isPrivate)v.frame=stale;
        else stale.size.height-=88;
        for(NSView *widget in v.subviews){
            if([widget isKindOfClass:NSClassFromString(@"RenderWidgetHostViewCocoa")])widget.frame=stale;
        }
        fprintf(stderr,"COVE fullscreen reset private=%d\n",s.isPrivate);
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
static void testKey(CoveSurface *s,NSString *key,unsigned short code,NSEventModifierFlags flags=0){
    [NSApp sendEvent:[NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:flags
        timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:s.browser.windowNumber context:nil
        characters:key charactersIgnoringModifiers:key isARepeat:NO keyCode:code]];
}
static void checkGestures(void){
    for(int tick=1;tick<=40;tick++){
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,tick*500*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
            for(CoveSurface *s in surfaces.objectEnumerator)if(s.token==1){
                switch(tick){
                    case 1:
                        [s.browser makeKeyAndOrderFront:nil];
                        [s.browser setContentSize:NSMakeSize(1100,750)];
                        panel_key(s.token,"l",1);
                        break;
                    case 2:{
                        NSString *value=[NSString stringWithUTF8String:getenv("COVE_TEST_LINK")];
                        sendText(s,[value substringToIndex:value.length-1],32);
                        testKey(s,@"d",2);
                        [s.input setMarkedText:@"かな" selectedRange:NSMakeRange(2,0) replacementRange:NSMakeRange(NSNotFound,0)];
                        break;
                    }
                    case 3:captureWindow(s.browser,3);break;
                    case 4:
                        [s.input insertText:@"👩‍👩‍👦" replacementRange:NSMakeRange(NSNotFound,0)];
                        testKey(s,@"\177",51);
                        testKey(s,@"\r",36);
                        break;
                    case 6:captureWindow(s.browser,6);break;
                    case 7:clickTest(s,s.inset+60,95,NSEventModifierFlagShift);break;
                    case 10:captureWindow(s.browser,10);break;
                    case 11:panel_key(s.token,"\033",0);break;
                    case 14:clickTest(s,s.inset+60,195,NSEventModifierFlagShift|NSEventModifierFlagOption);break;
                    case 17:captureWindow(s.browser,17);break;
                    case 18:{
                        NSAppleEventDescriptor *event=[NSAppleEventDescriptor appleEventWithEventClass:kInternetEventClass
                            eventID:kAEGetURL targetDescriptor:[NSAppleEventDescriptor descriptorWithProcessIdentifier:getpid()]
                            returnID:kAutoGenerateReturnID transactionID:kAnyTransactionID];
                        NSString *link=[[NSString stringWithUTF8String:getenv("COVE_TEST_LINK")]stringByAppendingString:@"-external"];
                        [event setParamDescriptor:[NSAppleEventDescriptor descriptorWithString:link] forKeyword:keyDirectObject];
                        NSError *error=nil;
                        [event sendEventWithOptions:NSAppleEventSendNoReply timeout:2 error:&error];
                        break;
                    }
                    case 20:clickTest(s,s.inset+55,85);break;
                    case 22:panel_key(s.token,",",1);break;
                    case 24:captureWindow(s.browser,24);break;
                    // Allow tracking scripts on the loopback host, confirm,
                    // then remove the exception through the native controls.
                    case 25:clickTest(s,460,247);break;
                    case 26:captureWindow(s.browser,26);break;
                    case 27:clickTest(s,665,404);break;
                    case 30:captureWindow(s.browser,30);break;
                    case 31:clickTest(s,460,247);break;
                    case 33:panel_key(s.token,"\033",0);break;
                    case 34:menuCommand(s.browser,1);break;
                    case 38:captureWindow(s.browser,38);break;
                    case 40:fprintf(stderr,"COVE toolbar editor=done\n");break;
                }
            }
        });
    }
}
// Schedule each step after the previous one. A busy Space transition can
// coalesce absolute deadlines and send the click during the resize itself.
static void proofStep(int delay){
    if(delay<=32){
        const int seconds=1+2*(delay==18 || delay==23 || delay==27 || delay==29)
            +(delay==20 || delay==30);
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,seconds*NSEC_PER_SEC),dispatch_get_main_queue(),^{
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
                    case 26:resetFullScreenDocument(s);break;
                    case 27:
                        captureWindow(s.browser,27);
                        checkFullScreen(s);
                        break;
                    case 28:[s.browser toggleFullScreen:nil];break;
                    case 29:
                        [s.browser setContentSize:NSMakeSize(580,540)];
                        layout(s);
                        break;
                    case 30: {
                        NSSize size=s.viewport.frame.size;
                        fprintf(stderr,"COVE narrow key=%d width=%.0f height=%.0f scale=%.1f screens=%lu\n",
                            s.browser.keyWindow,size.width,size.height,s.browser.backingScaleFactor,
                            (unsigned long)NSScreen.screens.count);
                        clickTest(s,140,175);
                        break;
                    }
                    case 31:
                        clickTest(s,295,22);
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
                        resetFullScreenDocument(s);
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
            proofStep(delay+1);
        });
    }
}
static void proof(void){
    if(getenv("COVE_TEST_GESTURES"))checkGestures();
    else proofStep(1);
}
