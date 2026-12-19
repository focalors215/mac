import SwiftUI

/// 进程表。原生 Table：表头排序、列宽调整、右键表头显示/隐藏列（配置随窗口保存）、
/// 多选、右键菜单、双击打开工作目录、⌫ 退出进程、⌘C 拷贝、拖到访达或终端。
struct ProcessTable: View {
    @Environment(ProcessStore.self) private var store
    @SceneStorage("processTableColumns") private var columns = TableColumnCustomization<ProcessRow>()

    var body: some View {
        @Bindable var store = store
        Table(
            of: ProcessRow.self,
            selection: $store.selection,
            sortOrder: $store.sortOrder,
            columnCustomization: $columns
        ) {
            TableColumn("名称", value: \.name) { row in
                NameCell(row: row)
            }
            .width(min: 120, ideal: 180)
            .customizationID("name")
            .disabledCustomizationBehavior(.visibility)

            TableColumn("工作目录", value: \.directory) { row in
                if let cwd = row.process.cwd {
                    DirectoryLabel(path: cwd)
                } else {
                    Text(verbatim: "—")
                        .foregroundStyle(.tertiary)
                        .help(Text("读取不到。其他用户的进程需要以 root 身份运行 macps 才能查看。"))
                }
            }
            .width(min: 140, ideal: 230)
            .customizationID("directory")

            TableColumn("PID", value: \.pid) { row in
                Text(verbatim: String(row.pid))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
            .width(min: 44, ideal: 50, max: 80)
            .customizationID("pid")

            TableColumn("% CPU", value: \.cpu) { row in
                CPUCell(value: row.cpu)
            }
            .width(min: 48, ideal: 54, max: 88)
            .customizationID("cpu")

            TableColumn("内存", value: \.memory) { row in
                Text(Format.memory(row.memory))
                    .monospacedDigit()
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
            .width(min: 60, ideal: 68, max: 110)
            .customizationID("memory")

            TableColumn("运行时长", value: \.runTime) { row in
                Text(Format.shortDuration(row.runTime))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
            .width(min: 64, ideal: 74, max: 140)
            .customizationID("runTime")

            TableColumn("终端") { row in
                TerminalCell(tty: row.process.tty)
            }
            .width(min: 48, ideal: 56, max: 100)
            .customizationID("tty")

            TableColumn("用户") { row in
                Text(row.process.user)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            .width(min: 50, ideal: 76, max: 140)
            .customizationID("user")
            .defaultVisibility(.hidden)

            TableColumn("命令") { row in
                Text(row.process.displayCommand)
                    .font(Typography.tableMono)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            .width(min: 120, ideal: 320)
            .customizationID("command")
            // 命令完整显示在检查器里；表格默认把宽度留给名称和工作目录，需要时右键表头打开
            .defaultVisibility(.hidden)
        } rows: {
            ForEach(store.rows) { row in
                TableRow(row)
                    .itemProvider {
                        // 拖到访达或终端：提供工作目录
                        guard let cwd = row.process.cwd else { return nil }
                        return NSItemProvider(object: URL(fileURLWithPath: cwd, isDirectory: true) as NSURL)
                    }
            }
        }
        // 没有行时关掉斑马纹，空状态说明不会压在条纹上
        .alternatingRowBackgrounds(store.rows.isEmpty ? .disabled : .enabled)
        .contextMenu(forSelectionType: UInt32.self) { ids in
            ProcessMenu(processes: ids.compactMap { store.process($0) }.sorted { $0.pid < $1.pid })
        } primaryAction: { ids in
            // 双击 / 回车：在访达中打开工作目录
            if let p = ids.compactMap({ store.process($0) }).first, let cwd = p.cwd {
                store.openInFinder(cwd)
            }
        }
        .onDeleteCommand {
            store.requestQuit(store.selectedProcesses, force: false)
        }
        .onCopyCommand {
            let selected = store.selectedProcesses
            guard !selected.isEmpty else { return [] }
            store.copySummary(of: selected)
            return []
        }
        .onExitCommand {
            if !store.searchText.isEmpty {
                store.searchText = ""
            } else {
                store.selection = []
            }
        }
        .accessibilityLabel(Text("进程列表"))
    }
}

private struct NameCell: View {
    let row: ProcessRow

    var body: some View {
        HStack(spacing: Spacing.s) {
            if row.depth > 0 {
                Image(systemName: Symbol.child)
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
                    .padding(.leading, CGFloat(row.depth - 1) * Metrics.treeIndent)
            }
            ProcessIcon(process: row.process)
            Text(row.process.name)
                .lineLimit(1)
                .truncationMode(.middle)
                .foregroundStyle(row.process.kind == .system ? .secondary : .primary)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct CPUCell: View {
    let value: Double

    var body: some View {
        Text(Format.cpu(value))
            .monospacedDigit()
            .fontWeight(value >= 50 ? .semibold : .regular)
            .foregroundStyle(Palette.cpu(value) ?? .primary)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .accessibilityLabel(Text("CPU \(Format.cpu(value))%"))
    }
}

private struct TerminalCell: View {
    let tty: String?

    var body: some View {
        if let tty {
            Text(tty)
                .font(Typography.tableMono)
                .lineLimit(1)
        } else {
            Text("后台")
                .foregroundStyle(.tertiary)
                .help(Text("没有控制终端：关掉终端窗口后仍会继续运行"))
        }
    }
}

/// 进程的右键菜单（表格和检查器共用）。
struct ProcessMenu: View {
    @Environment(ProcessStore.self) private var store
    let processes: [ProcessItem]

    private var directory: String? {
        processes.count == 1 ? processes[0].cwd : nil
    }

    var body: some View {
        if !processes.isEmpty {
            if let directory {
                Button("在访达中打开工作目录", systemImage: Symbol.finder) { store.openInFinder(directory) }
                Button("在终端中打开工作目录", systemImage: Symbol.terminal) { store.openInTerminal(directory) }
                Divider()
            }
            Button("拷贝工作目录", systemImage: Symbol.copy) { store.copyDirectories(of: processes) }
                .disabled(processes.allSatisfy { $0.cwd == nil })
            Button("拷贝命令") { store.copyCommands(of: processes) }
            Button("拷贝 PID") {
                store.copy(processes.map { String($0.pid) }.joined(separator: " "), what: "PID")
            }
            if processes.count == 1, let exe = processes[0].executable {
                Divider()
                Button("在访达中显示可执行文件", systemImage: Symbol.reveal) { store.revealInFinder(exe) }
            }
            Divider()
            Button(processes.count == 1 ? "退出进程…" : "退出 \(processes.count) 个进程…", systemImage: Symbol.quit) {
                store.requestQuit(processes, force: false)
            }
            Button(processes.count == 1 ? "强制退出…" : "强制退出 \(processes.count) 个进程…", systemImage: Symbol.forceQuit) {
                store.requestQuit(processes, force: true)
            }
        }
    }
}
