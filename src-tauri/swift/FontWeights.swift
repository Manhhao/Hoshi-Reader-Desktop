import CoreText
import Foundation

@_cdecl("hoshi_font_weights")
func fontWeights(
    name: UnsafePointer<CChar>,
    isFile: Bool,
    context: UnsafeMutableRawPointer,
    receive: @convention(c) (UnsafeMutableRawPointer, UInt16, UnsafePointer<CChar>) -> Void
) {
    let name = String(cString: name)
    let descriptors: [CTFontDescriptor]
    if isFile {
        let url = URL(fileURLWithPath: name)
        descriptors = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor] ?? []
    } else {
        let descriptor = CTFontDescriptorCreateWithAttributes([kCTFontFamilyNameAttribute: name] as CFDictionary)
        descriptors = CTFontDescriptorCreateMatchingFontDescriptors(descriptor, nil) as? [CTFontDescriptor] ?? []
    }
    for descriptor in descriptors {
        let variation = CTFontDescriptorCopyAttribute(descriptor, kCTFontVariationAttribute) as? [NSNumber: NSNumber]
        let weight: UInt16
        if let value = variation?[0x77676874] {
            weight = value.uint16Value
        } else {
            let font = CTFontCreateWithFontDescriptor(descriptor, 0, nil)
            guard let table = CTFontCopyTable(font, CTFontTableTag(kCTFontTableOS2), []) as Data? else { continue }
            weight = UInt16(table[4]) << 8 | UInt16(table[5])
        }
        let style = CTFontDescriptorCopyAttribute(descriptor, kCTFontStyleNameAttribute) as? String ?? String(weight)
        style.withCString { receive(context, weight, $0) }
    }
}
