import AppKit
import ObjectiveC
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

    /// SwiftUI 可能多次创建这个视图，截图流程只跑一次
    @MainActor private static var started = false

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        let options = LaunchOptions.current
        guard options.isDemo, !Self.started else { return view }
        Self.started = true
        let store = store
        let openSettings = openSettings
        Task { @MainActor in
            // 等主窗口创建出来。不只依赖 view.window：启动参数改变布局时这个视图可能被换掉
            var window: NSWindow?
            for _ in 0..<50 {
                try? await Task.sleep(for: .milliseconds(100))
                window = view.window ?? NSApp.windows.first { $0.isVisible && $0.canBecomeMain }
                if window != nil { break }
            }
            guard let window else {
                Self.log("没有找到主窗口")
                return
            }
            window.identifier = NSUserInterfaceItemIdentifier("main")
            // 截图要的是活动窗口的样子（非活动窗口的工具栏和选中颜色会变灰）
            NSApp.activate()
            window.makeKeyAndOrderFront(nil)
            if let size = options.windowSize {
                Self.resize(window, to: size)
            }
            if options.confirmQuit {
                try? await Task.sleep(for: .milliseconds(600))
                store.requestQuit(store.selectedProcesses, force: false)
            }
            if options.openSettings {
                openSettings()
            }
            try? await Task.sleep(for: .seconds(options.settleDelay))
            if let size = options.windowSize, window.frame.size != size {
                // 系统可能在显示后又把窗口限制回屏幕内，再设一次
                Self.resize(window, to: size)
                try? await Task.sleep(for: .milliseconds(500))
            }

            let target = options.openSettings
                ? NSApp.windows.first { $0 !== window && $0.isVisible && $0.level == .normal && $0.frame.width > 100 } ?? window
                : window
            Self.log("截图窗口 \(target.windowNumber)，尺寸 \(target.frame.size)")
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

    /// 窗口左上角贴着可见区域左上角放置。窗口比屏幕高时允许超出屏幕底部，
    /// 这样小屏幕的 CI 机器也能得到要求的尺寸（screencapture -l 和 cacheDisplay 都能拍到屏幕外的部分）。
    @MainActor
    private static func resize(_ window: NSWindow, to size: CGSize) {
        guard let screen = window.screen ?? NSScreen.main else { return }
        if size.height > screen.visibleFrame.height {
            allowFramesLargerThanScreen(for: window)
        }
        let visible = screen.visibleFrame
        let frame = NSRect(x: visible.minX + 20, y: visible.maxY - 20 - size.height,
                           width: size.width, height: size.height)
        window.setFrame(frame, display: true)
        log("屏幕 \(screen.frame.size)，可见区域 \(visible.size)，请求 \(size)，实际 \(window.frame.size)")
    }

    /// 只用于截图：让这个窗口不再被限制在屏幕可见区域内。
    /// AppKit 在 setFrame 时会调用 constrainFrameRect(_:to:) 把窗口高度压到屏幕以内，
    /// CI 的虚拟显示器只有 1024×768，放不下要求的 1280×800 等尺寸。
    @MainActor
    private static func allowFramesLargerThanScreen(for window: NSWindow) {
        let selector = #selector(NSWindow.constrainFrameRect(_:to:))
        let unconstrained: @convention(block) (NSWindow, NSRect, NSScreen?) -> NSRect = { _, rect, _ in rect }
        let imp = imp_implementationWithBlock(unconstrained)
        for cls in [NSWindow.self, type(of: window)] as [AnyClass] {
            if let method = class_getInstanceMethod(cls, selector) {
                method_setImplementation(method, imp)
            }
        }
        log("已允许窗口超出屏幕可见区域")
    }

    private static func log(_ message: String) {
        FileHandle.standardError.write(Data("[screenshot] \(message)\n".utf8))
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
