@interface BypassController : Controller
@property NSArray<NSButton *> *switches;
@property NSTextView *rules;
@end
@implementation BypassController
- (void)resetRules:(id)sender {
    self.switches[0].state=NSControlStateValueOn;
    self.switches[1].state=NSControlStateValueOff;
    self.switches[2].state=NSControlStateValueOff;
    self.rules.string=@"";
    self.error.stringValue=@"";
}
- (void)configure:(int)flags text:(NSString *)rules error:(NSString *)message {
    [self setup:"" at:0 title:@"代理绕过规则" height:545];
    NSView *v=self.win.contentView;
    NSColor *muted=NSColor.secondaryLabelColor;
    label(v,@"匹配的目标直接连接，不经过上游代理。",NSMakeRect(28,77,408,20),13,NSFontWeightRegular,muted);
    NSArray *choices=@[@"绕过本机回环地址",@"绕过局域网私有地址",@"继承启动环境中的 NO_PROXY 和 no_proxy"];
    NSArray *info=@[@"localhost, 127.0.0.1, ::1",@"10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, fc00::/7",@"合并启动器或 CLI 包装程序收到的环境变量"];
    NSMutableArray *boxes=[NSMutableArray array];
    for(int i=0;i<3;i++){
        NSButton *b=[NSButton checkboxWithTitle:choices[i] target:nil action:nil];
        b.state=(flags & (1<<i)) ? NSControlStateValueOn : NSControlStateValueOff;
        b.frame=NSMakeRect(27,109+32*i,412,25);
        b.toolTip=info[i]; [boxes addObject:b];[v addSubview:b];
    }
    self.switches=boxes;
    label(v,@"自定义规则",NSMakeRect(28,218,125,22),14,NSFontWeightSemibold,NSColor.labelColor);
    label(v,@"每行一条，或用逗号分隔",NSMakeRect(277,221,164,20),12,NSFontWeightRegular,muted);
    NSScrollView *scroll=[[NSScrollView alloc] initWithFrame:NSMakeRect(28,248,408,129)];
    scroll.hasVerticalScroller=YES;scroll.autohidesScrollers=YES;scroll.borderType=NSBezelBorder;
    NSSize size=scroll.contentSize;
    NSTextView *editor=[[NSTextView alloc] initWithFrame:NSMakeRect(0,0,size.width,size.height)];
    editor.minSize=size;editor.maxSize=NSMakeSize(CGFLOAT_MAX,CGFLOAT_MAX);
    editor.verticallyResizable=YES;editor.horizontallyResizable=NO;
    editor.autoresizingMask=NSViewWidthSizable;
    editor.textContainer.widthTracksTextView=YES;
    editor.textContainer.containerSize=NSMakeSize(size.width,CGFLOAT_MAX);
    editor.textContainerInset=NSMakeSize(6,7);
    editor.richText=NO;editor.allowsUndo=YES;editor.automaticDashSubstitutionEnabled=NO;
    editor.automaticQuoteSubstitutionEnabled=NO;editor.automaticTextReplacementEnabled=NO;
    editor.automaticSpellingCorrectionEnabled=NO;
    editor.font=[NSFont monospacedSystemFontOfSize:13 weight:NSFontWeightRegular];
    editor.string=rules;scroll.documentView=editor;[v addSubview:scroll];self.rules=editor;
    label(v,@"示例   *.example.com    10.0.0.0/8    git.local:8443",NSMakeRect(28,388,410,20),12,NSFontWeightRegular,muted);
    label(v,@"保存后新隧道立即生效。重启客户端可刷新其环境变量。",NSMakeRect(28,414,410,21),12,NSFontWeightRegular,muted);
    self.error=label(v,message,NSMakeRect(28,439,415,23),12,NSFontWeightRegular,NSColor.systemRedColor);
    NSButton *reset=[NSButton buttonWithTitle:@"恢复默认" target:self action:@selector(resetRules:)];
    reset.frame=NSMakeRect(22,474,90,39);reset.bordered=NO;reset.contentTintColor=NSColor.controlAccentColor;[v addSubview:reset];
    NSButton *cancel=[NSButton buttonWithTitle:@"取消" target:self action:@selector(done:)];
    cancel.frame=NSMakeRect(188,474,80,39);cancel.keyEquivalent=@"\033";cancel.bordered=NO;cancel.tag=4;[v addSubview:cancel];
    Tile *save=[self primary:@"保存" y:470];save.frame=NSMakeRect(279,470,159,46);save.keyEquivalent=@"s";save.keyEquivalentModifierMask=NSEventModifierFlagCommand;
    self.win.initialFirstResponder=editor;
}
@end

char *editBypass(unsigned char *flags,const char *custom,const char *error){
    @autoreleasepool{
        BypassController *ctrl=[BypassController new];
        [ctrl configure:*flags text:@(custom) error:@(error)];
        if([ctrl show]!=0)return NULL;
        *flags=0;
        for(int i=0;i<3;i++)if(ctrl.switches[i].state==NSControlStateValueOn)*flags|=(1<<i);
        return strdup(ctrl.rules.string.UTF8String);
    }
}
