import AppKit
import SwiftUI

/// 自动化截图测试用的辅助视图，只在 `--demo` 启动时起作用（见 docs/VISUAL_TESTING.md）。
///
/// 1. 按 `--window-size` 调整主窗口尺寸；
/// 2. 等界面稳定后，把主窗口的 windowNumber 写入 `--window-id-file`，
///    外部脚本用 `screencapture -l <id>` 拍下包含系统材质的真实窗口；
/// 3. 同时在应用内用 `cacheDisplay` 拍一张作为备用（不含窗口阴影，
///    系统玻璃材质也可能和屏幕上不同）；
/// 4. 截完后退出。
struct ScreenshotHarness: NSViewRepresentable {
    @Environment(ProcessStore.self) private var store
    @Environment(\.openSettings) private var openSettings

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        let options = LaunchOptions.current
        guard options.isDemo else { return view }
        let store = store
        let openSettings = openSettings
        Task { @MainActor in
            // 等窗口创建出来
            try? await Task.sleep(for: .milliseconds(300))
            guard let window = view.window else { return }
            window.identifier = NSUserInterfaceItemIdentifier("main")
            if let size = options.windowSize, let screen = window.screen ?? NSScreen.main {
                let visible = screen.visibleFrame
                let frame = NSRect(x: visible.minX + 40, y: visible.maxY - 40 - size.height,
                                   width: size.width, height: size.height)
                window.setFrame(frame, display: true)
            }
            // 截图要的是活动窗口的样子（非活动窗口的工具栏和选中颜色会变灰）
            NSApp.activate()
            window.makeKeyAndOrderFront(nil)
            if options.confirmQuit {
                try? await Task.sleep(for: .milliseconds(600))
                store.requestQuit(store.selectedProcesses, force: false)
            }
            if options.openSettings {
                openSettings()
            }
            try? await Task.sleep(for: .seconds(options.settleDelay))

            let target = options.openSettings
                ? NSApp.windows.first { $0 !== window && $0.isVisible && $0.level == .normal && $0.frame.width > 100 } ?? window
                : window
            if let path = options.windowIDFile {
                try? String(target.windowNumber).write(toFile: path, atomically: true, encoding: .utf8)
                // 给外部 screencapture 留时间
                try? await Task.sleep(for: .seconds(2.5))
            }
            if let path = options.screenshot {
                Self.capture(target, to: path)
            }
            if options.screenshot != nil || options.windowIDFile != nil {
                NSApp.terminate(nil)
            }
        }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {}

    /// 把整个窗口（包括标题栏和工具栏）渲染成 PNG。
    @MainActor
    static func capture(_ window: NSWindow, to path: String) {
        guard let view = window.contentView?.superview ?? window.contentView else { return }
        let bounds = view.bounds
        guard let rep = view.bitmapImageRepForCachingDisplay(in: bounds) else { return }
        view.cacheDisplay(in: bounds, to: rep)
        guard let data = rep.representation(using: .png, properties: [:]) else { return }
        try? data.write(to: URL(fileURLWithPath: path))
    }
}
