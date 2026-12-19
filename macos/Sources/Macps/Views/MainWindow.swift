import SwiftUI

/// 主窗口：侧边栏 | 进程表 | 检查器。
///
/// 玻璃材质交给系统：工具栏、侧边栏和检查器在 macOS 26 及以上自动使用 Liquid Glass，
/// 内容区（进程表）保持干净稳定。唯一自定义的玻璃是底部的浮动反馈区。
struct MainWindow: View {
    @Environment(ProcessStore.self) private var store
    @SceneStorage("inspectorShown") private var inspectorShown = true
    @SceneStorage("sidebarVisibility") private var sidebarVisibilityRaw = "all"
    @FocusState private var searchFocused: Bool

    var body: some View {
        @Bindable var store = store
        NavigationSplitView(columnVisibility: sidebarVisibility) {
            SidebarView()
        } detail: {
            ContentArea()
                .overlay(alignment: .bottom) { FloatingStatusBar() }
        }
        .inspector(isPresented: $inspectorShown) {
            InspectorView()
        }
        .navigationTitle(store.title)
        .navigationSubtitle(subtitle)
        .searchable(text: $store.searchText, placement: .toolbar, prompt: Text("名称、命令、目录或 PID"))
        .searchFocused($searchFocused)
        .toolbar { MainToolbar(store: store, inspectorShown: $inspectorShown) }
        .quitConfirmation()
        .frame(minWidth: Metrics.minimumWindow.width, minHeight: Metrics.minimumWindow.height)
        .onChange(of: store.searchFocusRequest) { searchFocused = true }
        .task { store.start() }
        .onAppear(perform: applyLaunchOptions)
    }

    private var sidebarVisibility: Binding<NavigationSplitViewVisibility> {
        Binding {
            sidebarVisibilityRaw == "detailOnly" ? .detailOnly : .all
        } set: { value in
            sidebarVisibilityRaw = value == .detailOnly ? "detailOnly" : "all"
        }
    }

    private var subtitle: String {
        switch store.loadState {
        case .loading: return String(localized: "正在读取…")
        case .failed: return String(localized: "无法读取进程")
        case .ready:
            let count = String(localized: "\(store.rows.count) 个进程")
            return store.isPaused ? String(localized: "\(count) · 已暂停") : count
        }
    }

    private func applyLaunchOptions() {
        let options = LaunchOptions.current
        guard options.isDemo else { return }
        if options.sidebarHidden { sidebarVisibilityRaw = "detailOnly" }
        inspectorShown = !options.inspectorHidden
    }
}

/// 中间的内容区：根据加载状态显示进程表或对应的空状态。
private struct ContentArea: View {
    @Environment(ProcessStore.self) private var store

    var body: some View {
        ZStack {
            switch store.loadState {
            case .loading:
                LoadingState()
            case .failed:
                ContentUnavailableView {
                    Label("无法读取进程信息", systemImage: "exclamationmark.triangle")
                } description: {
                    Text("macps 没能访问系统的进程列表。可以稍后重试；如果问题一直存在，请重新启动 macps。")
                } actions: {
                    Button("重试") { store.retry() }
                        .keyboardShortcut(.defaultAction)
                }
            case .ready:
                ProcessTable()
                    .overlay {
                        if store.rows.isEmpty { EmptyState() }
                    }
            }
        }
        // 撑满内容区：底部的浮动反馈区按内容区定位，不能跟着加载指示器缩成一小块
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .animation(Motion.state, value: store.loadState)
    }
}

/// 第一次加载。短暂加载时不显示任何东西，避免闪一下。
private struct LoadingState: View {
    @State private var visible = false

    var body: some View {
        ProgressView()
            .controlSize(.small)
            .opacity(visible ? 1 : 0)
            .task {
                try? await Task.sleep(for: .milliseconds(400))
                withAnimation(Motion.state) { visible = true }
            }
            .accessibilityLabel(Text("正在读取进程"))
    }
}

/// 列表为空时，根据原因给出说明和下一步操作。
private struct EmptyState: View {
    @Environment(ProcessStore.self) private var store

