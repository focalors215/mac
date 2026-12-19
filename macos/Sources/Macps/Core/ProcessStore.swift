import AppKit
import Observation
import SwiftUI

/// 应用的全部界面状态。只在主线程使用；耗时的采集和查询在 `ProcessEngine` actor 上进行。
///
/// 性能要点：
/// - 刷新结果和当前数据相同时不写入属性，避免无意义的视图更新（演示数据、暂停时尤其明显）。
/// - 窗口不在前台时降低刷新频率；窗口被完全遮住或最小化时停止刷新。
@MainActor
@Observable
final class ProcessStore {
    enum LoadState: Equatable {
        case loading
        case ready
        case failed
    }

    // MARK: 数据

    private(set) var loadState: LoadState = .loading
    private(set) var rows: [ProcessRow] = []
    private(set) var counts: [ProcessScope: Int] = [:]
    private(set) var directories: [DirectoryGroup] = []
    private(set) var lastUpdated: Date?
    private(set) var totalMemory: UInt64 = 0
    /// 最近一次快照中的全部进程，按 PID 索引（检查器里查父进程、子进程用）
    private(set) var processesByPID: [UInt32: ProcessItem] = [:]
    private(set) var childrenByPID: [UInt32: [UInt32]] = [:]
    /// 选中后又结束了的进程，保留最后一次的信息，检查器里标成“已结束”
    private(set) var endedProcesses: [UInt32: ProcessItem] = [:]

    // MARK: 界面状态

    var sidebarSelection: SidebarItem? = .scope(.commandLine) {
        didSet { if oldValue != sidebarSelection { queryChanged() } }
    }
    var selection: Set<UInt32> = []
    var searchText = "" {
        didSet { if oldValue != searchText { queryChanged() } }
    }
    var onlyMine = false {
        didSet { if oldValue != onlyMine { queryChanged() } }
    }
    var tree = false {
        didSet { if oldValue != tree { queryChanged(animated: true) } }
    }
    var sortOrder: [KeyPathComparator<ProcessRow>] = [KeyPathComparator(\ProcessRow.cpu, order: .reverse)] {
        didSet { if oldValue != sortOrder { queryChanged() } }
    }
    private(set) var isPaused = false
    /// 每次刷新加一，用来驱动刷新按钮的图标动画
    private(set) var refreshTick = 0
    var feedback: Feedback?
    var quitRequest: QuitRequest?
    /// 递增时让搜索框获得焦点（⌘F）
    private(set) var searchFocusRequest = 0

    // MARK: 设置（设置窗口用 @AppStorage 写入同样的键）

    var refreshInterval: Double {
        let v = UserDefaults.standard.double(forKey: SettingsKey.refreshInterval)
        return v > 0 ? v : 2
    }
    var throttleInBackground: Bool {
        UserDefaults.standard.object(forKey: SettingsKey.throttleInBackground) as? Bool ?? true
    }
    var confirmBeforeQuit: Bool {
        UserDefaults.standard.object(forKey: SettingsKey.confirmBeforeQuit) as? Bool ?? true
    }

    // MARK: 内部

    @ObservationIgnored private var engine: ProcessEngine?
    private let source: ProcessEngine.Source
    @ObservationIgnored private var refreshTask: Task<Void, Never>?
    @ObservationIgnored private var queryTask: Task<Void, Never>?
    @ObservationIgnored private var feedbackTask: Task<Void, Never>?
    @ObservationIgnored private var appIsActive = true
    @ObservationIgnored private var windowVisible = true
    @ObservationIgnored private var observers: [NSObjectProtocol] = []
    private let holdFirstLoad: Bool

    init(options: LaunchOptions = .current) {
        if let demo = options.demo {
            source = .demo(demo)
            Format.homeDirectory = "/Users/demo"
        } else {
            source = .live
        }
        holdFirstLoad = options.demo == "loading"
        if let s = options.sidebar {
            sidebarSelection = s
        } else if !options.isDemo,
                  let raw = UserDefaults.standard.object(forKey: SettingsKey.launchScope) as? Int,
                  let scope = ProcessScope(rawValue: UInt8(clamping: raw)) {
            sidebarSelection = .scope(scope)
        }
        if let s = options.search { searchText = s }
        tree = options.tree
        onlyMine = options.onlyMine
        selection = Set(options.select)
        isPaused = options.paused
        if let f = options.feedback { feedback = Feedback(kind: .success, message: f, isPersistent: true) }
    }

    // MARK: 生命周期

