import SwiftUI

/// 右侧检查器：单个进程的详情、多选摘要或空状态。
struct InspectorView: View {
    @Environment(ProcessStore.self) private var store

    var body: some View {
        let selected = store.selectedProcesses
        Group {
            switch selected.count {
            case 0 where store.loadState != .ready:
                // 加载中或读取失败时，内容区已经在说明情况，检查器保持安静
                Color.clear
            case 0:
                ContentUnavailableView {
                    Label("未选择进程", systemImage: "cursorarrow.rays")
                } description: {
                    Text("选择一个进程，查看它的工作目录、命令和进程链。")
                }
            case 1:
                ProcessDetail(process: selected[0], ended: store.isEnded(selected[0].pid))
                    .id(selected[0].pid)
            default:
                MultiSelectionDetail(processes: selected)
            }
        }
        .animation(Motion.state, value: selected.map(\.pid))
        .inspectorColumnWidth(
            min: Metrics.inspectorWidth.min,
            ideal: Metrics.inspectorWidth.ideal,
            max: Metrics.inspectorWidth.max
        )
    }
}

// MARK: - 单个进程

private struct ProcessDetail: View {
    @Environment(ProcessStore.self) private var store
    let process: ProcessItem
    let ended: Bool

    var body: some View {
        Form {
            Section {
                WorkingDirectorySection(process: process)
            } header: {
                InspectorHeader(process: process, ended: ended)
            }

            Section {
                CommandBlock(command: process.displayCommand)
            } header: {
                SectionHeader(title: "命令") {
                    Button("拷贝命令", systemImage: Symbol.copy) {
                        store.copyCommands(of: [process])
                    }
                }
            }

            Section("资源") {
                LabeledContent("CPU") {
                    Text("\(Format.cpu(process.cpu))%")
                        .monospacedDigit()
                        .foregroundStyle(Palette.cpu(process.cpu) ?? .primary)
                        .contentTransition(.numericText(value: process.cpu))
                        .animation(Motion.state, value: process.cpu)
                }
                LabeledContent("内存") {
                    Text(memoryText)
                        .monospacedDigit()
                        .contentTransition(.numericText(value: Double(process.memory)))
                        .animation(Motion.state, value: process.memory)
                }
                LabeledContent("运行时长", value: Format.duration(process.runTime))
                LabeledContent("启动时间", value: Format.date(process.startTime))
            }

            Section("进程") {
                LabeledContent("状态", value: ended ? String(localized: "已结束") : Format.status(process.status))
                LabeledContent("终端") {
                    Text(process.tty ?? String(localized: "无（后台运行）"))
                }
                LabeledContent("用户") {
                    Text(process.uid.map { "\(process.user)（\($0)）" } ?? process.user)
                }
                LabeledContent("类别", value: process.kind.title)
                if let exe = process.executable {
                    LabeledContent("可执行文件") {
                        HStack(spacing: Spacing.xs) {
                            Text(Format.path(exe))
                                .font(Typography.code)
                                .lineLimit(2)
                                .truncationMode(.head)
                                .multilineTextAlignment(.trailing)
                                .textSelection(.enabled)
                            Button("在访达中显示", systemImage: "arrow.forward.circle.fill") {
                                store.revealInFinder(exe)
                            }
                            .labelStyle(.iconOnly)
                            .buttonStyle(.borderless)
                            .foregroundStyle(.secondary)
                            .help(Text("在访达中显示"))
                        }
                    }
                }
            }

            ProcessLineageSection(process: process)

            Section {
                HStack(spacing: Spacing.m) {
                    Button("退出进程…") { store.requestQuit([process], force: false) }
                    Button("强制退出…", role: .destructive) { store.requestQuit([process], force: true) }
                    Spacer(minLength: 0)
                }
                .disabled(ended)
            }
        }
        .formStyle(.grouped)
        .contextMenu { ProcessMenu(processes: [process]) }
    }

