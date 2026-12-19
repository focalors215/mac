import AppKit
import Foundation

/// 命令行启动参数。只用于演示数据和自动化截图测试，正常启动时全部为默认值。
///
///     macps --demo default --appearance dark --window-size 1280x800 \
///           --view bg --select 1815 --screenshot out.png
///
/// 场景说明见 docs/VISUAL_TESTING.md。
struct LaunchOptions {
    /// 演示数据场景：default / many / long / empty；另外 loading（一直加载）和 error（引擎创建失败）
    var demo: String?
    var appearance: NSAppearance.Name?
    var windowSize: CGSize?
    var sidebarHidden = false
    var inspectorHidden = false
    var sidebar: SidebarItem?
    var search: String?
    var select: [UInt32] = []
    var tree = false
    var onlyMine = false
    var paused = false
    var confirmQuit = false
    var openSettings = false
    var feedback: String?
    /// 截图保存路径；截完后自动退出
    var screenshot: String?
    /// 把主窗口的 windowNumber 写到这个文件，供外部 screencapture -l 使用
    var windowIDFile: String?
    /// 截图前等待的秒数
    var settleDelay: Double = 2.5

    var isDemo: Bool { demo != nil }

    static let current = LaunchOptions(arguments: CommandLine.arguments)

    init(arguments: [String]) {
        var it = arguments.dropFirst().makeIterator()
        while let arg = it.next() {
            switch arg {
            case "--demo": demo = it.next()
            case "--appearance":
                switch it.next() {
                case "dark": appearance = .darkAqua
                case "light": appearance = .aqua
                default: break
                }
            case "--window-size":
                if let v = it.next() {
                    let parts = v.split(separator: "x").compactMap { Double($0) }
                    if parts.count == 2 { windowSize = CGSize(width: parts[0], height: parts[1]) }
                }
            case "--sidebar-hidden": sidebarHidden = true
            case "--inspector-hidden": inspectorHidden = true
            case "--view":
                switch it.next() {
                case "cli": sidebar = .scope(.commandLine)
                case "bg": sidebar = .scope(.background)
                case "all": sidebar = .scope(.all)
                case let v? where v.hasPrefix("dir:"): sidebar = .directory(String(v.dropFirst(4)))
                default: break
                }
            case "--search": search = it.next()
            case "--select":
                select = (it.next() ?? "").split(separator: ",").compactMap { UInt32($0) }
            case "--tree": tree = true
            case "--mine": onlyMine = true
            case "--paused": paused = true
            case "--confirm-quit": confirmQuit = true
            case "--settings": openSettings = true
            case "--feedback": feedback = it.next()
            case "--screenshot": screenshot = it.next()
            case "--window-id-file": windowIDFile = it.next()
            case "--settle": settleDelay = Double(it.next() ?? "") ?? settleDelay
            default: break
            }
        }
    }
}
