import Foundation

/// 进程类别，和 Rust 端 `Kind` 一一对应（见 include/macps.h）。
enum ProcessKind: UInt8, Sendable {
    case commandLine = 0
    case app = 1
    case system = 2

    var title: String {
        switch self {
        case .commandLine: String(localized: "命令行")
        case .app: String(localized: "App")
        case .system: String(localized: "系统")
        }
    }
}

/// 一个进程的快照。由 Rust 核心采集，复制成 Swift 值类型后在界面中使用。
struct ProcessItem: Identifiable, Hashable, Sendable {
    let pid: UInt32
    let ppid: UInt32?
    let uid: UInt32?
    let cpu: Double
    let memory: UInt64
    let startTime: Date
    let runTime: Int
    let kind: ProcessKind
    let name: String
    /// 完整命令行；读不到时为空
    let command: String
    let executable: String?
    let cwd: String?
    /// 控制终端，例如 ttys003；后台进程为 nil
    let tty: String?
    let user: String
    let status: String

    var id: UInt32 { pid }
    var isBackground: Bool { tty == nil }
    /// 命令行为空时（没有权限读取）退回到进程名
    var displayCommand: String { command.isEmpty ? name : command }

    /// 所在 App 包的路径（最外层的 .app），用于取 App 图标
    var appBundlePath: String? {
        guard kind == .app, let exe = executable,
              let range = exe.range(of: ".app/") else { return nil }
        return String(exe[..<range.lowerBound]) + ".app"
    }
}

/// 表格中的一行：进程加上树形视图中的层级。
struct ProcessRow: Identifiable, Hashable, Sendable {
    let process: ProcessItem
    let depth: Int

    var id: UInt32 { process.pid }

    // 供表头排序使用的键（真正的排序在 Rust 端完成）
    var name: String { process.name }
    var pid: UInt32 { process.pid }
    var cpu: Double { process.cpu }
    var memory: UInt64 { process.memory }
    var runTime: Int { process.runTime }
    var directory: String { process.cwd ?? "" }
}

/// 三个内置视图，和 Rust 端 `View` 对应。
enum ProcessScope: UInt8, CaseIterable, Identifiable, Codable, Sendable {
    case commandLine = 0
    case background = 1
    case all = 2

    var id: Self { self }

    var title: String {
        switch self {
        case .commandLine: String(localized: "命令行")
        case .background: String(localized: "后台运行")
        case .all: String(localized: "全部进程")
        }
    }

    var symbol: String {
        switch self {
        case .commandLine: Symbol.commandLine
        case .background: Symbol.background
        case .all: Symbol.allProcesses
        }
    }
}

/// 排序列，和 Rust 端 `SortKey` 对应。
enum SortKey: UInt8, Sendable {
    case cpu = 0, memory = 1, pid = 2, name = 3, directory = 4, runTime = 5

    /// 数值类默认从大到小
    var descendingByDefault: Bool {
        switch self {
        case .cpu, .memory, .runTime: true
        case .pid, .name, .directory: false
        }
    }
}

/// 侧边栏选中项：内置视图或某个工作目录。
enum SidebarItem: Hashable, Codable, Sendable {
    case scope(ProcessScope)
    case directory(String)
}

/// 按工作目录汇总的命令行进程。
struct DirectoryGroup: Identifiable, Hashable, Sendable {
    let path: String
    let count: Int
    /// 侧边栏显示的名字；重名时由调用方补上上级目录
    var displayName: String

    var id: String { path }
}

/// 发给 Rust 核心的查询条件。
struct ProcessQuery: Equatable, Sendable {
    var scope: ProcessScope = .commandLine
    var onlyMine = false
    var filter = ""
    var directory: String?
    var sort: SortKey = .cpu
    var reverse = false
    var tree = false
}

/// 一次刷新或查询的结果。
struct QueryResult: Sendable {
    var rows: [ProcessRow]
    var counts: [ProcessScope: Int]
    var directories: [DirectoryGroup]
}