    private var memoryText: String {
        let fraction = store.totalMemory > 0 ? Double(process.memory) / Double(store.totalMemory) : 0
        return "\(Format.memory(process.memory))（\(Format.percent(fraction))）"
    }
}

/// 检查器顶部：图标、名称、PID 和运行方式。
private struct InspectorHeader: View {
    let process: ProcessItem
    let ended: Bool

    var body: some View {
        HStack(alignment: .center, spacing: Spacing.l) {
            ProcessIcon(process: process, size: Metrics.inspectorIcon)
                .saturation(ended ? 0 : 1)
                .opacity(ended ? 0.6 : 1)
            VStack(alignment: .leading, spacing: Spacing.xxs) {
                Text(process.name)
                    .font(Typography.inspectorTitle)
                    .foregroundStyle(.primary)
                    .lineLimit(2)
                    .textSelection(.enabled)
                Text(subtitle)
                    .font(Typography.inspectorSubtitle)
                    .foregroundStyle(ended ? AnyShapeStyle(Palette.failure) : AnyShapeStyle(.secondary))
                    .monospacedDigit()
            }
        }
        .textCase(nil)
        .padding(.bottom, Spacing.m)
        .accessibilityElement(children: .combine)
    }

    private var subtitle: String {
        let way = process.isBackground ? String(localized: "后台运行") : String(localized: "终端 \(process.tty ?? "")")
        return ended
            ? String(localized: "PID \(String(process.pid)) · 已结束")
            : "PID \(process.pid) · \(way)"
    }
}

private struct WorkingDirectorySection: View {
    @Environment(ProcessStore.self) private var store
    let process: ProcessItem

    var body: some View {
        if let cwd = process.cwd {
            VStack(alignment: .leading, spacing: Spacing.m) {
                Label {
                    Text(Format.path(cwd))
                        .font(Typography.path)
                        .textSelection(.enabled)
                        .fixedSize(horizontal: false, vertical: true)
                } icon: {
                    Image(systemName: Symbol.folder)
                        .symbolVariant(.fill)
                        .foregroundStyle(Palette.folder)
                }
                HStack(spacing: Spacing.s) {
                    Button("访达", systemImage: Symbol.finder) { store.openInFinder(cwd) }
                        .help(Text("在访达中打开"))
                    Button("终端", systemImage: Symbol.terminal) { store.openInTerminal(cwd) }
                        .help(Text("在“终端”中打开"))
                    Button("拷贝", systemImage: Symbol.copy) { store.copy(cwd, what: String(localized: "路径")) }
                        .help(Text("拷贝完整路径"))
                }
                .controlSize(.small)
            }
            .padding(.vertical, Spacing.xxs)
        } else {
            Label {
                VStack(alignment: .leading, spacing: Spacing.xxs) {
                    Text("无法读取工作目录")
                    Text("macOS 只允许读取自己的进程的工作目录。查看其他用户的进程需要以 root 身份运行 macps。")
                        .font(.callout)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
            } icon: {
                Image(systemName: Symbol.lock)
                    .foregroundStyle(.secondary)
            }
        }
    }
}

/// 命令行：等宽字体，可选择，超长时在固定高度内滚动。
private struct CommandBlock: View {
    let command: String

