# macps

一个 macOS 原生的进程查看器，专门用来看**后台运行的命令行进程**，例如 `node`、`python`、`redis-server`、SSH 隧道，以及用 `nohup`、`brew services` 或 launchd 启动的服务。它会显示每个进程的**工作目录**，回答“这个进程是从哪个项目里跑起来的”。

- **Rust** 负责核心逻辑：采集进程、读取工作目录和控制终端、分类、过滤、排序、整理成树形。
- **SwiftUI** 负责界面：侧边栏、原生表格、检查器、工具栏和 Liquid Glass，需要 macOS 27。

## 功能

- **侧边栏**
  - 三个视图：**命令行**、**后台运行**（没有控制终端，关掉终端也还在跑的进程）、**全部进程**。
  - **工作目录**分组：自动列出每个项目目录里正在运行的命令行进程。
- **进程表**：名称、PID、% CPU、内存、运行时长、终端、用户、工作目录、命令。
  - 点表头排序，右键表头显示或隐藏列。
  - 支持多选。
  - 双击打开工作目录，拖动一行到访达或终端。
- **检查器**：工作目录（可在访达或终端中打开、拷贝）、完整命令、可执行文件、CPU、内存、启动时间、状态、进程链和子进程（可点击跳转）。
- **搜索**（⌘F）：同时匹配名称、命令、工作目录和 PID。
- **退出进程**：⌘⌫ 退出（SIGTERM），⌥⌘⌫ 强制退出（SIGKILL），都会先确认。
- 树形显示、仅显示我的进程、暂停自动刷新；窗口在后台时自动降低刷新频率。

完整的快捷键和设计说明见 [docs/UI_REDESIGN.md](docs/UI_REDESIGN.md)。

## 下载

GitHub Actions 每次推送都会在 macOS 27 / Xcode 27 上编译。打开仓库的 Actions 页面，点进最近一次 **macOS** 运行，在页面底部的 Artifacts 里下载 `macps-app`（内含 `.zip` 和 `.dmg`）。推送 `v*` 标签时，还会发布到 [Releases](https://github.com/focalors215/mac/releases)。

需要 **macOS 27** 和 **Apple 芯片**的 Mac。

这个应用没有经过 Apple 公证，第一次打开时 macOS 会拦截。可以到 **系统设置 → 隐私与安全性** 里点 **仍要打开**，或者在终端运行：

```bash
xattr -dr com.apple.quarantine /Applications/macps.app
```

## 从源码编译

需要 Xcode 27 和 Rust stable。

```bash
scripts/build-macos.sh --install
```

这一步会编译 Rust 核心和 SwiftUI 前端，生成 `dist/macps.app`，并安装到“应用程序”文件夹。其他选项：

- `--zip`：另外生成 `dist/macps-<版本>.zip`
- `--dmg`：另外生成安装镜像
- `--debug`：用 debug 配置编译，速度更快

## 关于权限

macOS 只允许普通用户读取**自己的**进程的工作目录和完整命令行。其他用户（包括 root）的进程，这些位置会显示“—”。如果想看到全部，可以用 root 身份启动：

```bash
sudo /Applications/macps.app/Contents/MacOS/macps
```

## 开发

```bash
cargo test
```

```bash
swift test --package-path macos
```

```bash
scripts/screenshots.sh
```

`swift test` 需要先运行一次 `scripts/build-macos.sh`，生成 Rust 核心的 XCFramework。`scripts/screenshots.sh` 会用固定的演示数据截下真实窗口。

目录结构：

- `src/`：Rust 核心
  - `procs.rs`：采集、分类、过滤、排序、树形
  - `tty.rs`：控制终端
  - `demo.rs`：演示数据
  - `ffi.rs`：C 接口
- `include/macps.h`：Rust 和 Swift 之间的 C 接口
- `macos/`：SwiftUI 前端（Swift Package）
  - `App/`：应用入口、菜单命令、启动参数、截图辅助
  - `Core/`：Rust 引擎封装、界面状态、操作
  - `DesignSystem/`：设计系统
  - `Views/`：界面
- `scripts/build-macos.sh`：编译并打包 `.app` / `.zip` / `.dmg`
- `scripts/screenshots.sh`：截图测试
- `.github/workflows/macos.yml`：CI，负责编译、测试、截图、打包和发布

文档：

- [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md)：设计系统
- [docs/UI_REDESIGN.md](docs/UI_REDESIGN.md)：界面重构说明
- [docs/VISUAL_TESTING.md](docs/VISUAL_TESTING.md)：视觉测试
