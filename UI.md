# AITranslator → Rust + GPUI 重构提示词

给编码 Agent（Claude Code / Codex / Cursor）分步执行的 vibecoding 提示词。
旧工程：WPF (.NET 8) 的 AITranslator v2.2.3（重构完成后已从仓库移除，仅作历史对照，不再修改）。
新工程：Rust + [gpui-kit](https://github.com/longbridge/gpui-kit)（GPUI 的组件库与设计系统）。
原则：**布局骨架不动，视觉换成 GPUI Kit 的语言——扁平、中性、克制、暗色优先；文案保持原味，不要 AI 味。**

**目标平台：Windows 桌面应用（Windows 10/11 x64）**
**开发与构建环境：Windows 下的 WSL（WSL2 Linux 发行版内交叉编译）；不构建、不交付 Linux 桌面版。**

---

## 0. 使用方法

### 0.1 开发与构建环境（Windows 下的 WSL）

- 宿主机是 Windows 10/11，源码和构建都在 WSL2 的 Linux 发行版内完成；最终交付物是 Windows x64 的 `aitranslator.exe`，不是 Linux 可执行文件。
- WSL 内工具链：`x86_64-w64-mingw32-gcc` / `x86_64-w64-mingw32-windres`（mingw-w64 交叉编译）；`gpui_renderer_d3d11` 的 16 个 HLSL `.cso` 用 Windows SDK 的 `fxc.exe` 预编译到 `GPUI_SHADERS_DIR`（release 交叉编译必需，完整脚本见 `aitranslator-rs/README.md`）。
- 构建命令（在 `aitranslator-rs/` 目录执行）：
  ```bash
  GPUI_SHADERS_DIR=/tmp/gpui_shaders cargo build --release --target x86_64-pc-windows-gnu
  ```
- 发布：只把 `target/x86_64-pc-windows-gnu/release/aitranslator.exe` 复制为 `/code/AITranslator/Release/aitranslator.exe`；`Release/` 下同时保留 `模板/`、`加载器/`、`Config.json`、`翻译数据/`，保证解压即用。
- Windows 资源：exe 使用 `windows_subsystem = "windows"`（不弹控制台），嵌入多尺寸 `assets/Icon.ico`（16/20/24/32/40/48/64/128/256，图标组 ID 1，资源管理器、任务栏、托盘共用）、版本信息 `1.0.0`（随 `Cargo.toml` 版本）和 PerMonitorV2 DPI manifest。
- 清晰度：Windows 下使用系统 `Microsoft YaHei UI` 字体，关闭 ClearType 子像素渲染并统一为灰度抗锯齿（`TextRenderingMode::Grayscale`），避免暗色主题与 125%/150% 缩放下出现彩边、锯齿；SVG 图标按 2x 超采样绘制。
- 验收在 Windows 宿主机运行 `Release/aitranslator.exe`；WSL 内只做交叉编译、clippy/单测和临时调试。不要保留或交付 Linux 版的 `target/debug/aitranslator`，收尾时清理 Linux 构建产物，只保留 Windows 目标产物。

1. 新建 `aitranslator-rs/`，与旧工程并列；旧 WPF 工程只读，重构完成后已移除。
2. 先让 Agent 安装并通读 gpui-kit 的两个 skill（**API 以本地 cargo 依赖的实际源码/文档为准，禁止凭记忆写接口**）：

   ```bash
   npx skills add longbridge/gpui-kit
   ```

3. 把旧工程的 `模板/`、`加载器/`、`内置参数/` 原样复制到 `aitranslator-rs/assets/`（中文目录名、JSON 结构一律不改）。
4. 按 **P0 → P13** 顺序投喂，每条提示词都通过「验收」再进下一条。
5. 规格冲突时：以本文件 §2、§3 为准；本文件没写的交互细节，以旧代码的实际行为为准，不许自由发挥。

---

## 1. 项目速写

### 1.1 它是什么

Windows 10/11 x64 桌面端本地 / OpenAI 兼容接口的大语言模型批量翻译工具，支持四类文件：MTool 导出的 JSON（KV）、Translator++ 导出的 CSV 文件夹（Tpp）、SRT 字幕、TXT 文本。
单窗口 400×600 无边框常驻工具：左侧 6 个图标视图，中间列表与参数面板，底部常驻模型加载条。

### 1.2 代码地图（旧 → 新）

| 旧文件 | 职责 | 新模块 |
| --- | --- | --- |
| `Window_Main.xaml(.cs)` | 主窗、拖拽、视图切换、拖放建任务、托盘 | `ui/shell.rs`、`app.rs` |
| `View/UserControls/UserControl_TranlatingView.xaml` | 未完成任务列表 | `ui/views/translating.rs` |
| `View/UserControls/UserControl_CompletedView.xaml` | 已完成列表 | `ui/views/completed.rs` |
| `View/UserControls/UserControl_ManualTranslateView.xaml` | 手动翻译 | `ui/views/manual.rs` |
| `View/UserControls/UserControl_LogsView.xaml` + `Controls/LogView.cs` | 日志 | `ui/views/logs.rs` |
| `View/UserControls/UserControl_SetView.xaml` | 设置 | `ui/views/settings.rs` |
| `View/UserControls/UserControl_Template.xaml` | 模板 | `ui/views/template.rs` |
| `View/UserControls/UserControl_ModelLoader.xaml` | 模型加载面板 | `ui/model_panel.rs` |
| `View/Windows/*.xaml`（10 个） | 二级窗口 | `ui/dialogs/*.rs`（改为模态 Dialog） |
| `View/Controls/*`、`View/Style/*` | 自绘按钮 / 侧栏 / 开关 / 样式 | `theme.rs`、`ui/widgets.rs` |
| `View/Models/ViewModel*.cs` | MVVM 状态与命令 | `app.rs`、`core/store.rs` |
| `View/Models/TranslationTask.cs` | 任务状态机与动作 | `core/task.rs`、`engine/scheduler.rs` |
| `Translator/**` | 加载器、翻译、读写、预处理 | `engine/*`、`core/translate_data.rs` |
| `Translator/Tools/ExpandedFuncs.cs`、`Pretreatment/Preprocessor.cs` | 规则脚本执行、替换词 | `engine/rules.rs` |

### 1.3 界面清单

- **主窗**：400×600，无边框，不可缩放，居中。自上而下：标题栏 30 → [侧栏 50 | 区块头 48 + 内容区]；底部模型加载条 24（收起时横跨整窗 400 宽，展开时向上覆盖内容）。
- **六个视图**（侧栏切换）：未完成 / 已完成 / 手动翻译 / 设置 / 模板 / 日志。
- **底部模型加载面板**：通讯器类型（内置加载器 / OpenAI）、模型文件与加载进度、对话格式、GPU Layer Count、Context Size、更多配置、加载/卸载/取消、自动加载开关、加载器预设行（新建/重命名/删除/保存/设为默认）。
- **10 个二级窗口**：消息、确认清除、软件声明、检查更新、任务设置、手动翻译设置、更多 LLama 配置、加载器配置命名、清理规则测试、结果校验测试。

### 1.4 数据与状态

- 数据根目录 = 可执行文件所在目录（便携式，不用当前工作目录）：
  - `Config.json`：`{ AgreedStatement, Set{...}, DefaultCommunicator }`
  - `翻译数据/<8.3 随机名>/`：`原始数据.*`、`清理后的数据.*`、`翻译成功.*`、`翻译失败.*`、合并输出（原文件名）、`配置文件.json`
  - `模板/<模板名>.json`（模板配置）、`模板/<模板目录>/{提示词,名词替换,清理规则,校验规则}/`
  - `加载器/*.json`（通讯器预设，含 `TGW.json`）、`加载器/内置加载器/对话格式/*.csx`
  - `内置参数/屏蔽列表.json`
- **JSON 字段与枚举必须兼容旧版**（Newtonsoft 默认：PascalCase 字段名、枚举写整数）：
  - `TaskState`：0 Initialized 已初始化｜1 Cleaning 清理中｜2 WaitTranslate 等待翻译｜3 Translating 正在翻译｜4 WaitPause 正在暂停｜5 Pause 暂停｜6 WaitMerge 等待合并｜7 Merging 正在合并｜8 Completed 已完成
  - `TranslateDataType`：0 Unknow｜1 KV（MTool json）｜2 Tpp（T++ csv 文件夹）｜3 Srt｜4 Txt
  - `CommunicatorType`：0 LLama｜1 OpenAI
  - `配置文件.json`：`{ FileName, TemplateConfig, TranslateType, Progress, Replaces, State }`
  - 模板配置：`{ TemplateDic, PromptTemplate, ReplaceTemplate, VerificationTemplate, CleanTemplate, HistoryCount, TranslatePrams_FirstMult, TranslatePrams_FirstSingle, TranslatePrams_Retry }`；每组翻译参数 = `{ MaxTokens, Temperature, FrequencyPenalty, PresencePenalty, TopP, Stops }`
  - `ConfigSave_Set`：`DefaultTemplate_MTool/Tpp/Srt/Txt, TranslateFailedAgain, TranslateFailedTimes, AutoShutdown, MaxWorkers`（`MaxWorkers` 默认 8，范围 1–64）
  - 通讯器预设：`{ CommunicatorType, ModelPath, InstructTemplateName, GpuLayerCount, ContextSize, FlashAttention, AutoLoadModel, Model, ApiKey, ServerURL, ExpendedParams, DisableThinking }`（`DisableThinking` 默认 true）
- **翻译管线**：原始数据 → 清理（只做一次，存「清理后的数据」）→ 批量合并翻译（FirstMult）→ 未命中/失败转逐句（FirstSingle）→ 规则校验 → 失败项重试（Retry）→ 落盘「翻译成功 / 翻译失败」→ 合并输出（有失败项先弹确认）。同一时刻只跑一个任务，其余排队 `WaitTranslate`。
- **并发翻译**：按设置中的 `MaxWorkers`（1–64，默认 8）用线程池并发处理翻译批次；每批请求内串行完成校验与重译，结果回到主线程串行落盘与更新进度；DeepSeek / TokenHub 自动限制不超过 4 并发以保护 Prompt Cache。失败任务通过 401/403 不重试、429 退避（1.5s/3s）、其他错误指数退避并加抖动。
- **关闭思考模式**：`DisableThinking=true` 时按模型/服务商自动追加请求字段：GLM/MiniMax `thinking={"type":"disabled"}`，Qwen/Kimi `enable_thinking=false`，DeepSeek V4 `thinking={"type":"disabled"}`（reasoner/R1 强制思考模型跳过），本地 vLLM/SGLang 的 Qwen 追加 `chat_template_kwargs={"enable_thinking":false}`。
- **通讯器**：OpenAI 兼容 HTTP（POST 到填写的 Base URL + `/chat/completions`，Bearer；`ExpendedParams` 是合并进请求体顶层的 JSON 片段；连接超时 5 秒、读取超时 60 秒；失败按上述策略重试 3 次）；内置 LLama（GGUF、GPU 层数、上下文长度、FlashAttention、对话格式、加载进度）。
- **规则脚本**：清理规则、结果校验、对话格式三处旧版是 Roslyn `.csx`，Rust 进程不能直接跑，按 §1.5 决策处理。
- **Windows 绑定**：explorer 打开文件/目录、`shutdown.exe` 自动关机、托盘、GitHub Releases 更新检查（`Kun-ov0/AITranslator_Rust`，UA `Tauri-fetch`）。

### 1.5 已定决策（不要重新讨论）

1. 尺寸与布局骨架照旧（§3）；视觉、图标、控件、圆角、字体按 §2。渐变、紫色标题栏、半透明叠层、Garamond 字体、字符按钮（▶ ‖ × +）全部去掉。
2. 不透明窗口，不做透明圆角壳；暗色是唯一交付主题，亮色 token 留齐即可。
3. 10 个二级窗口一律改为同窗口内的模态 Dialog（gpui-kit Dialog），不再开系统小窗。
4. `.csx` 不解释执行：现有内置脚本（ChatML、Gemma2；清理：默认/游戏/不清理；校验：不校验/文本/字幕/游戏）逐一翻成 Rust 内置规则，用 `RuleEngine` trait 隔离并用单测钉死行为。模板指向不存在的内置规则时直接报错「规则模板 [名] 暂不支持」，不许静默降级。
5. 本地推理用 llama.cpp 的 Rust 绑定（如 `llama-cpp-2`），放在可选 feature 后；OpenAI 通讯器不依赖它。
6. 打开文件/目录用 `opener` 跨平台；自动关机只在 Windows 生效，其他平台禁用并提示。

---

## 2. 视觉与文案（GPUI 化、去 AI 味）

### 2.1 保留 / 改变

| 保留（布局骨架） | 改变（GPUI 化） |
| --- | --- |
| 400×600 固定窗、30 标题栏、50 侧栏、48 区块头、24 底部模型条 | 渐变背景、紫色标题栏 → 三层中性表面 + 1px hairline |
| 6 个侧栏图标、顺序、50×50 命中区 | 选中态用本项圆角 4 的强调色浅底，**不要**左侧竖条 / 下划线 |
| 各视图区块顺序、动作位置、按钮宽高（32 / 64） | 12.5px 胶囊输入框、2/3/5/12.5px 混用圆角 → 统一 4/6/8 |
| 任务卡 52 高、底部进度条、右侧固定动作列 | 字符按钮 ▶ ‖ × + → Lucide 图标；原生白底下拉 → gpui-kit Select/菜单 |
| 底部模型条收起/展开覆盖内容的行为 | 半透明叠层与 0.1px GroupBox 描边 → 实色卡片 + 1px border；十字分隔线删除 |
| 中文文案用词与 Tooltip 原文 | 10px 小字 → 最小 11px；Garamond 品牌字体 → 系统 UI 字体 600 |
| | 文本字符 `[?]` → `circle-help` 图标 + Tooltip；`[?]` 不再出现在界面上 |

### 2.2 令牌（十六进制只允许出现在 `theme.rs`）

暗色主题（映射到 gpui-kit `Theme` 的语义槽，字段名以本地版本源码为准；不要沿用 gpui-kit 默认蓝色 primary）：

| token | 值 | 用途 |
| --- | --- | --- |
| `bg` | `#141821` | 窗口 / 内容区底色 |
| `chrome` | `#0F131A` | 标题栏、侧栏、底部模型条 |
| `surface` | `#1A202C` | 卡片、输入框、分组容器 |
| `surface-hover` | `#202838` | 行 / 卡片 hover |
| `raised` | `#232C3C` | 下拉、弹层、展开面板、对话框 |
| `border` | `#2A3444` | 1px 分隔线、卡片边 |
| `border-strong` | `#3B4860` | hover 边框、输入框边框 |
| `text` | `#E7ECF3` | 主文字、图标 |
| `text-muted` | `#9AA7BA` | 次要文字、状态、占位 |
| `text-disabled` | `#5D6A7E` | 禁用文字 / 图标 |
| `accent` | `#7283F5` | 主按钮、选中、进度、焦点 |
| `accent-hover` | `#8695F8` | 强调 hover |
| `accent-soft` | `rgba(114,131,245,0.16)` | 选中背景 |
| `danger` | `#F06A72` | 错误、破坏性操作 |
| `warning` | `#E5A84A` | 警告 |
| `success` | `#4FC08D` | 成功、校验通过 |
| `focus` | `#9AA8FF` | 2px 焦点环 |
| `track` | `#283244` | 进度条 / 滑轨底 |
| `scrim` | `#000000` 66% | 模态遮罩 |

- 亮色不交付视觉，但按同一语义补一套值（bg `#F5F6F8`、surface `#FFFFFF`、text `#1C2430`、accent `#4F5FD8` …）。
- 字体：系统 UI 字体（Windows「Microsoft YaHei UI」/ macOS「PingFang SC」/ Linux「Noto Sans CJK SC」），**不打包字体文件**；百分比、速度、参数数值列用系统等宽字体。
- 抗锯齿：Windows 下统一 `TextRenderingMode::Grayscale`（不用 ClearType 子像素），暗色底与 125%/150% 缩放下无彩边、无明显锯齿；SVG 图标走 GPUI 的 2x 超采样。
- 字号阶梯只有五档：11（辅助/版本/tooltip）、12（正文/列表/标签）、13（按钮/输入）、14（标题栏品牌 600）、15（区块标题 600）。
- 间距只取 2 / 4 / 6 / 8 / 12 / 16 / 24；圆角只取 4 / 6 / 8；**不用胶囊圆角**。
- 动效只表达状态：hover 100ms、开关与面板展开 160ms、窗显隐 200ms；不加装饰动画。
- 强调色只给：主按钮、当前选中、进度填充、焦点环。其余一律中性灰阶。
- **禁用**：渐变、发光、毛玻璃、彩色状态徽章、卡片阴影（只有下拉 / 面板 / 对话框可有一层阴影）、超过 8px 的圆角。

### 2.3 控件对照（WPF → gpui-kit）

| 旧控件 | GPUI 方案 |
| --- | --- |
| 无边框透明 Window + 渐变 Border | `WindowOptions` 关系统标题栏，不透明窗；根 `div` 用 `bg` / `chrome` |
| `SidebarRadioButton` | 自建 `RailItem`（50×50），选中 = `accent-soft` 底 + `accent` 图标；带 Tooltip |
| `ViewButton` | gpui-kit `Button`：ghost（纯图标/工具条）、outline（带文字）、primary（每个区域至多一个） |
| `CheckButton`（新建下拉） | `Button` + `DropdownMenu` / `Popover`，展开期间保持 pressed 态 |
| `ToggleButton`（自动加载） | `Switch` + 状态文字（开「自动加载」/ 关「手动加载」） |
| `ComboBox` | `Select` |
| `CheckBox`（重翻、自动关机） | `Checkbox` |
| Slider + 右侧 TextBox | `Slider` + 44px 数字 `Input`（等宽），双向同步、失焦夹取 |
| TextBox / 多行 | `Input` / `Textarea` |
| `ProgressBar` | `Progress`（3px 高） |
| `GroupBox`（0.1 描边） | 分组容器：12px muted 标题（可带 help）+ `surface` / `border` 卡片，不嵌套卡片 |
| `ScrollViewer` / `ListBox` | `Scrollable` / `VirtualList`（任务、日志） |
| `Popup` | 锚定菜单 / `Popover`，暗色 `raised` 底 |
| `Window_*` 小窗 | 同窗口模态 `Dialog`（280 / 320 / 400 宽） |
| `OpenFileDialog` / `OpenFolderDialog` | `rfd` |
| `Process.Start("explorer.exe")` | `opener` |
| `TaskbarIcon` | `tray-icon`（P13） |

### 2.4 图标对照（一律 Lucide，gpui-kit 自带资源；不要手画 SVG path）

| 位置 | 图标 |
| --- | --- |
| 侧栏：未完成 / 已完成 / 手动翻译 / 设置 / 模板 / 日志 | `list-todo` / `circle-check` / `languages` / `settings` / `braces` / `scroll-text` |
| 标题栏：检查更新 / 软件声明 / 最小化 / 关闭 | `arrow-down-to-line` / `info` / `minus` / `x` |
| 未完成头：全部开始 / 全部暂停 / 新建 / 下拉 | `play` / `pause` / `plus` / `chevron-down` |
| 新建菜单：文件 / 文件夹 | `file-text` / `folder` |
| 已完成头：清空 | `trash-2` |
| 设置 / 模板头：应用 / 保存 / 打开文件夹 | `check` / `save` / `folder-open` |
| 手动翻译头：设置 | `sliders-horizontal` |
| 任务卡：设置参数 / 重翻错误 / 合并 / 打开文件夹 / 开始·暂停 / 删除 | `sliders-horizontal` / `rotate-ccw` / `git-merge` / `folder-open` / `play`·`pause` / `x` |
| 对话格式：查看 / 打开文件 / 打开文件夹 | `eye` / `file-text` / `folder-open` |
| 模型面板：更多 / 选择模型 / 新建 / 重命名 / 删除 / 保存 / 设为默认 | `settings-2` / `folder-open` / `plus` / `pen-line` / `trash-2` / `save` / `flag` |
| 测试 | `flask-conical` |
| 帮助 `?` | `circle-help` |
| 展开 / 收起、成功 / 失败 | `chevron-up`·`chevron-down`、`circle-check` / `circle-x` |

### 2.5 文案规则（去 AI 味）

1. **界面文案保持旧版用词**，只做规范化：去掉感叹号；省略号用 `…`；中文句子用中文标点；`?` 提示从 `[?]` 文本改成 `circle-help` 图标 + Tooltip（Tooltip 内容照抄旧版，换行拆成多行）。
2. 禁止出现：智能、一键、轻松、高效、全新、强大、优雅、流畅体验、升级、欢迎使用、让我们、之旅、开启、赋能、释放、尽在掌握；禁止 emoji（✨🚀🎉 等一切）；禁止用 emoji 或字符充当图标。
3. 禁止新增旧版没有的模块：欢迎横幅、引导页、统计卡片、搜索框、主题切换、侧栏折叠、设置搜索、红点/数字徽章、庆祝动画。
4. 空状态只写一行事实 + 至多一行操作提示，规格见各视图提示词；不写营销句。
5. 错误提示 = 发生了什么 + 下一步，沿用旧版句式（如「请先加载模型」「任务[x]文件夹已被删除，无法打开文件夹，此任务将被删除」）。
6. Tooltip 只给纯图标按钮、`?` 帮助和有隐藏规则的控件；普通带文字按钮不解释常识。
7. 状态不用彩色徽章表达：状态文字 + 需要时一个小圆点（6px），颜色不单独承载含义。

---

## 3. 布局常量与线框

| 项 | 值 | 来源 |
| --- | --- | --- |
| 窗口 | 400×600，不可缩放，无边框，居中 | `Window_Main.xaml` |
| 标题栏 | 高 30；整条可拖拽；右侧 4 个 24×24 命中区，间距 2，右边距 4 | RowDefinition 30 |
| 侧栏 | 宽 50；6 项各 50×50；图标 18；右侧 1px border | StackPanel Width=50 |
| 区块头 | 高 48；标题 15 semibold，左内边距 12；动作右内边距 8，按钮高 32 | Grid Height=48 |
| 内容区 | 350 × 498（模型条收起时）；左右内边距 6 | DockPanel Margin bottom 24 |
| 底部模型条 | 宽 400（横跨整窗底部），高 24；展开面板向上覆盖内容，宽 400，高随内容（约 250–330） | `UserControl_ModelLoader` |
| 任务卡片 | 宽 340；高 52；卡片间距 4；内边距 10/8；底部进度条高 3 | ListBox ItemTemplate |
| 按钮 | 头部纯图标 32×32、带字 64×32；卡片动作 24×24；表单内动作 20×20 或 25×25 | 各 XAML |
| 对话框 | 280（声明、更新）/ 320（其余短表单）/ 400（任务设置） | View/Windows/*.xaml |

```
┌──────────────────────────────────────────────┐
│   AI Translator  v1.0.0                      │ 30  标题栏（可拖拽）
├──────┬───────────────────────────────────────┤
│      │ 未完成              ▶  ‖  ＋新建 ▾     │ 48  区块头：标题 + 当前视图动作
│  ·   │───────────────────────────────────────│
│ 栏目 │ ┌───────────────────────────────────┐ │
│ 50   │ │ 文件名.txt              ⋯ 动作列   │ │ 52  卡片（间距 4）
│ 图标 │ │ 42.18%   正在翻译   18.6 条/秒      │ │
│      │ │ ▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░░░░░░░░░░░░ │ │
│      │ └───────────────────────────────────┘ │
├──────┴───────────────────────────────────────┤
│ ▲ 未加载模型                                  │ 24  模型条（收起），展开时向上覆盖内容
└──────────────────────────────────────────────┘
```

---

## 4. 提示词

> 每条提示词整段复制给 Agent。默认工作目录是 `aitranslator-rs/`。

### P0 · 工程骨架

```text
先读 UI.md 的 §1、§2.1，并安装/阅读 gpui-kit 的两个 skill（gpui-kit、gpui-kit-design-guides）。API 以本地 cargo 依赖的实际源码为准。

任务：在 aitranslator-rs/ 新建 Rust 工程骨架，能编译运行出一个空的 400×600 主窗口。

要求：
1. 单个二进制 crate，包名 aitranslator；依赖只加 gpui-kit（默认特性：component + assets）、serde、serde_json、thiserror。后续提示词按需再加。
2. 目录：
   src/main.rs, src/app.rs, src/theme.rs
   src/core/{mod,task,store,config,templates,translate_data}.rs
   src/engine/{mod,communicator,instruct,rules,scheduler,mail}.rs（先留空模块）
   src/ui/{mod,shell,sidebar,header,model_panel,widgets}.rs
   src/ui/views/{mod,translating,completed,manual,logs,settings,template}.rs
   src/ui/dialogs/mod.rs
   assets/（模板、加载器、内置参数，从旧仓库原样复制，中文名不改）
   tests/fixtures/（空目录）
3. main：gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(...)；启动时 gpui_kit::init(cx)；打开一个居中窗口：400×600、无系统标题栏、不可缩放，背景用 theme 的 bg，标题 "AI Translator"。
4. release 构建不弹控制台（windows_subsystem）。

验收：
- cargo run 打开 400×600 空窗，居中，无原生标题栏。
- cargo clippy -- -D warnings 与 cargo test 通过。
- 目录结构与上面一致；没有多余依赖。

禁止：提前画任何页面；引入 WebView、CSS、JS 运行时；写 TODO 占位后声称完成。
```

### P1 · 设计令牌与主题

```text
先读 UI.md §2.1–§2.4、§3，以及 gpui-kit 的 Theme 与 Style 文档/skill。

任务：实现 src/theme.rs 与 src/ui/widgets.rs。全应用只从这里取颜色、尺寸、字体、动效。

要求：
1. 把 §2.2 的暗色令牌映射到 gpui-kit Theme 的语义槽（background、foreground、border、input、primary、danger、warning、success、muted、sidebar、group_box、popover 等，字段名以本地版本源码为准）。默认且唯一交付 ThemeMode::Dark；亮色按同一语义补一套值，不验收视觉。不要沿用 gpui-kit 默认的蓝色 primary。
2. 字体：系统 UI 字体（中文优先 Microsoft YaHei UI / PingFang SC / Noto Sans CJK SC），不打包字体文件；百分比、速度、参数数值用系统等宽字体。字号只用 11/12/13/14/15 五档，标题 600 字重。
3. 布局常量集中定义（f64）：TITLEBAR_H=30, RAIL_W=50, HEADER_H=48, MODEL_BAR_H=24, CONTENT_PAD=6, CARD_H=52, CARD_GAP=4, DIALOG_W_SM=280, DIALOG_W_MD=320, DIALOG_W_LG=400。
4. 圆角只用 4/6/8；间距只用 2/4/6/8/12/16/24；动效 100ms（hover）、160ms（开关/展开）、200ms（窗显隐）。
5. widgets.rs 提供最小原语，每个都带 hover / focus-visible / disabled 三态：
   - icon_button(icon, tooltip, size)
   - text_button(icon?, label, variant, size)（variant：ghost / outline / primary）
   - section(title, help?, child)（12px muted 标题 + 内容，可带 circle-help 帮助图标）
   - hairline()、field_row(label, control, width)、help_tip(text)
6. 十六进制颜色只允许出现在 theme.rs；其他文件禁止 #rrggbb / rgb() / rgba() 字面量，禁止写死字号与圆角，禁止渐变、发光、毛玻璃、卡片阴影（下拉 / 面板 / 对话框允许一层阴影）。

验收：
- grep 验证 src/theme.rs 之外没有 #rrggbb、rgb(、rgba(。
- 任一原语三态肉眼可分；焦点环为 2px accent 外描边。
- cargo clippy -- -D warnings 通过。

禁止：另起一套平行于 gpui-kit 的 Theme；为单个控件发明新圆角或新字号；把强调色用于装饰。
```

### P2 · 主壳

```text
先读 UI.md §3 的线框与常量表，以及旧 Window_Main.xaml（只看布局结构与拖拽/切换逻辑，不学配色和控件外观）。

任务：实现主窗口外壳与六个视图的切换骨架。

要求：
1. 结构：标题栏 30；下一行 = 左侧栏 50 + 右列（区块头 48 + 内容区）。底部模型条宽 400，横跨整个窗口底部（覆盖侧栏底部 24px），绝对定位贴底；内容区底部预留 24px，列表不被收起状态的模型条遮住。模型条在 P10 实现，这里先放 24px 空条占位。
2. 标题栏：整条可拖拽移动窗口（start_window_move），按钮区不触发拖拽。中间：品牌 "AI Translator"（14 semibold）+ 版本 "v1.0.0"（11 muted）+ 可选 "Beta"（11 muted）。右侧 4 个 24×24 图标按钮，间距 2，右边距 4：检查更新 arrow-down-to-line｜软件声明 info｜最小化 minus｜关闭 x。hover：图标变 text 色 + 8% 白底；关闭按钮 hover 用 danger。均带中文 tooltip（检查更新 / 软件声明 / 最小化 / 关闭）。
3. 侧栏：宽 50，底色 chrome，右侧 1px border。6 项自上而下各 50×50、图标 18：未完成 list-todo｜已完成 circle-check｜手动翻译 languages｜设置 settings｜模板 braces｜日志 scroll-text。选中态 = 本项圆角 4 的 accent-soft 底 + accent 图标（不要左侧竖条、不要下划线）；hover = 8% 白底；tooltip 为对应中文名。
4. 区块头：高 48，左内边距 12，标题 15 semibold；右侧动作插槽右内边距 8；底部 1px border。标题依次：未完成 / 已完成 / 手动翻译 / 日志 / 设置 / 模板。
5. 切换：AppState 里 ActiveView 枚举，默认 未完成；点击与 Ctrl+1…Ctrl+6 切换；切换不改变窗口尺寸与区块头高度。
6. 最小化 = 最小化窗口；关闭 = 退出程序（托盘行为 P13 接入）。本轮只做外壳与空视图占位，不画视图内容。

验收：
- 拖标题栏能移动；按钮不触发拖拽；六个视图可点击、可按 Ctrl+1..6 切换，selected 正确，焦点环可见。
- 100% 与 125% 缩放下 400×600 无错位、无滚动条。
- 没有任何渐变或半透明叠层。

禁止：侧栏折叠、搜索、头像、主题切换；改动 30/50/48/24 任一常量；自绘透明圆角窗壳。
```

### P3 · 数据层与本地存储

```text
先读 UI.md §1.4–§1.5；旧 View/Models/TranslationTask.cs、ViewModelManager.cs、Translator/Models/ConfigSave_*.cs、Translator/Models/PublicParams.cs、View/Models/Template.cs。

任务：实现 src/core/*，让 UI 不依赖翻译引擎也能跑真实数据；所有磁盘格式与旧版兼容。

要求：
1. config.rs：Config.json 结构与字段名照旧（PascalCase）：AgreedStatement、DefaultCommunicator、Set{ DefaultTemplate_MTool/Tpp/Srt/Txt, TranslateFailedAgain, TranslateFailedTimes, AutoShutdown, MaxWorkers }。缺字段用旧版默认值（重翻次数 3 / 并发数 8 / 模板名见 ConfigSave_Set 默认值）。保存为 2 空格缩进 UTF-8 无 BOM。
2. task.rs：TaskState（判别值 0..8，含中文标签）、TranslateDataType（0..4）、Task 结构（id=目录名、file_name、kind、state、progress、speed、template_name、replaces、dir）。配置文件 配置文件.json 字段：FileName / TemplateConfig / TranslateType / Progress / Replaces / State，枚举按整数读写。
3. store.rs：启动扫描 翻译数据/*/配置文件.json（按目录创建时间升序），State==Completed 进 completed，其余进 unfinished；提供 add_from_file(路径)（.json→KV、.srt→Srt、.txt→Txt）、add_from_folder(路径)（Tpp）、remove(task)（目录移入回收站，用 trash crate；失败返回错误，不静默删）。新任务目录名沿用 8.3 随机串风格。数据根目录 = 可执行文件所在目录（便携式），不是当前工作目录。新任务创建时把源数据复制/转换并落盘为 原始数据.*，并写入 配置文件.json，流程同旧 TranslationTask 构造函数。
4. templates.rs：扫描 模板/ 产出 TemplateConfigs（模板/<名>.json，结构化解析）、TemplateDics（模板/<目录>/{提示词,名词替换,清理规则,校验规则}）、InstructTemplates（加载器/内置加载器/对话格式/*.csx）、CommunicatorParams（加载器/*.json）；提供 reload() 供 1 秒轮询调用，变更时保留同名选中项。
5. AppState（src/app.rs）：ActiveView、Store、Settings、Templates、Communicator 状态（type、model_path、loaded/loading/progress、gpu_layer_count、context_size、flash_attention、auto_load、instruct_template、server_url、api_key、model、extra_params）、logs 环形缓冲（200 行）。所有变更通过回调/事件触发重绘；UI 不直接碰文件。
6. 为四类输入各放一份最小 fixture 到 tests/fixtures/（txt、srt、MTool json、T++ 文件夹）；再从旧仓库复制一份真实的 Config.json / 模板 / 加载器作为兼容样例。

验收：
- 单测：旧版样例 Config.json 与 配置文件.json 无损读入再写出（字段与枚举整数一致）；模板扫描得到 6 个模板配置、2 个模板目录、2 个对话格式；remove 的失败路径有测试。
- 空壳界面能读到 store 计数（可临时写进日志视图验证）。
- cargo clippy -- -D warnings、cargo test 通过。

禁止：改旧版目录名 / 文件名 / 字段名；global static mut 存状态；在渲染线程做文件 IO。
```

### P4 · 未完成任务视图

```text
先读 UI.md §2、§3；旧 UserControl_TranlatingView.xaml、TranslationTask.cs（动作与可用条件）、StartButtonTextConverter / TaskStateToStringConverter / TaskStateToEnableConverter。

任务：实现 ui/views/translating.rs —— 未完成列表、任务卡、区块头动作、新建下拉、拖放建任务。

要求：
1. 区块头动作（右对齐，高 32，间距 6）：
   - 全部开始：32×32 ghost 图标按钮 play，tooltip「全部开始」，无任务时禁用。
   - 全部暂停：32×32 ghost 图标按钮 pause，tooltip「全部暂停」，无任务时禁用。
   - 新建：64×32 outline 按钮（plus 14 +「新建」+ chevron-down 12），点击展开锚定下拉（至少 112 宽，raised 底，1px border，圆角 6，一层阴影）：
       「文件」（file-text），tooltip「从文件创建翻译任务，支持 json / srt / txt」→ rfd 多选，过滤 json/srt/txt；
       「文件夹」（folder），tooltip「从文件夹创建翻译任务，支持 T++ 导出的文件夹」→ rfd 选目录。
     点击外部、Esc、选中后关闭；展开期间触发按钮保持 pressed 态。
2. 列表：内容区左右内边距 6，卡片间距 4，虚拟列表。卡片 340×52，内边距 10/8，surface 底、1px border、圆角 6；hover 边框变 border-strong。
   卡片内容：
   - 第一行：文件名（12px text 色，单行省略，最大约 200px，tooltip 显示完整文件名）。
   - 第二行：百分比（等宽 12，宽 52，右对齐，{:.2}%）+ 状态中文（12 muted）+ 速度（仅 Translating 显示，等宽 12 muted，{:.1} 条/秒）。
   - 右侧动作列固定 24×24 图标按钮，间距 2，顺序固定：设置翻译参数 sliders-horizontal｜重翻错误部分 rotate-ccw｜合并 git-merge｜打开文件夹 folder-open｜开始/暂停 play·pause｜删除 x。显示与可用严格按旧版规则：
       设置：仅当状态不在 [WaitTranslate, Translating, WaitPause, WaitMerge, Merging, Cleaning] 时显示且可用；
       重翻错误部分、合并：仅当状态 == WaitMerge 时显示且可用；
       打开文件夹：始终显示可用；
       开始/暂停：WaitMerge / Merging 时隐藏且禁用；图标在 [WaitTranslate, Translating, WaitPause, Cleaning] 时为 pause（tooltip「暂停」），其余为 play（tooltip「开始」）；
       删除：始终显示可用，点击先弹确认（P11），确认后移除任务。
   - 底部进度条：贴卡片内底边，高 3，track 底，primary 填充，宽度 = progress%。
   - 状态文字：Initialized 已初始化｜Cleaning 清理中｜WaitTranslate 等待翻译｜Translating 正在翻译｜WaitPause 正在暂停｜Pause 暂停｜WaitMerge 等待合并｜Merging 正在合并。
3. 空状态：内容区居中，主行 12 muted「暂无未完成任务」，副行 11 muted「拖入 json / srt / txt 文件或 T++ 文件夹，或点击「新建」」。
4. 拖放：窗口任意位置拖入文件或文件夹 → 切到 未完成 并建任务；拖入悬停时窗口内沿 1px accent 描边 + 居中 12px「松开以创建任务」；不支持的类型忽略且不闪提示。文件夹按 Tpp 处理。
5. 动作接 AppState 命令；引擎未接入时命令只记日志并改状态占位，不许假装成功。

验收：
- 用 fixture 造 3 个任务（Translating / Pause / WaitMerge）：动作列可见性、图标、tooltip 逐项符合上表；进度与速度刷新不重建整表。
- 200 条任务滚动流畅；空状态与拖入悬停态正确。
- 100% 与 125% 缩放下卡片尺寸、文字不裁切（长文件名省略号）。
```

### P5 · 已完成视图

```text
先读 UI.md §2–§3；旧 UserControl_CompletedView.xaml。

任务：实现 ui/views/completed.rs。

要求：
1. 区块头动作：右侧 64×32 outline 按钮（trash-2 14 +「清空」），tooltip「清空全部已完成任务」，列表为空时禁用。点击 → 确认清除对话框（P11）→ 确认后逐个移除（含任务目录入回收站）。
2. 列表：与未完成卡片同宽同高（340×52）、同间距同圆角；不显示进度条和百分比。第一行文件名同规格；第二行「已完成」（12 muted，不加彩色徽章）。右侧两个 24×24：打开文件夹 folder-open、删除 x；删除同样走确认。
3. 空状态：居中 12 muted「暂无已完成任务」。
4. hover 只变边框为 border-strong，不做整块变色。

验收：
- fixture 含 2 个 Completed 任务时显示正确；清空按钮有内容才可点，确认后列表与磁盘目录都清掉；取消不改任何数据。
```

### P6 · 手动翻译视图

```text
先读 UI.md §2–§3；旧 UserControl_ManualTranslateView.xaml，以及 ViewModel/ViewModel_Communicator 里 ManualTranslating 与通讯器条件。

任务：实现 ui/views/manual.rs。

要求：
1. 区块头动作：右侧 64×32 outline 按钮（sliders-horizontal 14 +「设置」），打开手动翻译设置对话框（P11）。
2. 可用条件：enabled = 无进行中任务 && (通讯器不是内置 LLama || 模型已加载)。不满足时内容区降为禁用态（opacity 0.45，不可交互、不可聚焦）。
3. 顶部说明（12 muted，左右 12，上 12）：
   - 常显：「在下方输入要手动翻译的文本」
   - 有进行中任务时追加 danger 行：「手动翻译会和翻译任务抢占翻译资源，请先暂停翻译任务」
   - 内置 LLama 且模型未加载时追加 danger 行：「请先加载模型」
4. 主体（自上而下，左右 12，底 12）：
   - 输入框：flex:1，surface 底，1px border，圆角 6，内边距 8；Textarea 13px。
   - 翻译按钮：32 高，全宽，默认按钮，文案「翻译」；进行中小号 Spinner +「翻译中…」并禁用。
   - 输出框：flex:1，同输入框样式，只读，13px。
   - 错误行：翻译失败时在按钮下方显示 danger 12px 原文错误，不包装。
5. Ctrl+Enter 在输入框内触发翻译；空白输入不触发。
6. 接 AppState 手动翻译接口，结果写回输出框；未实现引擎时返回明确错误「翻译引擎未接入」。

验收：
- 三种状态（就绪 / 有任务 / LLM 未加载）下禁用与提示行逐项符合；长文本在输入框内滚动不撑破窗口；进行中按钮不能重复点击。
```

### P7 · 日志视图

```text
先读 UI.md §2–§3；旧 UserControl_LogsView.xaml 与 ObservableQueue 行为。

任务：实现 ui/views/logs.rs。

要求：
1. 区块头动作：右侧 64×32 outline 按钮（trash-2 14 +「清空」），清空环形缓冲。
2. 列表：虚拟列表，12px muted，行内边距 2/10，自动换行；行首时间戳沿用 `[yyyy-MM-dd HH:mm:ss]消息`。
3. 新日志：若当前贴底则自动跟随；用户上滚后停止跟随，不弹「回到底部」按钮；切回日志视图时回到贴底态。
4. 缓冲上限 200 行；为空时居中 12 muted「暂无日志」。
5. 背景用内容区 bg，不再叠加深色遮罩。

验收：
- 连续写入 500 行不卡顿、不跳动；上滚后不被强制拉底；清空后显示空状态。
```

### P8 · 设置视图

```text
先读 UI.md §2–§3；旧 UserControl_SetView.xaml、ViewModel_SetView.cs 的全部中文文案与 ToolTip。

任务：实现 ui/views/settings.rs。

要求：
1. 编辑模型：进入视图时从已保存设置复制一份草稿；修改只动草稿；区块头右侧 64×32 primary 按钮（check 14 +「应用」）仅在有改动时可点，点击写回并保存 Config.json，草稿归零；未应用离开视图则丢弃草稿（下次进入重新加载）。不要 toast。
2. 内容（Scrollable，左右 12、上下 12，分组间距 16）：
   a. section「默认模板」+ help「当您新建对应类型的任务时，会使用您选择的默认模板参数」。四行 field_row，label 宽 120：「MTool (json文件)」「T++ (csv文件夹)」「字幕 (srt文件)」「文本 (txt文件)」，各一个 Select（模板配置列表，显示 Name）。
   b. section「并发翻译」+ help「同时发出的翻译任务数（1–64）。LLM 建议 4–8；遇到限流/429 请降低并发数」：一行标签「并发数」+ Slider 1–64 + 44px 数字输入（双向同步）；默认 8。
   c. section「自动重翻失败部分」：标题旁 Checkbox「自动重翻失败部分」+ help「当翻译任务完成时存在翻译失败部分，不等待合并，而是将翻译失败的部分进行重新翻译」。一行：标签「重翻次数」+ Slider 1–10 + 44px 数字输入（双向同步）；未勾选时整行禁用；默认 3。
   d. 底部 Checkbox「全部翻译完成自动关闭电脑 (仅此次翻译生效)」。
3. 所有旧 `[?]` 改为对应标题/标签旁的 circle-help 图标 + Tooltip（原文），不写额外说明。
4. 校验：数值输入失焦夹取范围。

验收：
- 改动任一项 → 应用按钮亮起；点击后 Config.json 变化且按钮变灰；未应用离开再回来恢复已保存值；重翻次数随勾选禁用/启用。
```

### P9 · 模板视图

```text
先读 UI.md §2–§3；旧 UserControl_Template.xaml、ViewModel_DefaultTemplate.cs、ConfigSave_DefaultTemplate.cs，以及其中的 ToolTip 原文。

任务：实现 ui/views/template.rs。

要求：
1. 区块头（替换通用动作插槽）：[Select 185×32 模板配置] + [32×32 ghost folder-open，tooltip「打开文件夹」] + [64×32 outline save +「保存」]。切换模板加载对应内容（未保存改动丢弃）。保存按钮仅在有改动时可用，点击写回 模板/<名>.json 并回到干净态。
2. 内容（Scrollable，左右 12，分组间距 12，自上而下）：
   a. section「上下文记忆」+ help（两行：「软件在翻译时会将之前一定次数的翻译数据也发送至AI翻译服务」「能使翻译数据的一致性更强，但也会消耗更多的时间和性能」）。一行：Slider 0–50 + 44px 数字输入，双向同步，夹取 0–50。
   b. section「规则模板」+ help「您的翻译任务会按照您选择的模板进行翻译，您可以自己定义属于您的规则模板」。
      - 第一行：模板目录 Select（TemplateDics）。
      - 2×2 网格（gap 8），每格 = 12px 标签（带 help）+ 右侧 16px 图标动作 + 下方 Select：
        提示词：help「用于生成和模型的对话 / 不同的提示词会导致模型输出不同的结果」；动作 打开文件 file-text、打开文件夹 folder-open。
        名词替换：help「翻译时将部分名词替换成你想要的 / 修改替换词不会对已经被翻译的文本生效」；动作同上。
        清理校验：help「用于校验句子是否需要被清理，不需要翻译 / 清理只在最开始翻译时进行一次 / 并将结果保存到[清理后的数据]中」；动作 flask-conical「测试」、打开文件、打开文件夹。
        结果校验：help「用于校验句子是否翻译成功 / 修改结果校验规则不会对已经被翻译的文本生效」；动作 测试、打开文件、打开文件夹。
      「测试」打开对应测试对话框（P11）。不要旧版的十字分隔线，用留白与 hairline 区分。
   c. section「合并翻译」参数组（TranslatePrams_FirstMult）。
   d. section「逐句翻译」（FirstSingle）。
   e. section「重试翻译」（Retry）。c/d/e 结构相同：
      - 2 列网格，行距 8、列距 12：MaxTokens（1–8192，吸附 16/32/64/…/8192）、Temperature（0–2，步 0.1）、Frequency Penalty（−2–2，步 0.1）、Presence Penalty（−2–2，步 0.1）、Top P（0–1，步 0.05）。
      - 每项 = 11px muted 标签 + Slider + 44px 等宽数字输入（双向同步、失焦夹取）。
      - 底部：11px muted 标签「终结符」+ 多行 Textarea（每行一个，读入 Stops 数组，保存按行拆回）。
3. Select 选项来自模板目录实时扫描（1 秒轮询），按名称保留选中；目录消失时回退第一项或空。
4. 把「参数组」做成可复用组件（P11 的手动翻译设置也用它）。

验收：
- 三个参数组改动写回并重读一致；切换模板控件刷新；保存后的 JSON 与旧版 schema 一致；长 help 在 Tooltip 中完整可读、不撑破布局。
```

### P10 · 模型加载面板

```text
先读 UI.md §2–§3；旧 UserControl_ModelLoader.xaml、ViewModel_Communicator.cs、CommunicatorTypeToStringConverter.cs。

任务：实现 ui/model_panel.rs（收起条 + 展开面板 + 预设行）。

要求：
1. 收起条：宽 400、高 24、贴窗口最底、横跨侧栏与内容区；chrome 底，上边 1px border；整条是按钮：文字居中 12px muted，右侧 12px chevron-up/down。文案：
   - OpenAI：正在使用OpenAI模型通讯器
   - 内置且加载中：加载模型中… {:.2}%
   - 内置且已加载：已加载模型 [文件名]
   - 内置未加载：未加载模型
   hover 提亮文字；点击切换展开/收起。
2. 展开面板：锚底向上生长，宽 400，高随内容（约 250–330），raised 底，上边 1px border，顶部圆角 8，允许一层阴影；覆盖内容不挤压列表；展开/收起 160ms ease-out。
3. 面板内容（padding 16/12，自上而下）：
   a. 模式 Select（宽 120）：「内置加载器」「OpenAI」。模型已加载/加载中、有进行中任务、手动翻译中时禁用。
   b. OpenAI 区（仅 OpenAI 模式）：三行 field_row（label 宽 60）「请求地址」「API密钥」「模型」→ Input（server_url、api_key、model）；API 密钥下方为 Switch「自动关闭思考模式」（对应预设字段 `DisableThinking`，默认开启，help 说明按厂商追加 `thinking.type=disabled` / `enable_thinking=false` 等参数）；下方「额外参数」多行 Textarea（等宽 12，3 行高，ExpendedParams 原文）。有任务或手动翻译中时全部禁用。
   c. 内置区（仅内置模式）：
      - 模型文件按钮：全宽 30 高 outline，folder-open 14 + 文件名（basename；未选显示「选择模型文件」）；已加载/加载中禁用。下方 3px Progress，仅加载中或已加载显示。
      - 「对话格式」行：label + Select（占满剩余）+ 3 个 24×24 ghost 图标按钮：eye「查看」、file-text「打开文件」、folder-open「打开文件夹」；加载中/已加载禁用。
      - 两列并排滑杆组（gap 8）：GPU Layer Count（0–50，步 1）、Context Size（512–16384，步 512）。每组：11px muted 标签 + Slider + 44px 等宽数字输入（双向同步）。
      - 动作行：左 [settings-2+「更多」 outline 72×28] [加载按钮 primary 120×28]，右 [Switch + 文字：开「自动加载」/ 关「手动加载」] + circle-help（「是否在程序启动时自动加载模型」）。加载按钮三态：未加载→「加载模型」primary；加载中→「取消加载」outline；已加载→「卸载模型」outline；任务进行中或手动翻译中禁用加载/卸载。
   d. 预设行（仅当 无进行中任务 && 非手动翻译 && 未加载 && 非加载中）：Select 185（预设名）+ 25×25 ghost：plus「新建」、pen-line「重命名」（未选中禁用）、trash-2「删除」（未选中禁用）、save「保存」（未选中禁用）、80×25 outline flag+「设为默认」（tooltip「将当前选中的加载器配置模板设置为默认模板，软件启动时自动选择此模板」）。
      - 新建/重命名 → 命名对话框（P11）；重命名后重写 加载器/<名>.json。
      - 删除 → 先弹确认框（正文「配置删除后不可恢复，请确认是否要删除」），确认后删除当前预设文件并刷新列表，选中回退第一项。
      - 设为默认：若当前表单与已存预设不一致，提示「检测到当前加载器配置模板被修改，请先保存」；成功则写 Config.json 的 DefaultCommunicator 并提示「设置[名称]为默认加载器模板成功」。
   e. 等待遮罩：切换预设、保存、删除、加载模型初始化期间，面板内覆盖 scrim，居中 16px 文字「保存中...」「删除中...」或旧 WaitView 文案。
4. 状态读写全走 AppState；进度、加载完成、错误实时反映到收起条与按钮三态。

验收：
- 两种模式只显示对应区块；加载中按钮变「取消加载」且字段全禁用；已加载后预设行隐藏；无预设时仍可新建；展开/收起不改变列表滚动位置；最后一张卡片收起后可见。
```

### P11 · 弹窗与二级窗口

```text
先读 UI.md §2–§3；旧 View/Windows/*.xaml(.cs) 的全部文案。

任务：实现 ui/dialogs/*，全部是同一窗口内的模态 Dialog（gpui-kit Dialog 与 Root 的 overlay 机制），不再开系统小窗。

通用规则：
- 宽度：280（软件声明、检查更新）/ 320（消息、确认清除、加载器命名、手动翻译设置、更多配置、清理规则测试、结果校验测试）/ 400（任务设置）。
- 结构：标题 14 semibold + 右上 x；内容 padding 16；底部按钮右对齐、32 高、间距 8；主按钮 primary，破坏性操作用 danger，其余 outline。
- 遮罩 scrim；Esc 关闭；Enter 触发默认按钮（多行输入内除外）；打开后焦点落第一个输入框或主按钮；关闭后焦点回触发控件；同一时刻只允许一个模态。
- 标题统一中文：提示 / 错误 / 确认清除 / 软件声明 / 检查更新 / 任务设置 / 手动翻译设置 / 更多配置 / 设置名称 / 测试。

逐个实现（文案照抄旧版）：
1. 消息 Message{title, message, single_button}：正文 13px 可换行；按钮 [确认] +（双按钮时）[取消]。
2. 确认清除 ConfirmClear：正文「清除进度后不可恢复，请确认是否清除？如您确认，请勾选下方的确认框」；Checkbox「确认清除」；未勾选点确认 → 按钮上方 danger 11px「请勾选确认按钮」；勾选后确认返回 true。
3. 软件声明 Statement：五段原文（抄自 Window_Statement.xaml，与 ViewModel.ShowDeclare 同文）；按钮 [同意（倒计时显示「同意 (n)」，n 从 5 到 0，期间禁用）] [拒绝]（拒绝退出程序）。
4. 检查更新 CheckUpdate：打开即请求 GitHub latest release（UA "Tauri-fetch"，版本比较沿用旧 ParseVersion / IsNeedUpgrade，含 Beta 规则）；请求中内容区显示「检查更新中…」；结果：11 muted「有新的更新」或「当前已是最新版本」、版本号 15 semibold、1px 分隔线、更新日志 13px 可滚动（最高 240）；需要更新时 120×32 outline「去下载」（打开 release 页面）；失败显示「获取更新信息失败」。
5. 任务设置 SetTrans：顶部「请选择你的翻译模板:」+ Select（全部模板）；「请添加你额外要替换的名词:」+ help「在这里添加模板外额外要替换的词」+ 替换列表（每行：[原文 Input] → [译文 Input]，20×20 按钮 ↑ ↓ −；行高 28，最高 200 可滚动）+ 右下 20×20 ghost plus 新增一行。校验：空原文 →「存在空被替换字」，重复原文 →「存在重复的被替换字」，显示在列表下方 danger 11px。底部 [确认]：校验通过写回任务并保存 配置文件.json，关闭。
6. 手动翻译设置 SetManualParams：标签「人设」+ Textarea（约 3 行）；标签「提示词」+ Input；5 参数 + 终结符参数组（复用 P9 组件）；改动实时写回；底部 [完成] 关闭。
7. 更多配置 MoreLLamaConfigs：一行 Checkbox「Flash attention」（实时写回）；底部 [完成] 关闭。
8. 设置名称 SetCommunicatorName：正文「请输入加载器配置的名称」+ Input（自动聚焦）；空/重名 → 下方 danger 11px；底部 [确认]。
9. 清理规则测试 TestCleanTemplate：正文「请在下方输入您要测试的文本并点击[测试]按钮」+ Input + 按钮「测试」+ 结果条（24 高、圆角 4：需要清理 danger 底、无需清理 success 底，白字 12px「需要清理」/「无需清理」）；测试中显示「识别中…」遮罩。
10. 结果校验测试 TestVerificationTemplate：正文同上；两行 label 宽 72：「翻译前文本」「翻译后文本」+ Input；按钮「测试」；结果条显示校验规则返回的消息（通过时显示「校验通过」）。

验收：
- 10 个对话框从对应入口都能打开，Esc / 关闭 / 确认路径正确；宽度与按钮位置符合上表；文案与旧版一致；不出现第二个并发模态。
```

### P12 · 翻译引擎移植

```text
先读 UI.md §1.4–§1.5；旧 Translator/ 全目录、View/Models/TranslationTask.cs 的状态流转。

任务：实现 src/engine/* 与 core 状态层的真实联动，让整条翻译链路脱离 C# 运行。

要求：
1. 数据读写（core/translate_data.rs）：
   - KV（MTool json）：有序 key→value；Tpp：文件夹内多份 csv（文件名→有序 key→value?，照旧 TppTranslateData）；Srt：索引→{Time, Text}，时间轴原样保留；Txt：行数组。
   - 文件名与旧 PublicParams.GetFileName 完全一致（原始数据 / 清理后的数据 / 翻译成功 / 翻译失败 / 合并输出），合并输出文件名 = 原文件名。
   - 单测：四类格式 load → save → load 无损，并与旧版对同一数据生成的文件语义一致。
2. 规则（engine/rules.rs）：把内置 .csx 逐一翻成 Rust 并用单测钉住：
   - 对话格式：ChatML、Gemma2（messages → 编码字符串，金样对照旧脚本输出）；
   - 清理规则：默认、游戏、不清理（Vec<String> → Vec<String>）；
   - 校验规则：不校验、文本、字幕、游戏（(translated, untranslated) → (bool, msg)）。
   没有内置等价物的模板名：启动任务时报错「规则模板 [名] 暂不支持」，不静默替换。
3. 翻译流程（engine/scheduler.rs，严格按旧 TranslatorBase / KVTranslator / SrtTranslator / TppTranslator / TxtTranslator）：
   - 单任务并发：同一时刻 1 个 ActiveTask，其余排队 WaitTranslate；状态流转 Initialized→Cleaning→Translating→(WaitPause→Pause)→WaitMerge→Merging→Completed。
   - 任务内并发：按 `MaxWorkers` 建立线程池，KV/Tpp 按 100 字符分块、Txt 按 200 字符分块、Srt 逐条，作为并发任务分发；每个 worker 使用独立上下文记忆与通讯器共享连接池，完成后经 channel 回主线程串行写盘、更新进度与日志；取消时停止派发并中断等待。
   - 清理、替换词、示例提示词（模板 JSON）、上下文记忆（HistoryCount）、批量合并（FirstMult）→ 未命中/失败转逐句（FirstSingle）→ 校验 → 重试（Retry）→ 成功/失败落盘 → 合并。
   - 暂停/取消可中断 HTTP 与本地推理；每批结束保存进度并推事件；速度按「条/秒」显示，使用最近 3 秒滚动窗口（每完成一个任务按批内条目数记入，窗口内条目数除以实际启动时长，满 3 秒固定除以 3 秒；池主线程每 250ms 心跳刷新，超过 3 秒无新条目则回落到 0）。
   - 自动重翻失败（TranslateFailedAgain + Times）、全部完成后自动关机（仅 Windows）。
4. 通讯器（engine/communicator.rs）：
   - trait Communicator { fn translate(...) -> Result<String, TranslateError>; fn cancel(); }
   - OpenAI 兼容：POST server_url（自动去掉重复的 `/chat/completions` 后缀再拼接），Authorization: Bearer；请求体含 model、messages、5 个参数与 Stops；ExpendedParams 解析为 JSON 片段合并到请求体顶层；`DisableThinking` 开启时按厂商追加关闭思考字段；连接超时 5 秒、读取超时 60 秒；401/403 不重试，429 按 1.5s/3s 退避，其他失败重试 3 次并指数退避加抖动；成功取 choices[0].message.content 并 trim。
   - 本地 LLama：llama.cpp Rust 绑定放在可选 feature 后；支持 GGUF 路径、GPU 层数、上下文长度、FlashAttention、加载进度回调、取消；对话格式编码走 engine/rules。
5. UI 联动：引擎事件经 channel 回 AppState 并触发重绘；渲染线程绝不阻塞等待网络或模型。

验收：
- cargo test：格式往返、规则金样、提示词拼装（对照旧版请求体）、mock HTTP 端到端（txt/srt/kv 各一，含 1 条故意失败 → 重试 → 仍失败 → 合并确认路径）。
- 手动翻译走同一通讯器；暂停后恢复进度不丢；删除任务会中止其引擎任务。
- Rust 版产物能被旧版再次打开（文件命名与字段兼容）。

禁止：渲染线程阻塞；把 C# 脚本解释器硬塞进进程；改模板 JSON 结构。
```

### P13 · 系统集成与终验

```text
先读 UI.md §1.4–§1.5、§2.5；旧 Window_Main.xaml.cs、App.xaml.cs、Window_CheckUpdate.xaml.cs、ViewModelManager.cs。

任务：补齐桌面集成，并按清单做最后一轮「去 AI 味」与一致性验收。

要求：
1. 托盘（tray-icon）：最小化按钮改为隐藏到托盘（如需提示，文案只用「已隐藏至系统托盘图标」）；双击托盘恢复窗口；托盘右键菜单「退出」；标题栏 × 仍直接退出并清理托盘。
2. 模板目录 1 秒轮询：模板配置、模板目录、提示词/名词替换/清理规则/校验规则、对话格式、加载器预设增删后自动刷新，保留同名选中项；选中项消失回退第一项。
3. 首次启动同意声明：Config.json AgreedStatement=false 时启动后弹软件声明，拒绝退出，同意写回。
4. 检查更新：沿用 P11 的请求与版本比较逻辑。
5. Windows 发布构建（Windows 下的 WSL 环境，交叉编译 `x86_64-pc-windows-gnu`，不产出/不交付 Linux 版）：release 不弹控制台；嵌入多尺寸 Icon.ico（16/20/24/32/40/48/64/128/256，图标组 ID 1）与版本信息（FileVersion 1.0.0，随 `Cargo.toml` 版本），保留 PerMonitorV2 DPI manifest；Windows 下字体统一灰度抗锯齿；把 `target/x86_64-pc-windows-gnu/release/aitranslator.exe` 复制到 `Release/aitranslator.exe`，assets 目录随 exe 同目录分发；README 写清 WSL 构建命令、数据目录位置、与旧版差异（自定义 .csx 规则不支持）。
6. 终验清单（逐条核对并修）：
   - 截图核对 6 个视图 + 10 个对话框：400×600 不满不溢，长中文不截断，省略号只出现在文件名上。
   - 尺寸：30/50/48/24/52/4/340 与 §3 一致；100% / 125% / 150% 缩放无错位。
   - 全仓搜索：无 emoji；无「智能 / 一键 / 高效 / 全新 / 欢迎使用 / 让我们 / 之旅 / ✨」；界面文案无感叹号；无渐变 / 发光 / 毛玻璃；theme.rs 之外无颜色字面量；除布局常量外没有写死的像素间距与字号。
   - 键盘：Tab 顺序按视觉顺序，焦点环全程可见，Esc 关浮层，Enter 触发默认按钮，Ctrl+1..6 切换视图。
   - 状态：每个按钮的 disabled / loading / selected 态都实现；空状态文案与 §2.5 一致；Tooltip 只在纯图标按钮、? 帮助与规格要求处出现。
   - 数据：旧仓库复制来的 翻译数据/、模板/、加载器/、Config.json 能直接启动加载。

验收：以上全部通过，cargo clippy -- -D warnings、cargo test 通过；用 mock OpenAI 服务跑通「新建任务 → 翻译 → 暂停 → 继续 → 合并 → 已完成 → 手动翻译 → 设置应用 → 模板保存」全流程。
```