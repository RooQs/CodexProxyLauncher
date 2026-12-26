#import <Cocoa/Cocoa.h>

static NSAlert *panel(NSString *title, NSString *detail) {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    if (!NSApp.mainMenu) {
        NSMenu *main = [NSMenu new];
        NSMenu *edit = [[NSMenu alloc] initWithTitle:@"编辑"];
        NSMenuItem *item = [main addItemWithTitle:@"编辑" action:nil keyEquivalent:@""];
        item.submenu = edit;
        [edit addItemWithTitle:@"剪切" action:@selector(cut:) keyEquivalent:@"x"];
        [edit addItemWithTitle:@"复制" action:@selector(copy:) keyEquivalent:@"c"];
        [edit addItemWithTitle:@"粘贴" action:@selector(paste:) keyEquivalent:@"v"];
        [edit addItemWithTitle:@"全选" action:@selector(selectAll:) keyEquivalent:@"a"];
        NSApp.mainMenu = main;
    }
    [NSApp activateIgnoringOtherApps:YES];
    NSAlert *a = [NSAlert new];
    a.messageText = title;
    a.informativeText = detail;
    return a;
}
static void cancelButton(NSAlert *a) {
    [a addButtonWithTitle:@"取消"].keyEquivalent = @"\033";
}
int running(void) {
    @autoreleasepool {
        return [NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.openai.codex"].count > 0;
    }
}
void notice(const char *message) {
    @autoreleasepool {
        NSAlert *a = panel(@"CodexProxyLauncher", @(message));
        [a addButtonWithTitle:@"好"];
        [a runModal];
    }
}
int confirm(const char *name) {
    @autoreleasepool {
        NSAlert *a = panel(@"从列表中删除这个代理？", @(name));
        [a addButtonWithTitle:@"删除"].hasDestructiveAction = YES;
        cancelButton(a);
        return [a runModal] == NSAlertFirstButtonReturn;
    }
}
#import <QuartzCore/QuartzCore.h>
void releaseEntry(char *s) { free(s); }
static NSColor *blue(void){return [NSColor colorWithSRGBRed:.12 green:.39 blue:.92 alpha:1];}
static NSTextField *label(NSView *parent,NSString *s,NSRect r,CGFloat size,CGFloat weight,NSColor *color){
    NSTextField *v=[NSTextField labelWithString:s];
    v.frame=r; v.font=[NSFont systemFontOfSize:size weight:weight]; v.textColor=color;
    v.lineBreakMode=NSLineBreakByTruncatingTail;
    [parent addSubview:v];
    return v;
}
@interface Tile : NSButton
@property BOOL primary;

@property BOOL pressed;
@end
@implementation Tile
- (void)highlight:(BOOL)lit { self.pressed=lit; self.needsDisplay=YES; }
- (void)drawRect:(NSRect)rect {
    NSBezierPath *p=[NSBezierPath bezierPathWithRoundedRect:NSInsetRect(self.bounds,1,1) xRadius:12 yRadius:12];
    NSColor *ink=blue();
    if(self.primary){
        [[ink colorWithAlphaComponent:!self.enabled?.35:(self.pressed?.78:1)] setFill]; [p fill];
        NSDictionary *attrs=@{NSFontAttributeName:[NSFont systemFontOfSize:15 weight:NSFontWeightSemibold],NSForegroundColorAttributeName:NSColor.whiteColor};
        NSSize size=[self.title sizeWithAttributes:attrs];
        [self.title drawAtPoint:NSMakePoint((self.bounds.size.width-size.width)/2,(self.bounds.size.height-size.height)/2) withAttributes:attrs];
    }
}
@end
@interface View : NSView @end
@implementation View
- (BOOL)isFlipped{return YES;}
- (void)drawRect:(NSRect)rect {
    [NSColor.windowBackgroundColor setFill]; NSRectFill(rect);
}
@end
@interface Controller : NSObject <NSWindowDelegate>
@property NSWindow *win;
@property NSArray *items;
@property NSInteger index;
@property NSPopUpButton *picker,*scheme;
@property NSTextField *name,*host,*port,*error,*user,*detail;
@property NSSecureTextField *password;
@property NSButton *removeButton;

@property NSString *answer;
@end
@implementation Controller
- (void)windowWillClose:(NSNotification *)n { [NSApp abortModal]; }
- (void)done:(NSButton *)b { [NSApp stopModalWithCode:b.tag]; }
- (void)setup:(const char *)rows at:(int)index title:(NSString *)title height:(CGFloat)h {
    (void)panel(title,@"");
    self.items=*rows?[@(rows) componentsSeparatedByString:@"\n"]:@[];
    self.index=index;
    self.win=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,464,h) styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskFullSizeContentView backing:NSBackingStoreBuffered defer:NO];
    self.win.releasedWhenClosed=NO; self.win.delegate=self;
    self.win.title=title;self.win.titleVisibility=NSWindowTitleHidden;self.win.titlebarAppearsTransparent=YES;
    self.win.movableByWindowBackground=YES;
    self.win.contentView=[[View alloc] initWithFrame:NSMakeRect(0,0,464,h)];
    [self.win center];
    label(self.win.contentView,title,NSMakeRect(28,41,340,34),23,NSFontWeightBold,NSColor.labelColor);
}
- (Tile *)primary:(NSString *)title y:(CGFloat)y{
    Tile *b=[[Tile alloc] initWithFrame:NSMakeRect(26,y,412,48)];
    b.primary=YES;b.title=title;b.bordered=NO;b.target=self;b.action=@selector(done:);b.tag=0;
    b.keyEquivalent=@"\r";
    [self.win.contentView addSubview:b];return b;
}
- (NSTextField *)field:(NSString *)placeholder x:(CGFloat)x y:(CGFloat)y width:(CGFloat)width {
    NSTextField *f=[[NSTextField alloc] initWithFrame:NSMakeRect(x,y,width,32)];
    f.placeholderString=placeholder;f.font=[NSFont systemFontOfSize:15];f.bezelStyle=NSTextFieldRoundedBezel;
    f.controlSize=NSControlSizeLarge;[self.win.contentView addSubview:f];return f;
}
- (void)fill:(NSArray *)parts {
    self.name.stringValue=parts[0]; [self.scheme selectItemWithTitle:[parts[1] uppercaseString]];
    self.host.stringValue=parts[2];self.port.stringValue=parts[3];
    self.user.stringValue=parts.count>4?parts[4]:@"";
    self.password.stringValue=@"";
    self.password.placeholderString=self.user.stringValue.length && self.index<self.items.count?@"留空保留原密码":@"可选";
}
- (void)pick:(id)sender {
    self.index=self.picker.indexOfSelectedItem;
    self.removeButton.hidden=self.index>=self.items.count;
    [(NSButton *)[self.win.contentView viewWithTag:777] setEnabled:!self.removeButton.hidden];
    self.error.stringValue=@"";
    if(self.removeButton.hidden){[self fill:@[@"",@"HTTP",@"",@""]];}
    else {
        NSArray *a=[self.items[self.index] componentsSeparatedByString:@"\t"];
        NSArray *u=[a[1] componentsSeparatedByString:@"://"];
        NSString *s=u.lastObject;
        NSUInteger pos=[s rangeOfString:@":" options:NSBackwardsSearch].location;
        [self fill:@[a[0],u[0],[s substringToIndex:pos],[s substringFromIndex:pos+1],a[2]]];
    }
    [self.win makeFirstResponder:self.name];
}
- (void)save:(id)sender {
    for(NSTextField *f in @[self.name,self.host,self.port,self.user]){
        if([f.stringValue rangeOfCharacterFromSet:NSCharacterSet.controlCharacterSet].location!=NSNotFound){
            self.error.stringValue=@"请输入单行文本，不能包含制表符。";return;
        }
    }
    self.answer=[@[self.name.stringValue,self.scheme.titleOfSelectedItem.lowercaseString,self.host.stringValue,self.port.stringValue,self.user.stringValue,self.password.stringValue] componentsJoinedByString:@"\t"];
    [NSApp stopModalWithCode:0];
}
- (void)duplicateProxy:(id)sender {
    if(self.index>=self.items.count)return;
    NSString *name=self.name.stringValue,*scheme=self.scheme.titleOfSelectedItem,*addr=self.host.stringValue,*port=self.port.stringValue,*account=self.user.stringValue;
    [self addProxy:nil];
    [self fill:@[[name stringByAppendingString:@" 副本"],scheme,addr,port,account]];
}
- (void)addProxy:(id)sender {
    [self.picker selectItemAtIndex:self.items.count];
    [self pick:nil];
}
- (void)edit:(NSString *)draft error:(NSString *)message {
    NSView *v=self.win.contentView;
    NSButton *add=[NSButton buttonWithImage:[NSImage imageWithSystemSymbolName:@"plus" accessibilityDescription:@"新增代理"] target:self action:@selector(addProxy:)];
    add.frame=NSMakeRect(397,86,42,36);add.toolTip=@"新增代理";add.bezelStyle=NSBezelStyleRounded;
    [v addSubview:add];
    NSButton *dup=[NSButton buttonWithImage:[NSImage imageWithSystemSymbolName:@"plus.square.on.square" accessibilityDescription:@"复制代理"] target:self action:@selector(duplicateProxy:)];
    dup.frame=NSMakeRect(350,86,42,36);dup.toolTip=@"复制为新代理（不复制密码）";dup.bezelStyle=NSBezelStyleRounded;
    [v addSubview:dup];dup.tag=777;
    self.picker=[[NSPopUpButton alloc] initWithFrame:NSMakeRect(24,86,320,36) pullsDown:NO];
    self.picker.controlSize=NSControlSizeLarge;
    for(NSString *line in self.items){
        NSArray *a=[line componentsSeparatedByString:@"\t"];
        [self.picker.menu addItemWithTitle:[a[0] length]?a[0]:a[1] action:nil keyEquivalent:@""];
    }
    [self.picker.menu addItemWithTitle:@"＋  新增代理" action:nil keyEquivalent:@""];
    [self.picker selectItemAtIndex:self.index];self.picker.target=self;self.picker.action=@selector(pick:);[v addSubview:self.picker];
    self.removeButton=[NSButton buttonWithTitle:@"删除" target:self action:@selector(done:)];
    self.removeButton.tag=3;self.removeButton.bordered=NO;self.removeButton.contentTintColor=NSColor.systemRedColor;
    self.removeButton.frame=NSMakeRect(388,44,52,30);[v addSubview:self.removeButton];
    label(v,@"代理名称",NSMakeRect(28,145,200,21),13,NSFontWeightMedium,NSColor.secondaryLabelColor);
    label(v,@"协议",NSMakeRect(292,145,142,21),13,NSFontWeightMedium,NSColor.secondaryLabelColor);
    self.name=[self field:@"例如，办公室" x:27 y:170 width:249];
    self.scheme=[[NSPopUpButton alloc] initWithFrame:NSMakeRect(288,168,152,36) pullsDown:NO];
    [self.scheme addItemsWithTitles:@[@"HTTP",@"HTTPS",@"SOCKS5"]];self.scheme.controlSize=NSControlSizeLarge;[v addSubview:self.scheme];
    label(v,@"服务器地址",NSMakeRect(28,224,230,21),13,NSFontWeightMedium,NSColor.secondaryLabelColor);
    label(v,@"端口",NSMakeRect(332,224,95,21),13,NSFontWeightMedium,NSColor.secondaryLabelColor);
    self.host=[self field:@"IP 或域名" x:27 y:249 width:288];
    self.port=[self field:@"8080" x:331 y:249 width:106];
    label(v,@"账号",NSMakeRect(28,304,190,21),13,NSFontWeightMedium,NSColor.secondaryLabelColor);
    label(v,@"密码",NSMakeRect(240,304,190,21),13,NSFontWeightMedium,NSColor.secondaryLabelColor);
    self.user=[self field:@"可选" x:27 y:329 width:195];
    self.password=[[NSSecureTextField alloc] initWithFrame:NSMakeRect(239,329,198,32)];
    self.password.font=[NSFont systemFontOfSize:15]; self.password.bezelStyle=NSTextFieldRoundedBezel;
    self.password.controlSize=NSControlSizeLarge;[v addSubview:self.password];
    label(v,@"密码保存在 macOS 钥匙串中。清空账号和密码即可取消认证。",NSMakeRect(28,371,410,21),12,NSFontWeightRegular,NSColor.secondaryLabelColor);
    self.error=label(v,@"",NSMakeRect(28,398,410,22),12,NSFontWeightRegular,NSColor.systemRedColor);
    Tile *save=[self primary:@"保存" y:430];save.action=@selector(save:);
    save.frame=NSMakeRect(139,430,299,48);
    NSButton *back=[NSButton buttonWithTitle:@"取消" target:self action:@selector(done:)];
    back.frame=NSMakeRect(26,430,98,48);back.tag=4;back.bordered=NO;back.keyEquivalent=@"\033";back.font=[NSFont systemFontOfSize:15];[v addSubview:back];
    [self pick:nil];
    NSArray *fields=[draft componentsSeparatedByString:@"\t"];
    if(fields.count==5)[self fill:fields];
    self.error.stringValue=message;
    self.win.initialFirstResponder=self.name;
}
- (NSInteger)show {
    [self.win makeKeyAndOrderFront:nil];
    NSInteger code=[NSApp runModalForWindow:self.win];
    [self.win orderOut:nil];
    return code;
}
@end
char *settings(const char *rows,int *index,const char *error,const char *draft){
    @autoreleasepool{
        Controller *ctrl=[Controller new];
        [ctrl setup:rows at:*index title:@"代理设置" height:504];
        [ctrl edit:@(draft) error:@(error)];
        NSInteger action=[ctrl show];*index=(int)ctrl.index;
        if(action==3)return strdup("delete");
        return action==0 && ctrl.answer?strdup(ctrl.answer.UTF8String):NULL;
    }
}
#include "bypass_ui.h"
#include "auth.h"

void processEvents(void){
    @autoreleasepool {
        NSDate *until=[NSDate dateWithTimeIntervalSinceNow:0.2];
        NSEvent *event=[NSApp nextEventMatchingMask:NSEventMaskAny untilDate:until inMode:NSDefaultRunLoopMode dequeue:YES];
        if(event)[NSApp sendEvent:event];
    }
}
#include "menu.h"
