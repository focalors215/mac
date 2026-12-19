# 视觉测试

macps 的截图测试会启动**真实的应用窗口**，加载固定的脱敏演示数据，按场景、外观和尺寸逐一截图。所有截图都来自真实运行的应用，不是合成图。

## 怎么运行

在 Mac 上（macOS 27、Xcode 27）：

```bash
scripts/build-macos.sh
```

```bash
scripts/screenshots.sh dist/macps.app dist/screenshots
```

第一次运行时，macOS 可能会要求给“终端”授予“屏幕录制”权限（`screencapture` 需要）。没有这个权限时，`window/` 里的图片可能只有桌面背景，`inapp/` 里的备用图不受影响。

CI（`.github/workflows/macos.yml`）每次推送都会运行同样的脚本：

- 截图上传为 Artifact `macps-screenshots`。
- 推送事件还会把截图和全部日志推到 `ci/screenshots` 分支，不打开 Actions 页面也能查看：

```bash
git fetch origin ci/screenshots
```

```bash
git checkout FETCH_HEAD -- screenshots
```

## 输出

```
dist/screenshots/
  window/<light|dark>/<场景>.png   screencapture -l 拍下的真实窗口，包含系统合成的玻璃材质和窗口阴影
  inapp/<light|dark>/<场景>.png    应用内 cacheDisplay 渲染的备用图
  screen/<light|dark>/<场景>.png   弹窗类场景的整屏截图（警告框和设置窗口是独立窗口）
  index.txt                        每张图的大小和像素尺寸，用来发现空白图或缺失的图
  screenshots.log                  应用输出
```

`window/` 是验收用的主要依据。`inapp/` 不包含窗口阴影，系统玻璃材质也可能和屏幕上的不同，只在 `window/` 拍不到时作参考。

## 场景

所有场景都使用 `--demo` 演示数据（`src/demo.rs`）：一台典型的开发机，跑着 Vite、uvicorn、Redis、Postgres、Ollama、SSH 隧道和终端里的编辑器，用户名是 `demo`。数据是固定的，每次截图都一样。

| 场景 | 参数 | 检查什么 |
| --- | --- | --- |
| main-900x600 | 最小常用尺寸 | 窄窗口下的信息优先级、列压缩 |
| main-1280x800 | 默认尺寸 | 整体布局 |
| main-1440x900 | | 宽屏下的空间利用 |
| main-1710x1112 | MacBook Air 15" 默认分辨率 | 大窗口下的比例 |
| background | `--view bg` | 后台运行视图 |
| all-tree | `--view all --tree YES` | 全部进程、树形缩进、系统进程和 App 的样式 |
| directory | `--view dir:…/storefront` | 侧边栏选中工作目录 |
| search | `--search postgres` | 搜索结果、侧边栏计数随搜索变化 |
| search-empty | `--search zzzz` | 搜索无结果的空状态 |
| sidebar-hidden | `--sidebar-hidden YES` | 收起侧边栏 |
| inspector-hidden | `--inspector-hidden YES` | 收起检查器 |
| no-selection | | 检查器的空状态 |
| multi-select | `--select 1815,1902,1408` | 多选摘要 |
| other-user | `--view all --select 158` | 无权限读取工作目录的说明 |
| paused-feedback | `--paused YES --feedback …` | 底部两个玻璃胶囊融合 |
| quit-confirm | `--confirm-quit YES` | 退出确认警告框 |
| settings | `--settings YES` | 设置窗口 |
| empty | `--demo empty --view bg` | 没有后台进程的空状态 |
| loading | `--demo loading` | 第一次加载 |
| error | `--demo error` | 引擎创建失败、重试按钮 |
| many | `--demo many` | 1500+ 个进程 |
| long | `--demo long --select 3001` | 超长进程名、超长命令、超长路径 |
| long-cjk | `--demo long --select 3002` | 中文长路径和中文命令 |

每个场景都会在浅色（`--appearance light`）和深色（`--appearance dark`）下各拍一次。

## 启动参数

只在 `--demo` 下生效，正常启动时都会被忽略。完整定义见 `macos/Sources/Macps/App/LaunchOptions.swift`。

| 参数 | 说明 |
| --- | --- |
| `--demo <场景>` | default / many / long / empty，或 loading（一直加载）、error（引擎创建失败） |
| `--appearance light\|dark` | 强制外观 |
| `--window-size WxH` | 窗口尺寸（逻辑点） |
| `--view cli\|bg\|all\|dir:<路径>` | 侧边栏选中项 |
| `--select <pid,…>` | 选中的进程 |
| `--search <文字>` | 搜索内容 |
| `--tree YES` / `--mine YES` / `--paused YES` | 树形、仅我的、暂停 |
| `--sidebar-hidden YES` / `--inspector-hidden YES` | 收起侧边栏 / 检查器 |
| `--confirm-quit YES` | 对选中的进程弹出退出确认 |
| `--settings YES` | 打开设置窗口 |
| `--feedback <文字>` | 显示一条常驻的反馈 |
| `--window-id-file <路径>` | 写出主窗口的 windowNumber，给 `screencapture -l` 用 |
| `--screenshot <路径>` | 用 cacheDisplay 截图并退出 |
| `--settle <秒>` | 截图前等待的时间，默认 2.5 秒 |

参数必须成对出现，开关也要写值（`YES` / `NO`）。AppKit 会把命令行里落单的参数当成要打开的文件，
这时 SwiftUI 不会创建主窗口——第 1、2 轮 CI 里 6 个场景超时就是这个原因（用 `sample` 拿到的调用栈显示主线程空闲、没有窗口）。

CI 的虚拟显示器默认 1024×768。工作流先用 `scripts/display-mode.swift` 切到 1920×1080；
比屏幕还高的窗口（1710×1112）由截图辅助代码取消 `constrainFrameRect` 的限制，只在 `--demo` 截图时生效。

## 局限

- 静态截图不能证明动画是否流畅。动画、悬停效果和拖放需要在真机上手动检查。
- CI 机器的显示器和真实的 MacBook Air 不同（分辨率、色彩、缩放），截图里的材质颜色只能作为参考。
- `screencapture` 依赖“屏幕录制”权限。CI 拿不到权限时，以 `inapp/` 为准，并在审查记录里注明。
- 弹窗（警告框、设置窗口）是独立窗口，需要看 `screen/` 里的整屏截图。

## 新增页面时

1. 在 `LaunchOptions` 里加一个能直接进入该页面的参数。
2. 在 `scripts/screenshots.sh` 的 `SCENARIOS` 里加一个场景，覆盖空、加载、错误和超长文本。
3. 在浅色和深色下都检查一遍：有没有空白、黑屏、裁切、文字截断、写死的颜色。
