#import <Cocoa/Cocoa.h>
static NSColor *rgb(int hex) {
    return [NSColor colorWithSRGBRed:((hex>>16)&255)/255.0 green:((hex>>8)&255)/255.0 blue:(hex&255)/255.0 alpha:1];
}
static void gradient(NSBezierPath *p,int a,int b,CGFloat angle) {
    [[[NSGradient alloc] initWithStartingColor:rgb(a) endingColor:rgb(b)] drawInBezierPath:p angle:angle];
}
static void knot(CGFloat x,CGFloat y,CGFloat size,int px){
    [NSGraphicsContext saveGraphicsState];
    NSAffineTransform *t=[NSAffineTransform transform];
    [t translateXBy:x yBy:y]; [t scaleBy:size/34.5]; [t concat];
    [rgb(0x19345d) setStroke];
    CGFloat d=5.3, r=8.4, b=7.6;
    NSAffineTransform *spin=[NSAffineTransform transform]; [spin rotateByDegrees:60];
    for(int i=0;i<6;i++){
        NSBezierPath *p=[NSBezierPath bezierPath];
        p.lineWidth=px<=64?2.65:2.16;
        p.lineCapStyle=NSLineCapStyleRound; p.lineJoinStyle=NSLineJoinStyleRound;
        [p appendBezierPathWithArcWithCenter:NSMakePoint(r-2*d,b) radius:r startAngle:48.0 endAngle:180];
        [p lineToPoint:NSMakePoint(-2*d,0)];
        [p lineToPoint:NSMakePoint(d,-sqrt(3)*d)];
        [p stroke];[spin concat];
    }
    [NSGraphicsContext restoreGraphicsState];
}
static void draw(int n){
    NSBezierPath *tile=[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(99,99,826,826) xRadius:190 yRadius:190];
    [NSGraphicsContext saveGraphicsState];
    NSShadow *shadow=[NSShadow new];shadow.shadowColor=[NSColor colorWithWhite:0 alpha:.33];
    shadow.shadowOffset=NSMakeSize(0,-13);shadow.shadowBlurRadius=22;[shadow set];
    [rgb(0x10203b) setFill];[tile fill];
    [NSGraphicsContext restoreGraphicsState];
    gradient(tile,0x325878,0x071328,-65);
    [NSGraphicsContext saveGraphicsState];[tile addClip];
    NSGradient *glow=[[NSGradient alloc] initWithStartingColor:[rgb(0x38e0cc) colorWithAlphaComponent:.24] endingColor:[rgb(0x2989ac) colorWithAlphaComponent:0]];
    [glow drawFromCenter:NSMakePoint(185,840) radius:0 toCenter:NSMakePoint(185,840) radius:670 options:0];
    [NSGraphicsContext restoreGraphicsState];
    [[NSColor colorWithWhite:1 alpha:.22] setStroke];tile.lineWidth=4;[tile stroke];
    NSBezierPath *a=[NSBezierPath bezierPath],*b=[NSBezierPath bezierPath];
    [a moveToPoint:NSMakePoint(781,795)];
    [a lineToPoint:NSMakePoint(216,568)];
    [a curveToPoint:NSMakePoint(214,525) controlPoint1:NSMakePoint(195,559) controlPoint2:NSMakePoint(194,538)];
    [a lineToPoint:NSMakePoint(382,432)];
    [a lineToPoint:NSMakePoint(719,729)];
    [a lineToPoint:NSMakePoint(795,791)];
    [a curveToPoint:NSMakePoint(781,795) controlPoint1:NSMakePoint(791,796) controlPoint2:NSMakePoint(786,797)];
    [a closePath];
    [b moveToPoint:NSMakePoint(795,791)];
    [b curveToPoint:NSMakePoint(798,773) controlPoint1:NSMakePoint(800,788) controlPoint2:NSMakePoint(800,781)];
    [b lineToPoint:NSMakePoint(669,230)];
    [b curveToPoint:NSMakePoint(631,217) controlPoint1:NSMakePoint(665,211) controlPoint2:NSMakePoint(645,205)];
    [b lineToPoint:NSMakePoint(413,405)];[b lineToPoint:NSMakePoint(719,729)];[b closePath];
    [NSGraphicsContext saveGraphicsState];shadow.shadowColor=[NSColor colorWithWhite:0 alpha:.45];shadow.shadowBlurRadius=28;shadow.shadowOffset=NSMakeSize(0,-14);[shadow set];[NSColor.whiteColor setFill];[a fill];[b fill];[NSGraphicsContext restoreGraphicsState];
    gradient(a,0x19bfa2,0x97ffe1,76);
    gradient(b,0xc4dff1,0xffffff,68);
    knot(593,419,188,n);
}
int main(int argc,char **argv){@autoreleasepool{
    if(argc!=3)return 1;
    NSMutableData *icons=[NSMutableData dataWithLength:8];
    NSArray *types=@[@"icp4",@"ic11",@"icp5",@"ic12",@"ic07",@"ic13",@"ic08",@"ic14",@"ic09",@"ic10"];
    int index=0;
    NSString *dir=@(argv[1]);[NSFileManager.defaultManager createDirectoryAtPath:dir withIntermediateDirectories:YES attributes:nil error:NULL];
    for(NSNumber *point in @[@16,@32,@128,@256,@512])for(int scale=1;scale<=2;scale++){@autoreleasepool{
        int n=point.intValue*scale;
        NSBitmapImageRep *img=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:n pixelsHigh:n bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:img];
        NSAffineTransform *m=[NSAffineTransform transform];[m scaleBy:n/1024.0];[m concat];draw(n);
        [NSGraphicsContext restoreGraphicsState];
        NSString *file=[NSString stringWithFormat:@"icon_%@x%@%@.png",point,point,scale==1?@"":@"@2x"];
        NSData *png=[img representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if(![png writeToFile:[dir stringByAppendingPathComponent:file] atomically:YES])return 2;
        [icons appendData:[types[index++] dataUsingEncoding:NSASCIIStringEncoding]];
        uint32_t len=CFSwapInt32HostToBig((uint32_t)png.length+8);
        [icons appendBytes:&len length:4];[icons appendData:png];
    }}
    uint32_t len=CFSwapInt32HostToBig((uint32_t)icons.length);
    [icons replaceBytesInRange:NSMakeRange(0,4) withBytes:"icns"];
    [icons replaceBytesInRange:NSMakeRange(4,4) withBytes:&len];
    return [icons writeToFile:@(argv[2]) atomically:YES]?0:3;
}}
