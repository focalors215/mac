import SwiftUI

/// 设置窗口（⌘,）。
struct SettingsView: View {
    @Environment(ProcessStore.self) private var store
    @AppStorage(SettingsKey.refreshInterval) private var refreshInterval: Double = 2
    @AppStorage(SettingsKey.throttleInBackground) private var throttleInBackground = true
    @AppStorage(SettingsKey.confirmBeforeQuit) private var confirmBeforeQuit = true
    @AppStorage(SettingsKey.launchScope) private var launchScope = Int(ProcessScope.commandLine.rawValue)

    private static let intervals: [Double] = [1, 2, 3, 5, 10]
    private static let rootCommand = "sudo /Applications/macps.app/Contents/MacOS/macps"

    var body: some View {
        Form {
            Section {
                Picker("刷新频率", selection: $refreshInterval) {
                    ForEach(Self.intervals, id: \.self) { s in
                        Text("每 \(Int(s)) 秒").tag(s)
                    }
                }
                Toggle(isOn: $throttleInBackground) {
                    Text("在后台时降低刷新频率")
                    Text("窗口不在最前面时每 10 秒刷新一次。窗口最小化或被完全遮住时始终暂停刷新。")
                }
            } header: {
                Text("刷新")
            }

            Section {
                Picker("启动时显示", selection: $launchScope) {
                    ForEach(ProcessScope.allCases) { scope in
                        Label(scope.title, systemImage: scope.symbol).tag(Int(scope.rawValue))
                    }
                }
                Toggle(isOn: $confirmBeforeQuit) {
                    Text("退出进程前确认")
                    Text("“强制退出”始终需要确认。")
                }
            } header: {
                Text("进程")
            }

            Section {
                LabeledContent {
                    Button("拷贝命令") {
                        store.copy(Self.rootCommand, what: String(localized: "命令"))
                    }
                } label: {
                    Text("查看所有进程的工作目录")
                    Text("macOS 只允许读取自己的进程的工作目录。要查看其他用户和系统进程，请在“终端”中以 root 身份运行下面的命令。")
                    Text(verbatim: Self.rootCommand)
                        .font(.callout.monospaced())
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                }
            } header: {
                Text("权限")
            }
        }
        .formStyle(.grouped)
        .frame(width: 480)
        .fixedSize(horizontal: false, vertical: true)
        .onChange(of: refreshInterval) { store.intervalChanged() }
        .onChange(of: throttleInBackground) { store.intervalChanged() }
    }
}
