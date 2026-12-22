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
static void proof(void){
    for(int delay=1;delay<=16;delay++){
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,delay*NSEC_PER_SEC),dispatch_get_main_queue(),^{
            for(CoveSurface *s in surfaces.objectEnumerator){
                if(!s.browser.visible)continue;
                if(!s.panel)continue;
                if(s.token==1 && delay==7)captureWindow(s.browser,delay);
                if(s.token==1 && delay==8)fprintf(stderr,"COVE chrome %.0f visible=%d\n",s.trim,!s.viewport.hidden);
                if(delay==1){[s.browser setContentSize:NSMakeSize(1240,800)];layout(s);}
                if(s.token==1 && getenv("COVE_TEST_ART") && (delay==2||delay==5||delay==3)){
                    NSString *path=[NSString stringWithFormat:@"%s/%d.png",getenv("COVE_TEST_ART"),delay];
                    bool ok=render_fixture(s.token,path.UTF8String);
                    fprintf(stderr,"COVE render=%d mode=%u width=%.0f height=%.0f\n",ok,s.mode,s.panel.frame.size.width,s.panel.frame.size.height);
                }
                fprintf(stderr,"COVE window=%u second=%d key=%d linked=%d tabs=%lu panel=%.0f page=%.0f frame=%.0f\n",
                    s.token,delay,s.browser.keyWindow,s.panel.window==s.browser,(unsigned long)rendered_tabs(s.token),
                    s.inset,s.page.frame.size.width,s.browser.frame.size.width);
                if(s.token==1 && delay==15){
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
                if((delay==2||delay==4||delay==7)&&s.token==1){
                    NSPoint pt=delay==7?NSMakePoint(s.inset+140,s.browser.frame.size.height-175):[s.panel convertPoint:NSMakePoint(60,delay==2?25:s.panel.bounds.size.height-68) toView:nil];
                    fprintf(stderr,"COVE point=%.0fx%.0f size=%.0fx%.0f hit=%s\n",pt.x,pt.y,s.backing.contentView.frame.size.width,s.backing.contentView.frame.size.height,NSStringFromClass([[s.browser.contentView hitTest:pt] class]).UTF8String);
                    for(NSNumber *kind in @[@(NSEventTypeLeftMouseDown),@(NSEventTypeLeftMouseUp)]){
                        [NSApp sendEvent:[NSEvent mouseEventWithType:(NSEventType)kind.unsignedIntegerValue location:pt
                            modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:s.browser.windowNumber
                            context:nil eventNumber:1 clickCount:1 pressure:1]];
                    }
                }
            }
        });
    }
}
