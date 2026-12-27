// Convert the host's unmodified 720×1600 BGRA framebuffer captures to PNG.
import AppKit
let root=URL(fileURLWithPath:"checks",isDirectory:true)
for url in try FileManager.default.contentsOfDirectory(at:root,includingPropertiesForKeys:nil) where url.pathExtension=="bgra" {
    let data=try Data(contentsOf:url)
    let image=CGImage(width:720,height:1600,bitsPerComponent:8,bitsPerPixel:32,bytesPerRow:2880,
        space:CGColorSpaceCreateDeviceRGB(),bitmapInfo:[.byteOrder32Little,CGBitmapInfo(rawValue:CGImageAlphaInfo.noneSkipFirst.rawValue)],
        provider:CGDataProvider(data:data as CFData)!,decode:nil,shouldInterpolate:false,intent:.defaultIntent)!
    try NSBitmapImageRep(cgImage:image).representation(using:.png,properties:[:])!.write(to:url.deletingPathExtension().appendingPathExtension("png"))
}
