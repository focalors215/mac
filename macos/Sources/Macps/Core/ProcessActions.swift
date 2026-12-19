import AppKit
import SwiftUI

/// 对进程的操作。都在主线程调用；结果通过 `ProcessStore.show(_:)` 以浮层反馈。
@MainActor
extension ProcessStore {
    // MARK: 目录

    func openInFinder(_ path: String) {
        let url = URL(fileURLWithPath: path, isDirectory: true)
        if NSWorkspace.shared.open(url) {
            show(Feedback(kind: .info, message: String(localized: "已在访达中打开“\(Format.path(path))”")))
        } else {
            show(Feedback(kind: .failure, message: String(localized: "无法打开“\(Format.path(path))”")))
        }
    }

    func openInTerminal(_ path: String) {
        let url = URL(fileURLWithPath: path, isDirectory: true)
        guard let terminal = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.Terminal") else {
            show(Feedback(kind: .failure, message: String(localized: "找不到“终端”App")))
            return
        }
        Task {
            do {
                _ = try await NSWorkspace.shared.open([url], withApplicationAt: terminal, configuration: NSWorkspace.OpenConfiguration())
            } catch {
                show(Feedback(kind: .failure, message: String(localized: "无法在终端中打开：\(error.localizedDescription)")))
            }
        }
    }

    func revealInFinder(_ path: String) {
        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
    }

    // MARK: 拷贝

    func copy(_ text: String, what: String) {
        let pb = NSPasteboard.general
        pb.clearContents()
        pb.setString(text, forType: .string)
        show(Feedback(kind: .success, message: String(localized: "已拷贝\(what)")))
    }

    func copyDirectories(of processes: [ProcessItem]) {
        let dirs = processes.compactMap(\.cwd)
        guard !dirs.isEmpty else {
            show(Feedback(kind: .failure, message: String(localized: "读取不到工作目录")))
            return
        }
        copy(dirs.joined(separator: "\n"), what: String(localized: "工作目录"))
    }

    func copyCommands(of processes: [ProcessItem]) {
        copy(processes.map(\.displayCommand).joined(separator: "\n"), what: String(localized: "命令"))
    }

    /// ⌘C：每个进程一行，包含 PID、名称、工作目录和命令
    func copySummary(of processes: [ProcessItem]) {
        let text = processes.map { p in
            [String(p.pid), p.name, p.cwd ?? "-", p.displayCommand].joined(separator: "\t")
        }.joined(separator: "\n")
        copy(text, what: processes.count == 1 ? String(localized: "进程信息") : String(localized: "\(processes.count) 个进程的信息"))
    }

    // MARK: 退出进程

    /// 请求退出进程。根据设置直接发送 SIGTERM，或先弹出确认。强制退出总是需要确认。
    func requestQuit(_ processes: [ProcessItem], force: Bool) {
        let live = processes.filter { processesByPID[$0.pid] != nil }
        guard !live.isEmpty else {
            show(Feedback(kind: .info, message: String(localized: "进程已经结束")))
            return
        }
        if !force && !confirmBeforeQuit {
            quit(live, force: false)
        } else {
            quitRequest = QuitRequest(processes: live, forceOnly: force)
        }
    }

    func quit(_ processes: [ProcessItem], force: Bool) {
        quitRequest = nil
        var failures: [(ProcessItem, Int32)] = []
        for p in processes {
            if let code = sendSignal(to: p.pid, force: force) {
                failures.append((p, code))
            }
        }
        if let first = failures.first {
            let (p, code) = first
            let reason: String = switch code {
            case EPERM: String(localized: "没有权限（这是其他用户或系统的进程）")
            case ESRCH: String(localized: "进程已经结束")
            default: String(cString: strerror(code))
            }
            let subject = failures.count == 1 ? "“\(p.name)”" : String(localized: "\(failures.count) 个进程")
            show(Feedback(kind: .failure, message: String(localized: "无法退出\(subject)：\(reason)")))
        } else {
            let subject = processes.count == 1 ? "“\(processes[0].name)”" : String(localized: "\(processes.count) 个进程")
            show(Feedback(kind: .success, message: force
                ? String(localized: "已强制退出\(subject)")
                : String(localized: "已请求\(subject)退出")))
        }
        // 稍等一下再刷新，让进程有时间退出
        Task {
            try? await Task.sleep(for: .milliseconds(350))
            await refreshNow()
        }
    }
}
