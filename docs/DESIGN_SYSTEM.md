# macps 设计系统

代码位置：`macos/Sources/Macps/DesignSystem/`

macps 的设计原则只有一条：**先用系统给的，只在有明确理由时才自定义。** 字体样式、前景色层级、控件、材质、强调色都优先用系统语义值。这样应用会自动跟随用户的外观、强调色、文字大小和辅助功能设置，并且在以后的 macOS 版本里继续保持原生观感。

新增界面时，先在本文档和 `DesignSystem.swift` 里找现成的值。不要在视图里写裸数字。

## 产品气质

- **工作目录是一等公民。** 这是 macps 和“活动监视器”最大的区别。工作目录在侧边栏里自成分组，在表格里有专门的一列，在检查器里排在最前面。
- **内容层安静，功能层通透。** 进程表是用户盯着看的内容，保持干净稳定，不加玻璃、卡片或装饰。工具栏、侧边栏、检查器和临时浮层属于功能层，由系统的 Liquid Glass 承担。
- **克制。** 不使用渐变、发光、彩色图标底板、Emoji 或装饰性插图。颜色只用来表达含义：CPU 偏高、操作成功或失败、文件夹。

## 间距（`Spacing`，4pt 网格）

| 名称 | 值 | 用途 |
| --- | --- | --- |
| `xxs` | 2 | 标题和副标题之间 |
| `xs` | 4 | 图标和文字之间 |
| `s` | 6 | 同一组内的元素 |
| `m` | 8 | 按钮之间、组内间距 |
| `l` | 12 | 组与组之间、检查器头部图标和文字之间 |
| `xl` | 16 | 浮层与窗口边缘 |
| `xxl` | 20 | 区块之间 |

表格行高、列表行高和 Form 的内边距都使用系统默认值，不覆盖。

## 圆角（`Radius`）

圆角按层级递增，并且尽量交给系统：

- 浮层胶囊：`.capsule`（`glassEffect` 默认形状）
- 按钮、输入框、Form 分组：系统默认
- `Radius.inset` = 6：内嵌的小块
- `Radius.icon` = 9：检查器头部的图标容器

同一层级内不要混用不同的圆角。也不要给所有东西加同样的圆角。

## 尺寸（`Metrics`）

| 名称 | 值 | 说明 |
| --- | --- | --- |
| `tableIcon` | 16 | 表格和列表中的进程图标 |
| `inspectorIcon` | 40 | 检查器头部图标 |
| `treeIndent` | 14 | 树形视图每级缩进 |
| `sidebarWidth` | 180 / 200 / 300 | 最小 / 理想 / 最大 |
| `inspectorWidth` | 260 / 300 / 420 | 最小 / 理想 / 最大 |
| `minimumWindow` | 900 × 560 | 最小窗口 |
| `defaultWindow` | 1280 × 800 | 首次打开的窗口尺寸 |
| `commandMaxHeight` | 132 | 检查器里命令行文本框的最大高度，超出后在框内滚动 |

## 字体（`Typography`）

全部使用系统字体（SF Pro / 苹方）和语义样式，跟随“文字大小”设置。

| 用途 | 样式 |
| --- | --- |
| 表格正文、名称 | `.body`（Table 默认） |
| 表格里的路径、命令、终端名 | `Typography.tableMono` = `.callout` 等宽 |
| 检查器标题 | `.title3` + `.semibold` |
| 检查器副标题 | `.callout`，`.secondary` |
| 检查器里的完整路径 | `.body` 等宽 |
| 命令行代码块 | `.callout` 等宽 |
| 所有会变化的数字（CPU、内存、PID、时长） | `.monospacedDigit()`，避免刷新时宽度抖动 |

规则：

- 正文用 Regular。只有标题和需要强调的数字（CPU ≥ 50%）用 Semibold。不要大面积使用粗体。
- 层级靠字号、字重和前景色层级（`.primary` / `.secondary` / `.tertiary`）建立，不靠背景色和边框。
- 辅助文字最低用 `.secondary`。`.tertiary` 只用于纯装饰性的提示（例如树形缩进的箭头）和“不可用”占位符（—）。
- 路径从开头截断（`.truncationMode(.head)`），保留最有辨识度的末尾。进程名从中间截断，命令从末尾截断。被截断的内容都能在悬停提示或检查器里看到全文。

## 颜色（`Palette`）

| 名称 | 值 | 含义 |
| --- | --- | --- |
| 主体文字 | `.primary` / `.secondary` / `.tertiary` | 系统前景层级 |
| 选中、链接 | 系统强调色 | 跟随用户的强调色设置 |
| `folder` | 强调色 | 工作目录的文件夹图标，和访达侧边栏一致 |
| `cpuElevated` | `.orange` | CPU ≥ 15% |
| `cpuHigh` | `.red` | CPU ≥ 50%（同时加粗） |
| `success` | `.green` | 操作成功的图标 |
| `failure` | `.red` | 操作失败的图标、“已结束”状态 |