    func start() {
        guard refreshTask == nil else { return }
        observeAppState()
        if engine == nil {
            let scenario: String? = {
                if case .demo(let s) = source { return s }
                return nil
            }()
            // loading 场景用默认演示数据创建引擎，但不完成第一次加载
            let effective: ProcessEngine.Source = scenario == "loading" ? .demo("default") : source
            engine = ProcessEngine(source: effective)
        }
        guard engine != nil else {
            loadState = .failed
            return
        }
        loadState = rows.isEmpty ? .loading : .ready
        if holdFirstLoad { return }
        refreshTask = Task { [weak self] in
            while !Task.isCancelled {
                guard let self else { return }
                // 第一次加载不受“暂停”影响：暂停的是更新，不是让列表一直空着
                if self.shouldRefresh || self.loadState == .loading {
                    await self.refreshNow()
                }
                try? await Task.sleep(for: .seconds(self.effectiveInterval))
            }
        }
    }

    func retry() {
        refreshTask?.cancel()
        refreshTask = nil
        engine = nil
        loadState = .loading
        start()
    }

    private var shouldRefresh: Bool {
        !isPaused && windowVisible && loadState != .failed
    }

    private var effectiveInterval: Double {
        let base = max(refreshInterval, 0.5)
        if !appIsActive && throttleInBackground { return max(base, 10) }
        return base
    }

    private func restartLoop() {
        refreshTask?.cancel()
        refreshTask = nil
        start()
    }

    func refreshNow() async {
        guard let engine else { return }
        let query = currentQuery
        let result = await engine.refresh(query)
        let all = await engine.processes
        totalMemory = await engine.totalMemory
        // 查询条件在等待期间变了：丢弃这次的行，用新条件重新查
        apply(result, all: all, animated: false)
        if query != currentQuery { queryChanged() }
        lastUpdated = Date()
        refreshTick &+= 1
        if loadState != .ready {
            withAnimation(Motion.state) { loadState = .ready }
        }
    }

    func togglePause() {
        withAnimation(Motion.state) { isPaused.toggle() }
        if !isPaused { restartLoop() }
    }

    func intervalChanged() {
        restartLoop()
    }

    // MARK: 查询

    var currentQuery: ProcessQuery {
        var q = ProcessQuery()
        switch sidebarSelection {
        case .scope(let s)?:
            q.scope = s
        case .directory(let path)?:
            q.scope = .all
            q.directory = path
        case nil:
            q.scope = .commandLine
        }
        q.onlyMine = onlyMine
        q.filter = searchText.trimmingCharacters(in: .whitespaces)
        q.tree = tree
        let (key, reverse) = Self.sortKey(for: sortOrder)
        q.sort = key
        q.reverse = reverse
        return q
    }

    /// 把表头的排序状态换算成 Rust 端的排序列和方向。
    static func sortKey(for order: [KeyPathComparator<ProcessRow>]) -> (SortKey, Bool) {
        guard let first = order.first else { return (.cpu, false) }
        let path = first.keyPath
        let key: SortKey =
            path == \ProcessRow.memory as PartialKeyPath<ProcessRow> ? .memory :
            path == \ProcessRow.pid as PartialKeyPath<ProcessRow> ? .pid :
            path == \ProcessRow.name as PartialKeyPath<ProcessRow> ? .name :
            path == \ProcessRow.directory as PartialKeyPath<ProcessRow> ? .directory :
            path == \ProcessRow.runTime as PartialKeyPath<ProcessRow> ? .runTime :
            .cpu
        let descending = first.order == .reverse
        return (key, descending != key.descendingByDefault)
    }

    private func queryChanged(animated: Bool = false) {
        guard let engine, loadState == .ready else { return }
        queryTask?.cancel()
        let query = currentQuery
        queryTask = Task { [weak self] in
            let result = await engine.query(query)
            guard !Task.isCancelled, let self else { return }
            self.apply(result, all: nil, animated: animated)
        }
    }

