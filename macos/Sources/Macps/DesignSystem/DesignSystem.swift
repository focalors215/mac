import SwiftUI

// macps 设计系统。
//
// 原则：优先使用系统语义（字体样式、前景层级、系统颜色、原生控件），
// 只在有明确设计价值的地方定义自己的值。新增界面时先在这里找，不要在视图里写裸数字。
// 完整说明见 docs/DESIGN_SYSTEM.md。

// MARK: - 间距（4pt 网格）

enum Spacing {
    /// 图标与文字、紧密相关的元素
    static let xxs: CGFloat = 2
    static let xs: CGFloat = 4
    /// 同一组内的元素
    static let s: CGFloat = 6
    static let m: CGFloat = 8
    /// 组与组之间
    static let l: CGFloat = 12
    static let xl: CGFloat = 16
    /// 区块之间、面板边距
    static let xxl: CGFloat = 20
}

// MARK: - 圆角（按层级，越外层越大）

enum Radius {
    /// 文本框里的小块（如命令行代码块）
    static let inset: CGFloat = 6
    /// 检查器头部的图标容器
    static let icon: CGFloat = 9
}

// MARK: - 尺寸

enum Metrics {
    static let tableIcon: CGFloat = 16
    static let inspectorIcon: CGFloat = 40
    /// 树形视图每一级的缩进
    static let treeIndent: CGFloat = 14
    static let sidebarWidth = (min: CGFloat(190), ideal: CGFloat(220), max: CGFloat(300))
    static let inspectorWidth = (min: CGFloat(280), ideal: CGFloat(320), max: CGFloat(420))
    static let minimumWindow = CGSize(width: 900, height: 560)
    static let defaultWindow = CGSize(width: 1280, height: 800)
    /// 检查器里命令行文本框的最大高度，超出后在框内滚动
    static let commandMaxHeight: CGFloat = 132
}

// MARK: - 字体

/// 全部基于系统语义样式，随“文字大小”设置缩放。
enum Typography {
    /// 表格里的路径和命令：等宽字体便于对齐和辨认
    static let tableMono = Font.system(.callout, design: .monospaced)
    static let inspectorTitle = Font.title3.weight(.semibold)
    static let inspectorSubtitle = Font.callout
    static let path = Font.system(.body, design: .monospaced)
    static let code = Font.system(.callout, design: .monospaced)
    /// 动态变化的数值
    static let metric = Font.body.monospacedDigit()
}

// MARK: - 颜色

/// 语义颜色。界面主体使用系统前景层级（.primary / .secondary / .tertiary）
/// 和系统强调色，这里只定义少数带含义的颜色。
enum Palette {
    /// CPU 占用偏高
    static let cpuElevated = Color.orange
    /// CPU 占用很高
    static let cpuHigh = Color.red
    static let success = Color.green
    static let failure = Color.red
    /// 工作目录的文件夹图标，跟随系统强调色，和访达侧边栏一致
    static let folder = Color.accentColor

    static func cpu(_ value: Double) -> Color? {
        if value >= 50 { return cpuHigh }
        if value >= 15 { return cpuElevated }
        return nil
    }
}

// MARK: - 动效

/// 动画参数。所有动画都应该可中断，并在“减弱动态效果”开启时退化为淡入淡出。
enum Motion {
    /// 悬停、按下等即时反馈
    static let quick = Animation.snappy(duration: 0.16)
    /// 状态切换（开关、选中、数字变化）
    static let state = Animation.smooth(duration: 0.22)
    /// 布局变化（面板展开、列表重排）
    static let layout = Animation.spring(duration: 0.32, bounce: 0.12)
    /// 浮层出现和消失
    static let overlay = Animation.spring(duration: 0.36, bounce: 0.18)

    static func overlayTransition(reduceMotion: Bool) -> AnyTransition {
        reduceMotion
            ? .opacity
            : .move(edge: .bottom).combined(with: .opacity).combined(with: .scale(scale: 0.96, anchor: .bottom))
    }
}

// MARK: - 图标

/// SF Symbols 统一在这里命名，保证同一含义在各处使用同一个符号。
enum Symbol {
    static let commandLine = "apple.terminal"
    static let background = "moon.zzz"
    static let allProcesses = "cpu"
    static let folder = "folder"
    static let terminal = "terminal"
    static let finder = "folder"
    static let copy = "doc.on.doc"
    static let reveal = "magnifyingglass"
    static let refresh = "arrow.clockwise"
    static let pause = "pause.fill"
    static let resume = "play.fill"
    static let tree = "list.bullet.indent"
    static let mine = "person.crop.circle"
    static let mineOn = "person.crop.circle.fill"
    static let inspector = "sidebar.trailing"
    static let quit = "xmark.circle"
    static let forceQuit = "bolt.circle"
    static let success = "checkmark.circle.fill"
    static let failure = "exclamationmark.octagon.fill"
    static let info = "info.circle.fill"
    static let parent = "arrow.turn.left.up"
    static let child = "arrow.turn.down.right"
    static let systemProcess = "gearshape"
    static let lock = "lock"
}
