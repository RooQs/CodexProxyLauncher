#import <ServiceManagement/ServiceManagement.h>
static NSInteger pending=0;
static NSStatusItem *bar;
static NSString *desktop=@"",*cli=@"";
static NSString *appID=@"com.openai.codex";
static NSUserDefaults *prefs(void){return NSUserDefaults.standardUserDefaults;}
static NSString *executable(void){return [NSBundle.mainBundle.executablePath.stringByDeletingLastPathComponent stringByAppendingPathComponent:@"codex-proxy"];}
static NSArray *apps(void){
    NSMutableOrderedSet *found=[NSMutableOrderedSet orderedSet];
    NSString *override=[prefs() stringForKey:@"appPath"];
    if(override)[found addObject:override];
    for(NSURL *u in [NSWorkspace.sharedWorkspace URLsForApplicationsWithBundleIdentifier:appID])[found addObject:u.path];
    for(NSString *dir in @[@"/Applications",[@"~/Applications" stringByExpandingTildeInPath]]){
        for(NSString *name in @[@"ChatGPT.app",@"Codex.app"])[found addObject:[dir stringByAppendingPathComponent:name]];
    }
    NSMutableArray *valid=[NSMutableArray array];
    for(NSString *p in found){
        NSBundle *bundle=[NSBundle bundleWithPath:p];
        if([bundle.bundleIdentifier isEqual:appID] && [NSFileManager.defaultManager isExecutableFileAtPath:bundle.executablePath])[valid addObject:p];
    }
    return valid;
}
char *desktopPaths(void){@autoreleasepool{
    NSArray *paths=apps();desktop=paths.firstObject?:@"";
    return strdup([paths componentsJoinedByString:@"\n"].UTF8String);
}}
char *prefString(const char *key){@autoreleasepool{return strdup(([prefs() stringForKey:@(key)]?:@"").UTF8String);}}
int pref(const char *key){return (int)[prefs() integerForKey:@(key)];}
void setPref(const char *key,int n){[prefs() setInteger:n forKey:@(key)];}
static BOOL signedOpenAI(NSString *path){
    SecStaticCodeRef code=NULL; SecRequirementRef requirement=NULL;
    if(SecStaticCodeCreateWithPath((__bridge CFURLRef)[NSURL fileURLWithPath:path],kSecCSDefaultFlags,&code))return NO;
    BOOL ok=SecRequirementCreateWithString(CFSTR("anchor apple generic and certificate leaf[subject.OU] = \"2DC432GLL2\""),kSecCSDefaultFlags,&requirement)==0 &&
        SecStaticCodeCheckValidity(code,kSecCSDefaultFlags,requirement)==0;
    if(requirement)CFRelease(requirement); CFRelease(code);return ok;
}
int trusted(const char *file){@autoreleasepool{return signedOpenAI([@(file) stringByResolvingSymlinksInPath]);}}
static void display(NSString *msg){notice(msg.UTF8String);}
static NSString *choosePath(BOOL app){
    NSOpenPanel *p=[NSOpenPanel openPanel];
    p.canChooseFiles=YES;p.canChooseDirectories=NO;p.allowsMultipleSelection=NO;
    p.title=app?@"选择 Codex 桌面应用":@"选择 codex 可执行文件";
    p.showsHiddenFiles=YES;
    if([p runModal]!=NSModalResponseOK)return nil;
    NSString *path=p.URL.path;
    if(app && (![[NSBundle bundleWithPath:path].bundleIdentifier isEqual:appID]||!signedOpenAI(path))){display(@"请选择 OpenAI 签名的 Codex 桌面应用。");return nil;}
    if(!app && (![NSFileManager.defaultManager isExecutableFileAtPath:path]||[path.stringByResolvingSymlinksInPath isEqual:executable().stringByResolvingSymlinksInPath])){display(@"请选择真实的 codex 可执行文件。");return nil;}
    return path;
}
@interface MenuAgent:NSObject<NSApplicationDelegate>
@property NSMenu *menu;
@end
static MenuAgent *agent;
static NSMenuItem *row(NSMenu *menu,NSString *s,NSInteger code,NSString *symbol){
    NSMenuItem *item=[menu addItemWithTitle:s action:code?@selector(action:):NULL keyEquivalent:@""];
    item.target=agent;item.tag=code;
    if(symbol)item.image=[NSImage imageWithSystemSymbolName:symbol accessibilityDescription:nil];
    return item;
}
static void separator(NSMenu *menu){[menu addItem:NSMenuItem.separatorItem];}
@implementation MenuAgent
- (BOOL)applicationShouldHandleReopen:(NSApplication *)sender hasVisibleWindows:(BOOL)visible{
    if(!visible)[bar.button performClick:nil];return NO;
}
- (void)action:(NSMenuItem *)item {
    NSInteger n=item.tag;
    if(n==40){
        NSAlert *a=panel(@"查找代理",@"输入名称或地址，仅有一个匹配项时直接切换。");
        NSTextField *q=[[NSTextField alloc] initWithFrame:NSMakeRect(0,0,280,26)];
        a.accessoryView=q;a.window.initialFirstResponder=q;[a addButtonWithTitle:@"查找"];cancelButton(a);
        if([a runModal]!=NSAlertFirstButtonReturn||!q.stringValue.length)return;
        NSMenu *matches=[NSMenu new];
        for(NSMenuItem *r in item.menu.itemArray){
            if(r.tag>=100 && ([r.title localizedCaseInsensitiveContainsString:q.stringValue]||[r.toolTip localizedCaseInsensitiveContainsString:q.stringValue])){
                [matches addItem:r.copy];
            }
        }
        if(!matches.numberOfItems)display(@"没有匹配的代理。");
        else if(matches.numberOfItems==1)pending=[matches itemAtIndex:0].tag;
        else [matches popUpMenuPositioningItem:nil atLocation:NSEvent.mouseLocation inView:nil];
        return;
    }
    if(n==20){
        NSPasteboard *board=NSPasteboard.generalPasteboard;
        [board clearContents];[board setString:executable() forType:NSPasteboardTypeString];return;
    }
    if(n==21){
        NSString *dir=[@"~/.local/bin" stringByExpandingTildeInPath];
        NSString *path=[dir stringByAppendingPathComponent:@"codexp"];
        NSError *e=nil;
        NSFileManager *fm=NSFileManager.defaultManager;
        if(![fm createDirectoryAtPath:dir withIntermediateDirectories:YES attributes:nil error:&e] ||
           (![path.stringByResolvingSymlinksInPath isEqual:executable().stringByResolvingSymlinksInPath] &&
            ![fm createSymbolicLinkAtPath:path withDestinationPath:executable() error:&e])){
            display(e.localizedDescription);return;
        }
        display(@"已创建 ~/.local/bin/codexp。请确保 ~/.local/bin 在 PATH 中。");return;
    }
    if(n==22){
        if(@available(macOS 13,*)){
            NSError *e=nil;
            SMAppService *service=SMAppService.mainAppService;
            if(service.status==SMAppServiceStatusEnabled)[service unregisterAndReturnError:&e];
            else if(service.status==SMAppServiceStatusRequiresApproval)[SMAppService openSystemSettingsLoginItems];
            else [service registerAndReturnError:&e];
            if(e)display(e.localizedDescription);
            else if(service.status==SMAppServiceStatusRequiresApproval)display(@"请在系统设置的登录项中允许 CodexProxyLauncher。");
        }
        pending=99;return;
    }
    if(n==23||n==24){
        NSString *path=choosePath(n==23);
        if(!path)return;
        [prefs() setObject:path forKey:n==23?@"appPath":@"cliPath"];
        pending=6;return;
    }
    if(n==25){[prefs() removeObjectForKey:@"appPath"];[prefs() removeObjectForKey:@"cliPath"];pending=6;return;}
    if(n==26||n==27){[NSWorkspace.sharedWorkspace selectFile:n==26?desktop:cli inFileViewerRootedAtPath:@""];return;}
    if(n==28){
        [NSWorkspace.sharedWorkspace openURL:[NSURL fileURLWithPath:[@"~/Library/Application Support/CodexProxyLauncher" stringByExpandingTildeInPath]]];return;
    }
    if(n>=30&&n<=32){
        NSString *key=@[@"port",@"interval",@"timeout"][n-30];
        NSAlert *a=panel(@[@"本地端口",@"检测间隔（秒）",@"单个目标超时（秒）"][n-30],n==30?@"更改后需重启已接入的客户端。监听地址仅限 127.0.0.1。":@"");
        NSTextField *v=[[NSTextField alloc] initWithFrame:NSMakeRect(0,0,260,26)];
        v.stringValue=[@([prefs() integerForKey:key]) stringValue];
        a.accessoryView=v;a.window.initialFirstResponder=v;
        [a addButtonWithTitle:@"保存"];cancelButton(a);
        if([a runModal]!=NSAlertFirstButtonReturn)return;
        NSInteger value=v.integerValue;
        if(![[NSString stringWithFormat:@"%ld",value] isEqual:v.stringValue] || value<(n==30?1024:n==31?10:2)||value>(n==30?65535:n==31?86400:60)){display(n==30?@"端口范围 1024–65535":n==31?@"间隔范围 10–86400 秒":@"超时范围 2–60 秒");return;}
        [prefs() setInteger:value forKey:key];
    }
    if(n==33||n==34||n==35||n==36){
        NSString *key=@[@"immediate",@"showName",@"showTime",@"noAuto"][n-33];
        [prefs() setBool:![prefs() boolForKey:key] forKey:key];
    }
    if(n==37){
        [prefs() setObject:item.representedObject forKey:@"cliPath"];pending=6;return;
    }
    if(n==38){
        [prefs() setObject:item.representedObject forKey:@"appPath"];pending=6;return;
    }
    if(n==39){
        NSAlert *a=panel(@"退出 CodexProxyLauncher？",@"正在通过本地代理连接的客户端将断开连接。");
        [a addButtonWithTitle:@"退出"];cancelButton(a);
        if([a runModal]!=NSAlertFirstButtonReturn)return;
    }
    pending=n;
}
@end
// Coordinates in a square 20-point canvas, with the nose pointing northeast.
static NSBezierPath *portWing(void){
    NSBezierPath *p=[NSBezierPath bezierPath];
    [p moveToPoint:NSMakePoint(19.6,19.6)];
    [p lineToPoint:NSMakePoint(.8,12.15)];
    [p curveToPoint:NSMakePoint(.8,11.15) controlPoint1:NSMakePoint(.18,11.9) controlPoint2:NSMakePoint(.18,11.4)];
    [p lineToPoint:NSMakePoint(5.8,8.1)];
    [p lineToPoint:NSMakePoint(16.7,17.05)];
    [p closePath];
    return p;
}
@interface CPLPlane : NSView
@property NSColor *color;
@end
@implementation CPLPlane
- (NSView *)hitTest:(NSPoint)p {return nil;}
- (void)drawRect:(NSRect)dirty {
    NSButton *b=(NSButton *)self.superview;
    NSRect icon=[b.cell imageRectForBounds:b.bounds];
    [NSGraphicsContext saveGraphicsState];
    NSAffineTransform *t=[NSAffineTransform transform];
    [t translateXBy:NSMinX(icon) yBy:self.isFlipped?NSMaxY(icon):NSMinY(icon)];
    [t scaleXBy:1 yBy:self.isFlipped?-1:1];
    [t concat];
    [self.color setFill];
    [portWing() fill];
    [NSGraphicsContext restoreGraphicsState];
}
@end
static CPLPlane *badge;
static NSImage *codexIcon(void){
    NSImage *glyph=nil;
    for(NSString *path in apps()){
        NSBundle *bundle=[NSBundle bundleWithPath:path];
        NSURL *url=[bundle URLForResource:@"chatgptTemplate@2x" withExtension:@"png"] ?: [bundle URLForResource:@"chatgptTemplate" withExtension:@"png"];
        if(!url)continue;
        glyph=[[NSImage alloc] initWithContentsOfURL:url];
        if(glyph.isValid)break;
    }
    NSImage *mask=[NSImage imageWithSize:NSMakeSize(20,20) flipped:NO drawingHandler:^BOOL(NSRect r){
        NSBezierPath *p=[NSBezierPath bezierPath];
        [p moveToPoint:NSMakePoint(19.6,19.6)];
        [p lineToPoint:NSMakePoint(15.2,.95)];
        [p curveToPoint:NSMakePoint(14.05,.52) controlPoint1:NSMakePoint(15.06,.33) controlPoint2:NSMakePoint(14.6,.08)];
        [p lineToPoint:NSMakePoint(6.7,6.7)];
        [p lineToPoint:NSMakePoint(16.7,17.05)];
        [p closePath];
        [NSColor.blackColor setFill];
        [p fill];
        if(glyph.isValid){
            [glyph drawInRect:NSMakeRect(9.2,3.5,7,7) fromRect:NSZeroRect operation:NSCompositingOperationDestinationOut fraction:1 respectFlipped:NO hints:@{NSImageHintInterpolation:@(NSImageInterpolationHigh)}];
        }
        return YES;
    }];
    mask.template=YES;
    mask.accessibilityDescription=@"CodexProxyLauncher";
    return mask;
}
void beginMenu(void){
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    [prefs() registerDefaults:@{@"port":@17890,@"interval":@60,@"timeout":@10}];
    agent=[MenuAgent new];NSApp.delegate=agent;
    [NSApp finishLaunching];
    bar=[NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    bar.button.image=codexIcon();
    bar.button.imagePosition=NSImageOnly;
    badge=[[CPLPlane alloc] initWithFrame:bar.button.bounds];
    badge.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    badge.color=NSColor.systemGrayColor;
    [bar.button addSubview:badge];
}
int tick(void){@autoreleasepool{
    processEvents();
    NSInteger n=pending;pending=0;return (int)n;
}}
static void mark(NSMenuItem *r,BOOL enabled){r.state=enabled?NSControlStateValueOn:NSControlStateValueOff;}
static void clientMenu(NSMenu *m,NSString *clients){
    NSMenu *sm=[NSMenu new];row(m,@"客户端",0,@"macbook").submenu=sm;
    row(sm,running()?@"Codex Desktop   ·   运行中":@"Codex Desktop",0,nil);
    if(!desktop.length)row(sm,@"未检测到桌面应用",0,nil);
    for(NSString *path in apps()){
        NSString *version=[[NSBundle bundleWithPath:path] objectForInfoDictionaryKey:@"CFBundleShortVersionString"];
        NSMenuItem *r=row(sm,[NSString stringWithFormat:@"%@  ·  %@",path.lastPathComponent,version?:@"未知版本"],38,nil);
        r.toolTip=path;r.representedObject=path;mark(r,[path isEqual:desktop]);
    }
    row(sm,@"选择应用…",23,nil);
    if(desktop.length)row(sm,@"在访达中显示桌面应用",26,nil);
    separator(sm);row(sm,@"Codex CLI",0,nil);
    NSArray *lines=clients.length?[clients componentsSeparatedByString:@"\n"]:@[];
    cli=@"";
    for(NSString *line in lines){
        NSArray *fields=[line componentsSeparatedByString:@"\t"];
        NSString *path=fields[0];
        if(!cli.length)cli=path;
        NSMenuItem *r=row(sm,fields[1],37,nil);
        r.representedObject=path;r.toolTip=path;mark(r,[cli isEqual:path]);
    }
    if(!cli.length)row(sm,@"未找到 CLI",0,nil);
    row(sm,@"选择可执行文件…",24,nil);
    if(cli.length)row(sm,@"在访达中显示 CLI",27,nil);
    separator(sm);row(sm,@"重新检测",6,@"arrow.clockwise");row(sm,@"恢复自动选择",25,nil);
    separator(sm);row(sm,@"复制 codex-proxy 路径",20,@"doc.on.doc");row(sm,@"安装 codexp 到 ~/.local/bin",21,@"terminal");
}
void renderMenu(const char *name,const char *status,const char *details,const char *rows,int index,int state,const char *clients,const char *stats){
 @autoreleasepool{
    NSMenu *m=[NSMenu new];
    NSString *title=@(name),*condition=@(status);
    NSColor *color=@[NSColor.systemGrayColor,NSColor.systemOrangeColor,NSColor.systemGreenColor,NSColor.systemRedColor][state];
    badge.color=color;
    badge.needsDisplay=YES;
    bar.button.title=[NSString stringWithFormat:@"%@%@",pref("showName")?[title substringWithRange:[title rangeOfComposedCharacterSequencesForRange:NSMakeRange(0,MIN(12,title.length))]]:@"",pref("showTime")&&state==2?[@" " stringByAppendingString:condition]:@""];
    bar.button.imagePosition=bar.button.title.length?NSImageLeft:NSImageOnly;
    bar.button.toolTip=[NSString stringWithFormat:@"CodexProxyLauncher\n%@ · %@\n%@",title,condition,@(details)];
    NSMenuItem *head=row(m,title,0,nil);
    head.attributedTitle=[[NSAttributedString alloc] initWithString:title attributes:@{NSFontAttributeName:[NSFont boldSystemFontOfSize:14]}];
    row(m,condition,0,nil);row(m,@(details),0,nil);
    separator(m);
    mark(row(m,@"启用代理",1,nil),!pref("direct"));
    NSMenu *nodes=[NSMenu new];row(m,@"选择代理",0,@"arrow.left.arrow.right").submenu=nodes;
    if(*rows){
        if([@(rows) componentsSeparatedByString:@"\n"].count>=6){row(nodes,@"搜索代理…",40,@"magnifyingglass");separator(nodes);}
        NSInteger i=0;
        for(NSString *line in [@(rows) componentsSeparatedByString:@"\n"]){
            NSArray *fields=[line componentsSeparatedByString:@"\t"];
            NSMenuItem *r=row(nodes,fields[0],100+i,nil);r.toolTip=fields[1];mark(r,i++==index);
        }
        separator(nodes);
    }
    row(nodes,@"添加代理…",8,@"plus");
    row(m,@"管理代理…",2,@"slider.horizontal.3");
    separator(m);row(m,@"启动 Codex Desktop",3,@"play.fill");
    clientMenu(m,@(clients));
    separator(m);if(!pref("direct"))row(m,@"检测当前代理",4,@"waveform.path.ecg");row(m,@"检测全部代理",5,nil);
    row(m,@(stats),0,nil);row(m,@"连接诊断…",7,@"chart.bar");
    NSMenu *opts=[NSMenu new];row(m,@"偏好设置",0,@"gearshape").submenu=opts;
    if(@available(macOS 13,*))mark(row(opts,@"登录时启动",22,nil),SMAppService.mainAppService.status==SMAppServiceStatusEnabled);
    mark(row(opts,@"菜单栏显示名称",34,nil),pref("showName"));
    mark(row(opts,@"菜单栏显示延迟",35,nil),pref("showTime"));
    mark(row(opts,@"切换时断开旧连接",33,nil),pref("immediate"));
    separator(opts);
    mark(row(opts,@"定时检测",36,nil),!pref("noAuto"));
    row(opts,[NSString stringWithFormat:@"检测间隔  ·  %d 秒…",pref("interval")],31,nil);
    row(opts,[NSString stringWithFormat:@"单站超时  ·  %d 秒…",pref("timeout")],32,nil);
    row(opts,[NSString stringWithFormat:@"本地端口  ·  %d…",pref("port")],30,nil);
    row(opts,@"代理绕过规则…",41,@"arrow.triangle.branch");
    row(opts,@"打开配置目录",28,nil);
    separator(m);row(m,@"退出 CodexProxyLauncher",39,@"power");
    agent.menu=m;bar.menu=m;
#ifdef MENU_TEST
    assert([m itemWithTitle:@"客户端"].submenu.numberOfItems>2);
    assert([m itemWithTitle:@"选择代理"].submenu.numberOfItems>=1);
#endif
 }
}
char *timeLabel(void){@autoreleasepool{
    NSDateFormatter *f=[NSDateFormatter new];f.dateFormat=@"HH:mm:ss";return strdup([f stringFromDate:NSDate.date].UTF8String);
}}
