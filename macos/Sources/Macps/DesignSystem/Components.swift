import SwiftUI

/// 进程图标：App 图标 / Unix 可执行文件图标 / 系统进程的齿轮符号。
struct ProcessIcon: View {
    let process: ProcessItem
    var size: CGFloat = Metrics.tableIcon

    var body: some View {
        Group {
            if let image = IconProvider.icon(for: process) {
                Image(nsImage: image)
                    .resizable()
                    .interpolation(.high)
            } else {
                Image(systemName: Symbol.systemProcess)
                    .resizable()
                    .scaledToFit()
                    .fontWeight(.regular)
                    .foregroundStyle(.secondary)
                    .padding(size * 0.12)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// 工作目录：文件夹符号 + 缩写后的路径。路径过长时从中间截断，
/// 同时保留开头（在哪个根目录下）和最有辨识度的末尾（项目名）。
struct DirectoryLabel: View {
    let path: String
    var font: Font = Typography.tableMono
    /// 表格里每行都有文件夹符号，用次要颜色避免一整列蓝色；检查器里用强调色
    var prominent = false

    var body: some View {
        HStack(spacing: Spacing.xs) {
            Image(systemName: Symbol.folder)
                .symbolVariant(.fill)
                .foregroundStyle(prominent ? AnyShapeStyle(Palette.folder) : AnyShapeStyle(.tertiary))
                .imageScale(.small)
            Text(Format.path(path))
                .font(font)
                .lineLimit(1)
                .truncationMode(.middle)
        }
        .help(path)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(Text("工作目录 \(Format.path(path))"))
    }
}

/// 窗口底部的浮动反馈区：操作结果和“已暂停”提示。
///
/// 这是界面里唯一自定义的 Liquid Glass 区域：它浮在内容之上、临时出现，
/// 属于 HIG 所说的“功能层”。两个胶囊放在同一个 GlassEffectContainer 里，
/// 同时出现时会融合，消失时分离。
struct FloatingStatusBar: View {
    @Environment(ProcessStore.self) private var store
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Namespace private var glass

    var body: some View {
        GlassEffectContainer(spacing: Spacing.m) {
            HStack(spacing: Spacing.m) {
                if store.isPaused {
                    PausedCapsule()
                        .glassEffectID("paused", in: glass)
                        .transition(Motion.overlayTransition(reduceMotion: reduceMotion))
                }
                if let feedback = store.feedback {
                    FeedbackCapsule(feedback: feedback)
                        .glassEffectID("feedback", in: glass)
                        .id(feedback.id)
                        .transition(Motion.overlayTransition(reduceMotion: reduceMotion))
                }
            }
        }
        .padding(.bottom, Spacing.xl)
        .animation(Motion.overlay, value: store.isPaused)
        .animation(Motion.overlay, value: store.feedback)
    }
}

private struct FeedbackCapsule: View {
    @Environment(ProcessStore.self) private var store
    let feedback: Feedback

    private var symbol: String {
        switch feedback.kind {
        case .success: Symbol.success
        case .failure: Symbol.failure
        case .info: Symbol.info
        }
    }

    private var tint: Color {
        switch feedback.kind {
        case .success: Palette.success
        case .failure: Palette.failure
        case .info: .secondary
        }
    }

    var body: some View {
        HStack(spacing: Spacing.s) {
            Image(systemName: symbol)
                .foregroundStyle(tint)
                .symbolEffect(.bounce, value: feedback.id)
            // 胶囊按文字收紧，不撑满可用宽度
            Text(feedback.message)
                .lineLimit(1)
                .fixedSize()
        }
        .font(.callout)
        .padding(.horizontal, Spacing.l + 2)
        .padding(.vertical, Spacing.s + 2)
        .glassEffect(.regular.interactive(), in: .capsule)
        .contentShape(.capsule)
        .onTapGesture { store.dismissFeedback() }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isStaticText)
        .accessibilityHint(Text("点按关闭"))
    }
}

private struct PausedCapsule: View {
    @Environment(ProcessStore.self) private var store

    var body: some View {
        HStack(spacing: Spacing.s) {
            Image(systemName: Symbol.pause)
                .foregroundStyle(.secondary)
            if let date = store.lastUpdated {
                Text("已暂停，数据停留在 \(date.formatted(date: .omitted, time: .standard))")
            } else {
                Text("已暂停自动刷新")
            }
            Button("继续") { store.togglePause() }
                .buttonStyle(.glassProminent)
                .controlSize(.small)
        }
        .font(.callout)
        .monospacedDigit()
        .lineLimit(1)
        .fixedSize()
        .padding(.leading, Spacing.l + 2)
        .padding(.trailing, Spacing.s)
        .padding(.vertical, Spacing.s)
        .glassEffect(.regular, in: .capsule)
    }
}
