// Development-only sprite packer. No PNG decoder or filesystem access on the phone.
// Run from the repository root with swift -module-cache-path .build/ModuleCache pack-art.swift
import Foundation
import CoreGraphics
import ImageIO

func source(_ name:String) -> CGImage {
    let url=URL(fileURLWithPath:"concepts/"+name+".png")
    return CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithURL(url as CFURL,nil)!,0,nil)!
}
let menu=source("Watcher-Hybrid-Matte"), arena=source("Hybrid-Matte")
precondition(menu.width==852 && menu.height==1846 && arena.width==1024 && arena.height==1536)

// Coordinates are in the source's top-left coordinate system. Each region is
// prefiltered offline to avoid texture resampling during the game's draw loop.
func pack(_ image:CGImage,_ box:[Int],_ w:Int,_ h:Int,_ outline:[[Int]] = []) -> Data {
    let rect=CGRect(x:box[0],y:box[1],width:box[2],height:box[3])
    let context=CGContext(data:nil,width:w,height:h,bitsPerComponent:8,bytesPerRow:w*4,
        space:CGColorSpace(name:CGColorSpace.sRGB)!,
        bitmapInfo:CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
    context.interpolationQuality = .high
    if !outline.isEmpty {
        context.addLines(between:outline.map{ p in CGPoint(
            x:CGFloat((p[0]-box[0])*w)/rect.width,
            y:CGFloat(h)-CGFloat((p[1]-box[1])*h)/rect.height)})
        context.closePath()
        context.clip()
    }
    context.draw(image.cropping(to:rect)!,in:CGRect(x:0,y:0,width:w,height:h))
    return Data(bytes:context.data!,count:w*h*4)
}
func save(_ name:String,_ data:Data) throws {
    try data.write(to:URL(fileURLWithPath:"apps/neon-siege-b/art/"+name+".bgra"))
}
var title=pack(menu,[92,178,678,322],540,256,
    [[92,178],[770,178],[770,390],[752,403],[752,446],[740,446],[740,500],[114,500],[114,446],[92,446]])
// Key the black sky out of the wordmark so the starfield is continuous.
for i in stride(from:0,to:title.count,by:4) {
    if max(title[i],title[i+1],title[i+2])<26 { title[i+3]=0 }
}
try save("title",title)
// One undamaged unit per family, in Kind order. The core is a one-cell target.
let cells=[[14,160,120,91],[266,160,121,91],[640,160,121,91],[13,258,122,92],[390,354,245,190]]
var atlas=Data()
for (w,h) in [(72,44),(63,44),(56,44),(50,44),(78,49),(78,58)] {
    for cell in cells {
        let x=cell[0], y=cell[1], r=x+cell[2], b=y+cell[3], bevel=cell[3]/6
        let corners=[[x+bevel,y],[r-bevel,y],[r,y+bevel],[r,b-bevel],[r-bevel,b],[x+bevel,b],[x,b-bevel],[x,y+bevel]]
        atlas.append(pack(arena,cell,w,h,corners))
    }
}
try save("hybrids",atlas)
try save("paddle",pack(arena,[314,1381,394,68],164,26,[[314,1409],[341,1381],[680,1381],[708,1409],[708,1435],[697,1449],[325,1449],[314,1435]]))