    var body: some View {
        if !store.searchText.isEmpty {
            ContentUnavailableView.search(text: store.searchText)
        } else {
            switch store.sidebarSelection {
            case .directory?:
                ContentUnavailableView {
                    Label("这个目录里的进程都已结束", systemImage: "folder.badge.minus")
                } actions: {
                    Button("显示全部命令行进程") { store.sidebarSelection = .scope(.commandLine) }
                }
            case .scope(.background)?:
                ContentUnavailableView {
                    Label("没有后台命令行进程", systemImage: Symbol.background)
                } description: {
                    Text("关掉终端后仍在运行的命令行程序，例如开发服务器、数据库和隧道，会显示在这里。")
                }
            default:
                ContentUnavailableView {
                    Label("没有命令行进程", systemImage: Symbol.commandLine)
                } description: {
                    Text(store.onlyMine ? "当前用户没有正在运行的命令行进程。" : "没有正在运行的命令行进程。")
                } actions: {
                    if store.onlyMine {
                        Button("显示所有用户的进程") { store.onlyMine = false }
                    } else {
                        Button("查看全部进程") { store.sidebarSelection = .scope(.all) }
                    }
                }
            }
        }
    }
}

/// 工具栏。按功能分组：筛选（仅我的、树形） | 刷新（暂停、立即刷新） | 检查器。
private struct MainToolbar: ToolbarContent {
    @Bindable var store: ProcessStore
    @Binding var inspectorShown: Bool

    var body: some ToolbarContent {
        ToolbarItemGroup {
            Toggle(isOn: $store.onlyMine) {
                Label("仅我的进程", systemImage: store.onlyMine ? Symbol.mineOn : Symbol.mine)
            }
            .help(Text("只显示当前用户的进程"))

            Toggle(isOn: $store.tree) {
                Label("树形显示", systemImage: Symbol.tree)
            }
            .help(Text("按父子关系缩进显示"))
        }

        ToolbarSpacer(.fixed)

        ToolbarItemGroup {
            Button {
                store.togglePause()
            } label: {
                Label(store.isPaused ? "继续自动刷新" : "暂停自动刷新",
                      systemImage: store.isPaused ? Symbol.resume : Symbol.pause)
                    .contentTransition(.symbolEffect(.replace))
            }
            .help(store.isPaused ? Text("继续自动刷新") : Text("暂停自动刷新"))

            Button {
                Task { await store.refreshNow() }
            } label: {
                Label("立即刷新", systemImage: Symbol.refresh)
                    .symbolEffect(.rotate, value: store.refreshTick)
            }
            .help(Text("立即刷新（⌘R）"))
        }

        ToolbarSpacer(.fixed)

        ToolbarItem {
            Button {
                withAnimation(Motion.layout) { inspectorShown.toggle() }
            } label: {
                Label("检查器", systemImage: Symbol.inspector)
            }
            .help(inspectorShown ? Text("隐藏检查器") : Text("显示检查器"))
        }
    }
}

// MARK: - 退出确认

private struct QuitConfirmation: ViewModifier {
    @Environment(ProcessStore.self) private var store

    func body(content: Content) -> some View {
        content.alert(
            title,
            isPresented: Binding(
                get: { store.quitRequest != nil },
                set: { if !$0 { store.quitRequest = nil } }
            ),
            presenting: store.quitRequest
        ) { request in
            if request.forceOnly {
                Button("强制退出", role: .destructive) { store.quit(request.processes, force: true) }
                    .keyboardShortcut(.defaultAction)
            } else {
                Button("退出") { store.quit(request.processes, force: false) }
                    .keyboardShortcut(.defaultAction)
                Button("强制退出", role: .destructive) { store.quit(request.processes, force: true) }
            }
            Button("取消", role: .cancel) { store.quitRequest = nil }
        } message: { request in
            Text(message(for: request))
        }
    }

    private var title: Text {
        guard let request = store.quitRequest else { return Text("") }
        let n = request.processes.count
        if n == 1 {
            let name = request.processes[0].name
            return request.forceOnly ? Text("要强制退出“\(name)”吗？") : Text("要退出“\(name)”吗？")
        }
        return request.forceOnly ? Text("要强制退出 \(n) 个进程吗？") : Text("要退出 \(n) 个进程吗？")
    }

    private func message(for request: QuitRequest) -> String {
        var lines: [String] = []
        if request.processes.count == 1, let cwd = request.processes[0].cwd {
            lines.append(String(localized: "PID \(String(request.processes[0].pid)) · \(Format.path(cwd))"))
        }
        lines.append(request.forceOnly
            ? String(localized: "强制退出会立即终止进程，未保存的数据会丢失。")
            : String(localized: "“退出”会请求进程正常结束；如果它没有响应，可以选择“强制退出”。"))
        return lines.joined(separator: "\n\n")
    }
}

extension View {
    func quitConfirmation() -> some View {
        modifier(QuitConfirmation())
    }
}
