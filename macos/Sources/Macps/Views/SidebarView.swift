import SwiftUI

/// 侧边栏：三个内置视图 + 按工作目录自动分组。
///
/// “工作目录”分组是 macps 的特色：不用搜索，就能看到每个项目目录里
/// 正在运行哪些命令行进程。
struct SidebarView: View {
    @Environment(ProcessStore.self) private var store

    var body: some View {
        @Bindable var store = store
        List(selection: $store.sidebarSelection) {
            Section {
                ForEach(ProcessScope.allCases) { scope in
                    Label(scope.title, systemImage: scope.symbol)
                        .badge(store.counts[scope] ?? 0)
                        .tag(SidebarItem.scope(scope))
                }
            }

            if !store.directories.isEmpty {
                Section("工作目录") {
                    ForEach(store.directories) { dir in
                        DirectoryRow(directory: dir)
                            .tag(SidebarItem.directory(dir.path))
                    }
                }
            }
        }
        .listStyle(.sidebar)
        .animation(Motion.layout, value: store.directories.map(\.path))
        .navigationSplitViewColumnWidth(
            min: Metrics.sidebarWidth.min,
            ideal: Metrics.sidebarWidth.ideal,
            max: Metrics.sidebarWidth.max
        )
    }
}

private struct DirectoryRow: View {
    @Environment(ProcessStore.self) private var store
    let directory: DirectoryGroup

    private var isHome: Bool { directory.path == Format.homeDirectory }

    var body: some View {
        Label {
            // 和访达一样，主目录不显示成“~”，而是给它一个名字
            Text(isHome ? String(localized: "主目录") : directory.displayName)
                .lineLimit(1)
                .truncationMode(.middle)
        } icon: {
            Image(systemName: isHome ? "house" : Symbol.folder)
        }
        .badge(directory.count)
        .help(Format.path(directory.path))
        .contextMenu {
            Button("在访达中打开", systemImage: Symbol.finder) { store.openInFinder(directory.path) }
            Button("在终端中打开", systemImage: Symbol.terminal) { store.openInTerminal(directory.path) }
            Divider()
            Button("拷贝路径", systemImage: Symbol.copy) { store.copy(directory.path, what: String(localized: "路径")) }
        }
        .accessibilityLabel(Text("\(Format.path(directory.path))，\(directory.count) 个进程"))
    }
}
