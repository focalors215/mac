import Foundation
import MacpsCore

/// Rust 核心的 Swift 封装。
///
/// Rust 引擎不是线程安全的，所以由这个 actor 独占：所有调用都在 actor 的
/// 执行器上串行进行，不会占用主线程。每次刷新时把 C 字符串复制成 Swift 值，
/// 之后的查询（搜索、排序、切换视图）只传回下标，不再复制字符串。
actor ProcessEngine {
    enum Source: Sendable {
        case live
        case demo(String)
    }

    private let handle: OpaquePointer
    private(set) var processes: [ProcessItem] = []
    private(set) var totalMemory: UInt64 = 0
    private(set) var myUID: UInt32 = 0

    /// 创建失败（例如无法访问系统进程信息）时返回 nil。
    init?(source: Source) {
        let raw: OpaquePointer?
        switch source {
        case .live:
            raw = macps_engine_new()
        case .demo(let scenario):
            raw = scenario.withCString { macps_engine_new_demo($0) }
        }
        guard let raw else { return nil }
        handle = raw
    }

    deinit {
        macps_engine_free(handle)
    }

    /// 重新采集进程并按条件查询。
    func refresh(_ query: ProcessQuery) -> QueryResult {
        let snapshot = macps_engine_refresh(handle)
        totalMemory = snapshot.total_memory
        myUID = snapshot.my_uid
        var list: [ProcessItem] = []
        list.reserveCapacity(snapshot.len)
        if let base = snapshot.items {
            for i in 0..<snapshot.len {
                list.append(ProcessItem(base[i]))
            }
        }
        processes = list
        return self.query(query)
    }

    /// 按条件过滤、排序最近一次的快照。
    func query(_ q: ProcessQuery) -> QueryResult {
        let result: MacpsRows = withOptionalCString(q.filter.isEmpty ? nil : q.filter) { filter in
            withOptionalCString(q.directory) { cwd in
                var cq = MacpsQuery(
                    view: q.scope.rawValue,
                    only_mine: q.onlyMine,
                    filter: filter,
                    cwd: cwd,
                    sort: q.sort.rawValue,
                    reverse: q.reverse,
                    tree: q.tree
                )
                return macps_engine_query(handle, &cq)
            }
        }
        var rows: [ProcessRow] = []
        rows.reserveCapacity(result.len)
        if let base = result.items {
            for i in 0..<result.len {
                let r = base[i]
                let index = Int(r.index)
                guard index < processes.count else { continue }
                rows.append(ProcessRow(process: processes[index], depth: Int(r.depth)))
            }
        }
        let counts: [ProcessScope: Int] = [
            .commandLine: result.counts.0,
            .background: result.counts.1,
            .all: result.counts.2,
        ]
        return QueryResult(rows: rows, counts: counts, directories: directories(onlyMine: q.onlyMine))
    }

    private func directories(onlyMine: Bool) -> [DirectoryGroup] {
        let raw = macps_engine_directories(handle, onlyMine)
        var groups: [DirectoryGroup] = []
        if let base = raw.items {
            for i in 0..<raw.len {
                let path = String(cString: base[i].path)
                groups.append(DirectoryGroup(path: path, count: Int(base[i].count), displayName: ""))
            }
        }
        return DirectoryGroup.disambiguated(groups)
    }
}

/// 结束进程。成功返回 nil，失败返回 errno。
func sendSignal(to pid: UInt32, force: Bool) -> Int32? {
    let code = macps_kill(pid, force)
    return code == 0 ? nil : code
}

private func withOptionalCString<R>(_ string: String?, _ body: (UnsafePointer<CChar>?) -> R) -> R {
    if let string {
        return string.withCString { body($0) }
    }
    return body(nil)
}

private extension ProcessItem {
    init(_ p: MacpsProcess) {
        func str(_ ptr: UnsafePointer<CChar>?) -> String? {
            ptr.map { String(cString: $0) }
        }
        self.init(
            pid: p.pid,
            ppid: p.ppid >= 0 ? UInt32(p.ppid) : nil,
            uid: p.uid >= 0 ? UInt32(p.uid) : nil,
            cpu: Double(p.cpu),
            memory: p.memory,
            startTime: Date(timeIntervalSince1970: TimeInterval(p.start_time)),
            runTime: Int(clamping: p.run_time),
            kind: ProcessKind(rawValue: p.kind) ?? .commandLine,
            name: str(p.name) ?? "",
            command: str(p.command) ?? "",
            executable: str(p.executable),
            cwd: str(p.cwd),
            tty: str(p.tty),
            user: str(p.user) ?? "",
            status: str(p.status) ?? ""
        )
    }
}

extension DirectoryGroup {
    /// 侧边栏只显示目录名；重名时往上补一级，例如 “api” → “orders/api”。
    static func disambiguated(_ groups: [DirectoryGroup]) -> [DirectoryGroup] {
        func components(_ path: String) -> [String] {
            Format.path(path).split(separator: "/").map(String.init)
        }
        let names = groups.map { components($0.path).last ?? "/" }
        var counts: [String: Int] = [:]
        names.forEach { counts[$0, default: 0] += 1 }
        return zip(groups, names).map { group, name in
            var g = group
            let parts = components(group.path)
            if (counts[name] ?? 0) > 1, parts.count >= 2 {
                g.displayName = parts.suffix(2).joined(separator: "/")
            } else {
                g.displayName = parts.isEmpty ? "/" : name
            }
            return g
        }
    }
}
