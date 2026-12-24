// A per-window input context for the GPUI field only. The OS gets just the
// pending composition. Committed text, selections and undo live in Rust.
@interface CoveInput : NSResponder <NSTextInputClient>
@property(nonatomic,weak) CoveSurface *surface;
@property(nonatomic,strong) NSTextInputContext *context;
@property(nonatomic,copy) NSString *marked;
@property(nonatomic) NSRange selection;
@property(nonatomic) BOOL received;
@end

static void sendText(CoveSurface *s,NSString *text,uint32_t flag) {
    if(!s || text.length>48000)return;
    NSData *data=[text dataUsingEncoding:NSUTF8StringEncoding];
    if(!data)return;
    panel_key(s.token,rust::Str(data.length?(const char*)data.bytes:"",data.length),flag);
}

@implementation CoveInput
- (void)insertText:(id)value replacementRange:(NSRange)range {
    self.received=YES;
    NSString *text=[value isKindOfClass:NSAttributedString.class]?[value string]:value;
    self.marked=nil;
    self.selection=NSMakeRange(0,0);
    if(!self.surface || !panel_key(self.surface.token,"",16))return;
    sendText(self.surface,@"",64);
    if(text.length)sendText(self.surface,text,32);
}
- (void)setMarkedText:(id)value selectedRange:(NSRange)selection replacementRange:(NSRange)range {
    self.received=YES;
    NSString *text=[value isKindOfClass:NSAttributedString.class]?[value string]:value;
    if(!self.surface || !panel_key(self.surface.token,"",16))return;
    self.marked=text.length<=1024?text:@"";
    self.selection=NSIntersectionRange(selection,NSMakeRange(0,self.marked.length));
    sendText(self.surface,self.marked,64);
    [self.context invalidateCharacterCoordinates];
}
- (void)unmarkText {
    if(self.marked.length)[self insertText:self.marked replacementRange:NSMakeRange(NSNotFound,0)];
}
- (BOOL)hasMarkedText {return self.marked.length!=0;}
- (NSRange)markedRange {return NSMakeRange(self.hasMarkedText?0:NSNotFound,self.marked.length);}
- (NSRange)selectedRange {return self.selection;}
- (NSArray *)validAttributesForMarkedText {return @[];}
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)range actualRange:(NSRangePointer)actual {
    if(range.location>=self.marked.length)return nil;
    NSRange match=NSIntersectionRange(range,self.markedRange);
    if(actual)*actual=match;
    return [[NSAttributedString alloc]initWithString:[self.marked substringWithRange:match]];
}
- (NSRect)firstRectForCharacterRange:(NSRange)range actualRange:(NSRangePointer)actual {
    if(actual)*actual=range;
    CoveSurface *s=self.surface;
    uint64_t caret=panel_caret(s.token);
    return [s.browser convertRectToScreen:NSMakeRect(caret>>32,NSHeight(s.panel.bounds)-(caret&0xffffffff),1,20)];
}
- (NSUInteger)characterIndexForPoint:(NSPoint)p {return NSNotFound;}
- (void)doCommandBySelector:(SEL)selector {
    // Unhandled editing commands take the normal GPUI shortcut path below.
}
@end

static void finishInput(CoveSurface *s) {
    if(!s.input)return;
    CoveInput *client=s.input;
    s.input=nil;
    client.surface=nil;
    client.marked=nil;
    [client.context discardMarkedText];
    [client.context deactivate];
    client.context=nil;
    if(panel_key(s.token,"",16))sendText(s,@"",64);
}

static bool interpretInput(CoveSurface *s,NSEvent *event) {
    if(!s.input){
        CoveInput *client=[CoveInput new];
        client.surface=s;
        client.context=[[NSTextInputContext alloc]initWithClient:client];
        s.input=client;
        [client.context activate];
    }
    CoveInput *client=s.input;
    client.received=NO;
    BOOL handled=[client.context handleEvent:event];
    return client.received || (handled && client.hasMarkedText);
}
