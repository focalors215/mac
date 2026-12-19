import Foundation

/// 显示用的格式化。都使用系统本地化格式，跟随用户的语言和地区设置。
enum Format {
    static func cpu(_ value: Double) -> String {
        value.formatted(.number.precision(.fractionLength(1)))
    }

    static func memory(_ bytes: UInt64) -> String {
        Int64(clamping: bytes).formatted(.byteCount(style: .memory))
    }

    static func percent(_ fraction: Double) -> String {
        fraction.formatted(.percent.precision(.fractionLength(fraction < 0.001 ? 0 : 1)))
    }

    private static let durationFormatter: DateComponentsFormatter = {
        let f = DateComponentsFormatter()
        f.unitsStyle = .abbreviated
        f.maximumUnitCount = 2
        f.allowedUnits = [.day, .hour, .minute, .second]
        return f
    }()

    /// 运行时长，最多两个单位，例如“5小时40分钟”“3天2小时”
    static func duration(_ seconds: Int) -> String {
        if seconds < 60 {
            return durationFormatter.string(from: TimeInterval(max(seconds, 0))) ?? "\(seconds)s"
        }
        // 超过一分钟就不显示秒，避免数字每次刷新都在跳
        let rounded = seconds - seconds % 60
        return durationFormatter.string(from: TimeInterval(rounded)) ?? "\(seconds)s"
    }

    /// 表格里用的紧凑运行时长：一天以内用“时:分:秒”（和活动监视器一致，等宽对齐），
    /// 超过一天用“3天 2:14”。
    static func shortDuration(_ seconds: Int) -> String {
        let s = max(seconds, 0)
        let days = s / 86_400, hours = s % 86_400 / 3_600, minutes = s % 3_600 / 60, secs = s % 60
        let mm = minutes < 10 ? "0\(minutes)" : "\(minutes)"
        if days > 0 { return String(localized: "\(days)天 \(hours):\(mm)") }
        let ss = secs < 10 ? "0\(secs)" : "\(secs)"
        return "\(hours):\(mm):\(ss)"
    }

    /// sysinfo 在 macOS 上给出的进程状态
    static func status(_ raw: String) -> String {
        switch raw {
        case "Runnable": String(localized: "运行中")
        case "Sleeping": String(localized: "休眠")
        case "Idle": String(localized: "空闲")
        case "Stopped": String(localized: "已暂停")
        case "Zombie": String(localized: "僵尸进程")
        default: raw.isEmpty ? String(localized: "未知") : raw
        }
    }

    static func date(_ date: Date) -> String {
        date.formatted(date: .abbreviated, time: .shortened)
    }

    /// 用来缩写成 ~ 的主目录。演示模式下换成演示数据的主目录。
    nonisolated(unsafe) static var homeDirectory = NSHomeDirectory()

    /// 把主目录替换成 ~
    static func path(_ path: String) -> String {
        let home = homeDirectory
        if path == home { return "~" }
        if path.hasPrefix(home + "/") { return "~" + path.dropFirst(home.count) }
        return path
    }
}
