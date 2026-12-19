import SwiftUI

/// 菜单栏命令。快捷键尽量沿用 macOS 习惯：
/// ⌘1/2/3 切换视图（同访达的显示方式），⌘F 搜索，⌘R 刷新，
/// ⌘⌫ 退出进程，⌘O 打开工作目录，⌥⌘C 拷贝路径（同访达）。
struct AppCommands: Commands {
    let store: ProcessStore

    var body: some Commands {
        SidebarCommands()
        InspectorCommands()
        ToolbarCommands()

        CommandGroup(after: .textEditing) {
            Button("查找进程") { store.focusSearch() }
                .keyboardShortcut("f")
        }

        CommandGroup(after: .sidebar) {
            ForEach(Array(ProcessScope.allCases.enumerated()), id: \.element) { index, scope in
                Button(scope.title) { store.sidebarSelection = .scope(scope) }
                    .keyboardShortcut(KeyEquivalent(Character(String(index + 1))))
            }
            Divider()
            Toggle("以树形显示", isOn: Binding(get: { store.tree }, set: { store.tree = $0 }))
                .keyboardShortcut("t", modifiers: [.command, .option])
            Toggle("仅显示我的进程", isOn: Binding(get: { store.onlyMine }, set: { store.onlyMine = $0 }))
                .keyboardShortcut("m", modifiers: [.command, .control])
            Divider()
        }

        CommandMenu("进程") {
            let selected = store.selectedProcesses
            let single = selected.count == 1 ? selected.first : nil

            Button("立即刷新") { Task { await store.refreshNow() } }
                .keyboardShortcut("r")
            Button(store.isPaused ? "继续自动刷新" : "暂停自动刷新") { store.togglePause() }
                .keyboardShortcut("p", modifiers: [.command, .option])

            Divider()

            Button("在访达中打开工作目录") { if let c = single?.cwd { store.openInFinder(c) } }
                .keyboardShortcut("o")
                .disabled(single?.cwd == nil)
            Button("在终端中打开工作目录") { if let c = single?.cwd { store.openInTerminal(c) } }
                .keyboardShortcut("o", modifiers: [.command, .option])
                .disabled(single?.cwd == nil)
            Button("拷贝工作目录") { store.copyDirectories(of: selected) }
                .keyboardShortcut("c", modifiers: [.command, .option])
                .disabled(selected.allSatisfy { $0.cwd == nil })
            Button("拷贝命令") { store.copyCommands(of: selected) }
                .keyboardShortcut("c", modifiers: [.command, .shift])
                .disabled(selected.isEmpty)

            Divider()

            Button(selected.count > 1 ? "退出 \(selected.count) 个进程…" : "退出进程…") {
                store.requestQuit(selected, force: false)
            }
            .keyboardShortcut(.delete)
            .disabled(selected.isEmpty)
            Button("强制退出…") { store.requestQuit(selected, force: true) }
                .keyboardShortcut(.delete, modifiers: [.command, .option])
                .disabled(selected.isEmpty)
        }
    }
}
