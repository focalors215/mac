import AppKit
import UniformTypeIdentifiers

/// 进程图标：App 用它自己的图标；命令行程序用系统的“Unix 可执行文件”图标，
/// 和访达里看到的一致。按路径缓存，同一个 App 只读取一次。
@MainActor
enum IconProvider {
    private static var cache: [String: NSImage] = [:]
    private static let executableIcon = NSWorkspace.shared.icon(for: .unixExecutable)

    static func icon(for process: ProcessItem) -> NSImage? {
        guard let bundle = process.appBundlePath else {
            return process.kind == .system ? nil : executableIcon
        }
        if let cached = cache[bundle] { return cached }
        let image = NSWorkspace.shared.icon(forFile: bundle)
        cache[bundle] = image
        return image
    }
}