    private func apply(_ result: QueryResult, all: [ProcessItem]?, animated: Bool) {
        if let all {
            let byPID = Dictionary(all.map { ($0.pid, $0) }, uniquingKeysWith: { a, _ in a })
            // 记住刚刚结束的选中进程
            for pid in selection where byPID[pid] == nil {
                if let old = processesByPID[pid] { endedProcesses[pid] = old }
            }
            endedProcesses = endedProcesses.filter { selection.contains($0.key) }
            if byPID != processesByPID {
                processesByPID = byPID
                var children: [UInt32: [UInt32]] = [:]
                for p in all { if let pp = p.ppid, pp != p.pid { children[pp, default: []].append(p.pid) } }
                childrenByPID = children.mapValues { $0.sorted() }
            }
        }
        let update = {
            if self.rows != result.rows { self.rows = result.rows }
            if self.counts != result.counts { self.counts = result.counts }
            if self.directories != result.directories { self.directories = result.directories }
        }
        if animated {
            withAnimation(Motion.layout, update)
        } else {
            update()
        }
    }

    // MARK: 选中的进程

    func process(_ pid: UInt32) -> ProcessItem? {
        processesByPID[pid] ?? endedProcesses[pid]
    }

    func isEnded(_ pid: UInt32) -> Bool {
        processesByPID[pid] == nil && endedProcesses[pid] != nil
    }

    var selectedProcesses: [ProcessItem] {
        selection.compactMap { process($0) }.sorted { $0.pid < $1.pid }
    }

    /// 从根到该进程的父进程链
    func ancestors(of p: ProcessItem) -> [ProcessItem] {
        var chain: [ProcessItem] = []
        var seen: Set<UInt32> = [p.pid]
        var cur = p.ppid
        while let pid = cur, pid != 0, !seen.contains(pid), let parent = processesByPID[pid], chain.count < 32 {
            chain.append(parent)
            seen.insert(pid)
            cur = parent.ppid
        }
        return chain.reversed()
    }

    func children(of p: ProcessItem) -> [ProcessItem] {
        (childrenByPID[p.pid] ?? []).compactMap { processesByPID[$0] }
    }

    /// 选中某个进程；如果它不在当前列表里，切换到“全部进程”并清除筛选。
    func reveal(_ pid: UInt32) {
        if !rows.contains(where: { $0.id == pid }) {
            searchText = ""
            onlyMine = false
            sidebarSelection = .scope(.all)
        }
        selection = [pid]
    }

    func focusSearch() {
        searchFocusRequest &+= 1
    }

    var title: String {
        switch sidebarSelection {
        case .scope(let s)?: s.title
        case .directory(let path)?: directories.first { $0.path == path }?.displayName
            ?? (path as NSString).lastPathComponent
        case nil: ProcessScope.commandLine.title
        }
    }

    // MARK: 应用状态（节能）

    private func observeAppState() {
        guard observers.isEmpty else { return }
        let nc = NotificationCenter.default
        observers.append(nc.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.appIsActive = true
                // 回到前台立即刷新一次，再按正常频率继续
                self.restartLoop()
            }
        })
        observers.append(nc.addObserver(forName: NSApplication.didResignActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.appIsActive = false }
        })
        observers.append(nc.addObserver(forName: NSWindow.didChangeOcclusionStateNotification, object: nil, queue: .main) { [weak self] note in
            MainActor.assumeIsolated {
                guard let self, let window = note.object as? NSWindow, window.identifier?.rawValue.contains("main") == true else { return }
                let visible = window.occlusionState.contains(.visible)
                let wasVisible = self.windowVisible
                self.windowVisible = visible
                if visible && !wasVisible { self.restartLoop() }
            }
        })
    }

    // MARK: 反馈

    func show(_ feedback: Feedback) {
        feedbackTask?.cancel()
        withAnimation(Motion.overlay) { self.feedback = feedback }
        guard !feedback.isPersistent else { return }
        feedbackTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(feedback.kind == .failure ? 5 : 2.2))
            guard !Task.isCancelled else { return }
            withAnimation(Motion.overlay) { self?.feedback = nil }
        }
    }

    func dismissFeedback() {
        feedbackTask?.cancel()
        withAnimation(Motion.overlay) { feedback = nil }
    }
}

enum SettingsKey {
    static let refreshInterval = "refreshInterval"
    static let throttleInBackground = "throttleInBackground"
    static let confirmBeforeQuit = "confirmBeforeQuit"
    static let launchScope = "launchScope"
}

/// 操作完成后的轻量反馈，显示在窗口底部的浮层里。
struct Feedback: Equatable, Identifiable {
    enum Kind { case success, failure, info }
    let id = UUID()
    var kind: Kind
    var message: String
    var isPersistent = false
}

/// 等待确认的“退出进程”请求。
struct QuitRequest: Identifiable {
    let id = UUID()
    let processes: [ProcessItem]
    /// true：直接发 SIGKILL（只提供“强制退出”）
    let forceOnly: Bool
}
