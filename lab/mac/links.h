// Launch Services may deliver a web URL before GPUI's first browser window.
// The receiver never sets the user's preferred browser or accepts custom schemes.
@interface CoveLinkReceiver : NSObject
@end
@implementation CoveLinkReceiver
- (void)receive:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    NSString *address=[event paramDescriptorForKeyword:keyDirectObject].stringValue;
    if(!address.length || address.length>32768)return;
    if([address rangeOfString:@"\0"].location!=NSNotFound)return;
    pid_t pid=[event attributeDescriptorForKeyword:keySenderPIDAttr].int32Value;
    NSString *sender=pid>0?[NSRunningApplication runningApplicationWithProcessIdentifier:pid].localizedName:nil;
    incoming_link(address.UTF8String,(sender?:@"").UTF8String);
}
@end
static void installReceiver(void){
    static CoveLinkReceiver *receiver=[CoveLinkReceiver new];
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:receiver
        andSelector:@selector(receive:reply:) forEventClass:kInternetEventClass andEventID:kAEGetURL];
}
