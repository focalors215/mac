import AppKit
import SwiftUI

@main
struct MacpsApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @State private var store = ProcessStore()

    var body: some Scene {
        Window("macps", id: "main") {
            MainWindow()
                .background(ScreenshotHarness())
                .environment(store)
        }
        .defaultSize(width: Metrics.defaultWindow.width, height: Metrics.defaultWindow.height)
        .windowResizability(.contentMinSize)
        .windowToolbarStyle(.unified)
        .commands { AppCommands(store: store) }

        Settings {
            SettingsView()
                .environment(store)
        }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationWillFinishLaunching(_ notification: Notification) {
        // 单窗口工具，不需要标签页
        NSWindow.allowsAutomaticWindowTabbing = false
        if let appearance = LaunchOptions.current.appearance {
            NSApp.appearance = NSAppearance(named: appearance)
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}
