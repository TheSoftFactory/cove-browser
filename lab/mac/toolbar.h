// Only walk the browser's own frame. Documents, web areas, popovers, sheets,
// and extension UI are not sources of chrome commands or address text.
struct BrowserControls {
    __strong id toolbar=nil, address=nil, site=nil, extensions=nil, tabs=nil, appMenu=nil, pinGroup=nil;
    __strong NSMutableArray *actions=[NSMutableArray array], *rows=[NSMutableArray array];
    bool incognito=false,includeRows=true;
    int remaining=150;
};
static NSString *caption(id element){
    NSString *text=[element accessibilityLabel];
    return [text isKindOfClass:NSString.class]?text:@"";
}
static void readToolbar(id toolbar, BrowserControls &bar) {
    bar.toolbar=toolbar;
    for(id item in [toolbar accessibilityChildren]){
        NSString *role=[item accessibilityRole];
        if([role isEqual:NSAccessibilityButtonRole] && [caption(item) isEqual:@"Incognito"])bar.incognito=true;
        if([role isEqual:NSAccessibilityPopUpButtonRole])bar.appMenu=item;
        if(![role isEqual:NSAccessibilityGroupRole])continue;
        NSMutableArray *buttons=[NSMutableArray array];
        id site=nil,field=nil;
        for(id child in [item accessibilityChildren]){
            NSString *kind=[child accessibilityRole];
            if([kind isEqual:NSAccessibilityTextFieldRole])field=child;
            if([kind isEqual:NSAccessibilityPopUpButtonRole]||[kind isEqual:NSAccessibilityButtonRole]){
                [buttons addObject:child];
                if(!field)site=child;
            }
        }
        if(field){
            bar.address=field;
            bar.site=site;
        }else if(bar.address && !bar.extensions && buttons.count &&
                 [[buttons.lastObject accessibilityRole] isEqual:NSAccessibilityPopUpButtonRole]){
            // Chromium places its extensions menu after user-pinned actions.
            bar.pinGroup=item;
            bar.extensions=buttons.lastObject;
            [buttons removeLastObject];
            [bar.actions addObjectsFromArray:buttons];
        }
    }
}
static void readFrame(id item,int depth,BrowserControls &bar) {
    if(depth>10 || --bar.remaining<0 || ![item respondsToSelector:@selector(accessibilityRole)])return;
    NSString *role=[item accessibilityRole];
    if([role isEqual:NSAccessibilityTabGroupRole]){
        if(bar.tabs)return;
        bar.tabs=item;
        if(!bar.includeRows)return;
        for(id child in [item accessibilityChildren]){
            if([[child accessibilityRole]isEqual:NSAccessibilityRadioButtonRole])[bar.rows addObject:child];
            if(bar.rows.count>=1000)break;
        }
        return;
    }
    if([role isEqual:NSAccessibilityToolbarRole]){
        if(!bar.toolbar)readToolbar(item,bar);
        return;
    }
    if(depth && ![role isEqual:NSAccessibilityGroupRole])return;
    if([item respondsToSelector:@selector(accessibilityChildren)]){
        for(id child in [item accessibilityChildren]){
            readFrame(child,depth+1,bar);
            if(bar.tabs && bar.toolbar)break;
        }
    }
}
static bool addressUnchanged(CoveSurface *s) {
    id current=[s.addressField accessibilityValue];
    return [current isKindOfClass:NSString.class] && [current isEqual:s.lastControls[@"url"]];
}
// Check just the extension group on quiet regular windows. Its final popup
// button opens the menu and isn't a pinned action. Re-scan on ambiguity.
static bool pinsChanged(CoveSurface *s,CFTimeInterval now) {
    if(now<s.nextPinsCheck)return false;
    s.nextPinsCheck=now+(s.browser.keyWindow?3.0:6.0);
    id group=s.pinGroup;
    if(!group)return [s.lastControls[@"extensions"] boolValue];
    NSArray *previous=s.lastControls[@"actions"];
    NSUInteger index=0;
    BOOL foundMenu=NO;
    for(id child in [group accessibilityChildren]){
        NSString *role=[child accessibilityRole];
        BOOL menu=[role isEqual:NSAccessibilityPopUpButtonRole];
        if(!menu && ![role isEqual:NSAccessibilityButtonRole])continue;
        if(foundMenu)return true;
        if(index==previous.count){
            if(!menu)return true;
            foundMenu=YES;
            continue;
        }
        if(![previous[index++] isEqual:caption(child)])return true;
    }
    return !foundMenu;
}
static void syncControls(CoveSurface *s,const BrowserControls &bar) {
    s.isPrivate|=bar.incognito;
    s.localRows=s.isPrivate || (bar.includeRows && !rendered_tabs(s.token));
    s.addressField=bar.address;
    s.pinGroup=bar.pinGroup;
    CFTimeInterval now=CACurrentMediaTime();
    s.nextPinsCheck=now+(s.browser.keyWindow?3.0:6.0);
    s.nextFrameCheck=now+30.0;
    NSMutableArray *actions=[NSMutableArray array],*tabs=[NSMutableArray array];
    for(id button in bar.actions){
        NSString *title=caption(button);
        if(title.length>1024||actions.count>=100)break;
        [actions addObject:title];
    }
    // Private rows are ephemeral values held by this window only. They never
    // traverse the workspace connection, extension or session serializer.
    if(s.localRows){
        for(id row in bar.rows){
            NSString *title=caption(row);
            [tabs addObject:@{@"title":title.length<=1024?title:@"Tab",
                @"active":@([[row accessibilityValue] boolValue])}];
        }
    }
    id value=[bar.address accessibilityValue];
    NSString *url=[value isKindOfClass:NSString.class] && [value length]<=32768 ? value:@"";
    NSDictionary *result=@{@"url":url,@"tabs":tabs,@"private":@(s.isPrivate),
        @"site":@(bar.site!=nil),@"extensions":@(bar.extensions!=nil),@"actions":actions,@"menu":@(bar.appMenu!=nil)};
    if([s.lastControls isEqual:result])return;
    s.lastControls=result;
    NSData *data=[NSJSONSerialization dataWithJSONObject:result options:0 error:nil];
    if(data)toolbar_state(s.token,rust::Str((const char*)data.bytes,data.length));
}
static void menuCommand(NSWindow *,uint32_t);
static void toolbarCommand(CoveSurface *s,NSDictionary *m) {
    NSWindow *w=s.browser;
    if(!w.keyWindow || w.attachedSheet || !s.panel)return;
    BrowserControls bar;
    readFrame(s.page,0,bar);
    NSString *op=m[@"action"];
    NSUInteger i=[m[@"index"] unsignedIntegerValue];
    id target=nil;
    if([op isEqual:@"site"])target=bar.site;
    if([op isEqual:@"extensions"])target=bar.extensions;
    if([op isEqual:@"menu"])target=bar.appMenu;
    if([op isEqual:@"pinned"] && i<bar.actions.count)target=bar.actions[i];
    if([op isEqual:@"activate"] && i<bar.rows.count)target=bar.rows[i];
    if(target && (!m[@"label"]||[caption(target)isEqual:m[@"label"]])){
        [target accessibilityPerformPress];
    }else if([op isEqual:@"visit"]){
        // Only a locally submitted GPUI form can supply this normalized URL.
        // Never paste it through the system clipboard or send it to the desk.
        NSString *url=m[@"url"];
        if(![url hasPrefix:@"https://"] && ![url hasPrefix:@"http://"])return;
        if([m[@"new"]boolValue]){
            menuCommand(w,1);
            if(!w.keyWindow)return;
        }
        menuCommand(w,2);
        BrowserControls current;
        readFrame(s.page,0,current);
        if(!current.address || !w.keyWindow)return;
        [current.address setAccessibilityValue:url];
        if(![[current.address accessibilityValue]isEqual:url])return;
        NSEvent *enter=[NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:0
            timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:w.windowNumber context:nil
            characters:@"\r" charactersIgnoringModifiers:@"\r" isARepeat:NO keyCode:36];
        [w sendEvent:enter];
    }
    s.nextSync=0;
}
