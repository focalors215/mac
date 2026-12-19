// swift-tools-version: 6.0
//
// macps 的 SwiftUI 前端。依赖 Rust 核心编译出的 MacpsCore.xcframework
// （由 scripts/build-macos.sh 生成，不提交到仓库）。
import PackageDescription

let package = Package(
    name: "macps",
    defaultLocalization: "zh-Hans",
    platforms: [.macOS("27.0")],
    products: [
        .executable(name: "macps", targets: ["Macps"]),
    ],
    targets: [
        .binaryTarget(name: "MacpsCore", path: "Frameworks/MacpsCore.xcframework"),
        .executableTarget(
            name: "Macps",
            dependencies: ["MacpsCore"],
            linkerSettings: [
                // Rust 静态库（sysinfo）需要的系统库：
                // cargo rustc --crate-type staticlib -- --print native-static-libs
                .linkedFramework("Foundation"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("IOKit"),
                .linkedFramework("OpenDirectory"),
                .linkedLibrary("objc"),
                .linkedLibrary("iconv"),
            ]
        ),
        .testTarget(name: "MacpsTests", dependencies: ["Macps"]),
    ],
    swiftLanguageModes: [.v5]
)
