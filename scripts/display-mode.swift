// 列出主显示器支持的分辨率，并切换到能放下最大截图尺寸的那一个。
// 只给 CI 的虚拟显示器用（默认 1024×768，放不下 1280×800 以上的窗口）。
//
//     swift scripts/display-mode.swift [最小宽度] [最小高度]
//
// 找不到合适的分辨率时保持不变，以退出码 0 结束，截图脚本照常运行。
import CoreGraphics
import Foundation

let args = CommandLine.arguments
let wantWidth = args.count > 1 ? Int(args[1]) ?? 1710 : 1710
let wantHeight = args.count > 2 ? Int(args[2]) ?? 1200 : 1200

let display = CGMainDisplayID()
let options = [kCGDisplayShowDuplicateLowResolutionModes: kCFBooleanTrue] as CFDictionary
let modes = (CGDisplayCopyAllDisplayModes(display, options) as? [CGDisplayMode]) ?? []
if let current = CGDisplayCopyDisplayMode(display) {
    print("当前：\(current.width)×\(current.height) 点，\(current.pixelWidth)×\(current.pixelHeight) 像素")
}
for m in modes {
    print("可用：\(m.width)×\(m.height) 点，\(m.pixelWidth)×\(m.pixelHeight) 像素，可用于桌面：\(m.isUsableForDesktopGUI())")
}

// 优先选能放下要求尺寸、面积最小的模式；都放不下就选面积最大的
let usable = modes.filter { $0.isUsableForDesktopGUI() }
let fitting = usable.filter { $0.width >= wantWidth && $0.height >= wantHeight }
let chosen = fitting.min { $0.width * $0.height < $1.width * $1.height }
    ?? usable.max { $0.width * $0.height < $1.width * $1.height }

guard let chosen else {
    print("没有可用的显示模式，保持不变")
    exit(0)
}
let result = CGDisplaySetDisplayMode(display, chosen, nil)
print("切换到 \(chosen.width)×\(chosen.height)：\(result == .success ? "成功" : "失败（\(result.rawValue)）")")
exit(0)
