# macps

一个用 Rust 写的 macOS 桌面任务管理器，专门用来看**后台进程**，尤其是只以命令行形式运行的进程，比如 `node`、`python`、`redis-server`，以及各种用 `nohup`、`brew services` 或 launchd 启动的服务。它会显示每个进程的**工作目录**，方便找出“这个进程是从哪个项目里跑起来的”。

界面用 [egui / eframe](https://github.com/emilk/egui) 编写，是原生窗口，在 Mac 上用 Metal 渲染，会自动跟随系统的浅色/深色模式。

## 功能

- **三种视图**（工具栏左侧切换，每个视图旁边显示进程数）
  - **命令行**：去掉 `.app` 里的图形程序和系统守护进程（`/System`、`/usr/libexec`、`/usr/sbin` 等），只留下命令行程序
  - **后台命令行**：在上面的基础上，只看**没有控制终端**的进程，也就是关掉终端窗口后还在跑的那些
  - **全部**：所有进程（蓝色 = App，灰色 = 系统进程）
- **进程表**：PID、名称、用户、CPU%、内存、运行时长、终端、**工作目录**、命令。点击表头排序，拖动表头边缘调整列宽
- **终端列**：显示进程挂在哪个终端上（如 `ttys003`），没有终端的标成紫色的“后台”
- **搜索**（⌘F）：同时匹配进程名、命令行、工作目录和 PID。输入项目文件夹名，就能找出这个项目里跑着的所有进程
- **树形**：按父子关系缩进显示
- **详情面板**（右侧）：完整工作目录、命令行、可执行文件路径、启动时间、内存占比、进程链（从 launchd 一路到当前进程，点击可跳转）、子进程列表
- **操作**：在访达中打开目录、在“终端”App 中打开目录、复制目录/命令/PID、在访达中显示可执行文件、结束进程（SIGTERM）/ 强制结束（SIGKILL），结束前都会弹窗确认。右键点击任意一行可以弹出这些操作；双击一行会在访达中打开它的工作目录
- 可调刷新间隔（1–10 秒），可以暂停刷新；进程采集在后台线程里进行，不会卡住界面

### 快捷键

| 按键 | 作用 |
| --- | --- |
| `⌘F` | 聚焦搜索框 |
| `Esc` | 清除搜索 |
| `↑` `↓` | 上下选择进程 |
| `⌘R` | 立即刷新 |
| `⌦` 或 `⌘⌫` | 结束选中的进程（需确认） |

## 下载

在 [Releases](https://github.com/focalors215/mac/releases) 页面下载最新的 `macps-*.dmg`，双击打开后把 **macps** 拖进“应用程序”文件夹。支持 Apple 芯片和 Intel Mac（macOS 11 及以上）。

这个应用没有经过 Apple 公证，第一次打开时 macOS 会提示“无法验证开发者”或“已损坏”。可以到 **系统设置 → 隐私与安全性** 里点 **仍要打开**，或者在终端运行：

```bash
xattr -dr com.apple.quarantine /Applications/macps.app
```

## 从源码安装

需要 Rust 工具链（`brew install rustup && rustup-init`，或者参考 <https://rustup.rs>）。

### 打包成 .app（推荐）

```bash
scripts/bundle-macos.sh --install
```

这个脚本会编译 release 版本，生成 `dist/macps.app`（带图标），再复制到“应用程序”文件夹。之后就可以从启动台或 Spotlight 打开 macps。

- 不加 `--install` 只生成 `dist/macps.app`，不会安装
- 加 `--universal` 会生成同时支持 Apple 芯片和 Intel 的通用版
- 加 `--dmg` 会另外生成 `dist/macps-<版本>.dmg` 安装镜像

### 发布新版本

修改 `Cargo.toml` 里的 `version`，提交后推送对应的标签（例如 `v0.1.1`）。GitHub Actions 会在 macOS 上自动打包 DMG，并发布到 Releases（见 `.github/workflows/build.yml`）。

平时每次推送代码，Actions 也会自动打包一次 DMG：打开仓库的 Actions 页面，点进对应的运行记录，在页面底部的 Artifacts 里就能下载。

### 直接运行

```bash
cargo run --release
```

## 关于权限

macOS 不允许普通用户读取**其他用户**（包括 root）的进程的工作目录和完整命令行，这些位置会显示 `—`。你自己启动的进程不受这个限制，通常要找的后台命令行进程都属于这一类。

如果想看到所有进程的目录，可以用 root 身份启动：

```bash
sudo /Applications/macps.app/Contents/MacOS/macps
```

## 说明

- 进程分类是根据可执行文件路径估算的：在 `xxx.app/Contents/` 里的算 App，在系统目录里的算系统进程，其余算命令行。只要进程挂在终端上，就一律算命令行。
- 在 Linux 上也能编译运行（只用于开发测试）：会改用 OpenGL 渲染，终端信息从 `/proc` 读取。

## 开发

```bash
cargo test
cargo clippy --all-targets
cargo check --target aarch64-apple-darwin   # 在非 Mac 机器上检查 macOS 代码
```

代码结构：

- `src/main.rs`：创建窗口
- `src/gui.rs`：界面（工具栏、进程表、详情面板、确认弹窗）
- `src/sampler.rs`：后台采样线程
- `src/procs.rs`：用 [`sysinfo`](https://crates.io/crates/sysinfo) 采集进程信息，并负责分类、过滤、排序和整理成树形
- `src/tty.rs`：查询进程的控制终端（macOS 上用 `proc_pidinfo`）
- `src/actions.rs`：结束进程、打开目录等操作
- `src/fmt.rs`：格式化工具
- `scripts/bundle-macos.sh`：打包成 `.app` / `.dmg`
- `.github/workflows/build.yml`：每次推送时打包 DMG，推送标签时发布到 Releases
- `assets/icon.png`：应用图标