    var body: some View {
        ScrollView(.vertical) {
            Text(command)
                .font(Typography.code)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: Metrics.commandMaxHeight)
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// 父进程链和子进程，可点击跳转。
private struct ProcessLineageSection: View {
    @Environment(ProcessStore.self) private var store
    let process: ProcessItem

    var body: some View {
        let ancestors = store.ancestors(of: process)
        let children = store.children(of: process)
        if !ancestors.isEmpty {
            Section("进程链") {
                ForEach(Array(ancestors.enumerated()), id: \.element.pid) { depth, p in
                    LineageRow(process: p, depth: depth, isCurrent: false)
                }
                LineageRow(process: process, depth: ancestors.count, isCurrent: true)
            }
        }
        if !children.isEmpty {
            Section("子进程（\(children.count)）") {
                ForEach(children.prefix(12)) { child in
                    LineageRow(process: child, depth: 0, isCurrent: false, showsDirectory: true)
                }
                if children.count > 12 {
                    Text("以及另外 \(children.count - 12) 个")
                        .foregroundStyle(.secondary)
                }
            }
        }
    }
}

private struct LineageRow: View {
    @Environment(ProcessStore.self) private var store
    let process: ProcessItem
    let depth: Int
    let isCurrent: Bool
    var showsDirectory = false

    var body: some View {
        Button {
            store.reveal(process.pid)
        } label: {
            HStack(spacing: Spacing.s) {
                if depth > 0 {
                    Image(systemName: Symbol.child)
                        .font(.caption)
                        .foregroundStyle(.tertiary)
                        .padding(.leading, CGFloat(depth - 1) * Metrics.treeIndent)
                }
                ProcessIcon(process: process)
                Text(process.name)
                    .fontWeight(isCurrent ? .semibold : .regular)
                    .lineLimit(1)
                Text(verbatim: String(process.pid))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                Spacer(minLength: Spacing.m)
                if showsDirectory, let cwd = process.cwd {
                    Text(Format.path(cwd))
                        .font(.caption.monospaced())
                        .foregroundStyle(.tertiary)
                        .lineLimit(1)
                        .truncationMode(.head)
                }
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .disabled(isCurrent)
        .help(isCurrent ? Text("") : Text("在列表中选中“\(process.name)”"))
    }
}

/// Section 标题，右侧带一个小的图标按钮。
private struct SectionHeader<Accessory: View>: View {
    let title: LocalizedStringKey
    @ViewBuilder var accessory: Accessory

    var body: some View {
        HStack {
            Text(title)
            Spacer()
            accessory
                .labelStyle(.iconOnly)
                .buttonStyle(.borderless)
                .controlSize(.small)
        }
    }
}

// MARK: - 多选

private struct MultiSelectionDetail: View {
    @Environment(ProcessStore.self) private var store
    let processes: [ProcessItem]

    var body: some View {
        Form {
            Section {
                ForEach(processes.prefix(10)) { p in
                    HStack(spacing: Spacing.s) {
                        ProcessIcon(process: p)
                        Text(p.name).lineLimit(1)
                        Spacer()
                        Text(Format.cpu(p.cpu) + "%")
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                    }
                }
                if processes.count > 10 {
                    Text("以及另外 \(processes.count - 10) 个")
                        .foregroundStyle(.secondary)
                }
            } header: {
                VStack(alignment: .leading, spacing: Spacing.xxs) {
                    Text("已选择 \(processes.count) 个进程")
                        .font(Typography.inspectorTitle)
                        .foregroundStyle(.primary)
                    Text("合计 CPU \(Format.cpu(processes.reduce(0) { $0 + $1.cpu }))% · 内存 \(Format.memory(processes.reduce(0) { $0 + $1.memory }))")
                        .font(Typography.inspectorSubtitle)
                        .foregroundStyle(.secondary)
                        .monospacedDigit()
                }
                .textCase(nil)
                .padding(.bottom, Spacing.m)
            }

            Section {
                HStack(spacing: Spacing.m) {
                    Button("拷贝工作目录", systemImage: Symbol.folder) { store.copyDirectories(of: processes) }
                        .disabled(processes.allSatisfy { $0.cwd == nil })
                    Button("拷贝命令", systemImage: Symbol.copy) { store.copyCommands(of: processes) }
                    Spacer(minLength: 0)
                }
                .controlSize(.small)
            }

            Section {
                HStack(spacing: Spacing.m) {
                    Button("退出 \(processes.count) 个进程…") { store.requestQuit(processes, force: false) }
                    Button("强制退出…", role: .destructive) { store.requestQuit(processes, force: true) }
                    Spacer(minLength: 0)
                }
            }
        }
        .formStyle(.grouped)
    }
}