全部是系统动态颜色，在浅色、深色和“增强对比度”下自动调整。**不要写死 RGB 值，也不要写死白色或黑色背景。**

系统进程在表格里用 `.secondary` 显示名称，以降低视觉权重。App 和命令行程序靠图标区分，不额外着色。

## 材质与 Liquid Glass

依据：Apple HIG “Materials” 和 “Applying Liquid Glass to custom views”。

- **系统负责的玻璃**：工具栏、侧边栏、检查器、搜索框、菜单、弹窗。直接使用原生组件即可自动获得，不要再自己加材质。
- **自定义的玻璃只有一处：底部浮动反馈区**（`FloatingStatusBar`）。
  - 它浮在内容之上、临时出现，属于 HIG 所说的“功能层”。
  - “已暂停”胶囊和操作反馈胶囊放在同一个 `GlassEffectContainer(spacing: 8)` 里，各自有 `glassEffectID`。同时出现时两者会融合，一个消失时会分离。
  - 反馈胶囊用 `.regular.interactive()`，可以点按关闭；“继续”按钮用 `.glassProminent`。
- **禁止**：在内容层（表格、Form）使用玻璃；在玻璃上再叠玻璃；用半透明白色矩形或渐变模拟材质。
- 减少透明度、增强对比度：系统材质和 `glassEffect` 会自动适配，不需要额外处理。

## 动效（`Motion`）

| 名称 | 定义 | 用途 |
| --- | --- | --- |
| `quick` | `.snappy(duration: 0.16)` | 悬停、按下 |
| `state` | `.smooth(duration: 0.22)` | 状态切换、数字变化、加载 → 内容 |
| `layout` | `.spring(duration: 0.32, bounce: 0.12)` | 面板展开、树形切换、侧边栏目录增减 |
| `overlay` | `.spring(duration: 0.36, bounce: 0.18)` | 浮层出现和消失 |

规则：

- 动画只用于帮助理解变化，不做持续播放的装饰动画。
- 每 2 秒的数据刷新**不加动画**，避免表格一直在动。只有用户主动改变查询条件（例如切换树形）时才对布局做动画。
- 检查器里的 CPU 和内存用 `.contentTransition(.numericText(value:))` 平滑过渡数字。
- 符号动画：刷新按钮 `.symbolEffect(.rotate, value:)`，暂停/继续 `.contentTransition(.symbolEffect(.replace))`，反馈图标 `.symbolEffect(.bounce)`。
- “减弱动态效果”开启时，浮层改为纯淡入淡出（`Motion.overlayTransition(reduceMotion:)`）。

## 图标（`Symbol`）

- 功能图标一律使用 SF Symbols，名字集中在 `Symbol` 里，同一含义在各处用同一个符号。
- 进程图标：App 使用它自己的图标（`NSWorkspace.icon(forFile:)`）；命令行程序使用系统的“Unix 可执行文件”图标，和访达一致；系统进程使用 `gearshape`。图标按路径缓存（`IconProvider`）。
- 选中、开启状态使用 Fill 变体（例如“仅我的进程”开启时用 `person.crop.circle.fill`）。
- 只有图标的按钮必须有 `.help()` 提示和无障碍标签（`Label` 自动提供）。

## 组件

| 组件 | 位置 | 说明 |
| --- | --- | --- |
| `ProcessIcon` | Components.swift | 进程图标，16 / 40pt |
| `DirectoryLabel` | Components.swift | 文件夹符号 + 缩写路径，悬停显示完整路径 |
| `FloatingStatusBar` | Components.swift | 底部的 Liquid Glass 反馈区 |
| `ProcessMenu` | ProcessTable.swift | 进程右键菜单，表格和检查器共用 |
| `SectionHeader` | InspectorView.swift | 右侧带图标按钮的 Section 标题 |

## 状态清单

每个主要界面都要处理以下状态：

| 状态 | 处理方式 |
| --- | --- |
| 加载 | 400ms 内不显示任何东西（避免闪烁），之后显示小号 `ProgressView` |
| 失败 | `ContentUnavailableView`，说明原因，提供“重试” |
| 空 | `ContentUnavailableView`，按原因给出说明和下一步操作 |
| 搜索无结果 | `ContentUnavailableView.search(text:)` |
| 无权限 | 用锁图标说明原因，并告诉用户怎么办（以 root 运行） |
| 进程已结束 | 检查器保留最后的信息，图标变灰，副标题标红“已结束”，操作按钮禁用 |
| 成功或失败反馈 | 底部浮层，成功 2.2 秒后消失，失败 5 秒，点按可立即关闭 |

## 可访问性

- 所有控件使用原生组件，保留键盘导航、焦点环和 VoiceOver 行为。
- 只有图标的按钮通过 `Label` 提供文字标签；表格单元格合并为一个无障碍元素。
- 不用颜色作为唯一的信息来源：CPU 偏高同时用数字和颜色，“已结束”同时有文字。
- 支持“减弱动态效果”、“减少透明度”和“增强对比度”（后两者由系统材质自动处理）。
