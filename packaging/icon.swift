// Render an original sunset and wave mark into macOS iconset sizes.
import AppKit
let directory = URL(fileURLWithPath:CommandLine.arguments[1])
for point in [16,32,128,256,512] {
  for mult in [1,2] {
    let px = point * mult
    let rep = NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:px,pixelsHigh:px,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep:rep)
    let context = NSGraphicsContext.current!.cgContext
    context.scaleBy(x:CGFloat(px)/1024,y:CGFloat(px)/1024)
    let square = NSBezierPath(roundedRect:NSMakeRect(65,65,894,894),xRadius:211,yRadius:211)
    square.addClip()
    func rgb(_ hex:Int)->NSColor { NSColor(srgbRed:CGFloat(hex>>16)/255,green:CGFloat((hex>>8)&255)/255,blue:CGFloat(hex&255)/255,alpha:1) }
    NSGradient(colors:[rgb(0xff997f),rgb(0xed9ac8),rgb(0x7b79ea),rgb(0x455bd3)])!.draw(in:square,angle:90)
    NSGradient(colors:[rgb(0xffbd70),rgb(0xfff8cb)])!.draw(in:NSBezierPath(ovalIn:NSMakeRect(320,324,384,384)),angle:90)
    for (level,color) in [(462,0xfff4ea),(434,0x8685ff),(333,0x4640bd),(224,0x222276)]{
      let y=CGFloat(level)
      let shape=NSBezierPath()
      shape.move(to:NSMakePoint(0,0))
      shape.line(to:NSMakePoint(0,y+26))
      shape.curve(to:NSMakePoint(538,y),controlPoint1:NSMakePoint(312,y+176),controlPoint2:NSMakePoint(352,y+38))
      shape.curve(to:NSMakePoint(1024,y+86),controlPoint1:NSMakePoint(778,y-50),controlPoint2:NSMakePoint(814,y+96))
      shape.line(to:NSMakePoint(1024,0))
      shape.close()
      rgb(color).setFill()
      shape.fill()
    }
    NSColor.white.withAlphaComponent(0.24).setStroke()
    square.lineWidth=12;square.stroke()
    NSGraphicsContext.restoreGraphicsState()
    let suffix=mult==1 ? "" : "@2x"
    try rep.representation(using:.png,properties:[:])!.write(to:directory.appendingPathComponent("icon_\(point)x\(point)\(suffix).png"))
  }
}
