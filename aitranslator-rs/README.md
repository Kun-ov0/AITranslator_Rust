# AITranslator（Rust + GPUI 重构版）

AITranslator 的 Rust 原生桌面重写，界面使用 [gpui-kit](https://github.com/longbridge/gpui-kit)（GPUI）。目标平台为 **Windows 10/11 x64**，版本号自 v1.0.0 重新起算。界面为默认最小 480×760 的竖版单窗口工作台（可自由缩放）：32px 标题栏、56px 两字标签窄导航栏（翻译、完成、手动、模板、日志、模型、设置）、48px 视图头；各页面窄屏单列化，表单与对话框按竖版窗口布局，支持暗色 / 亮色主题切换，保持便携式数据目录。

## 构建（Windows）

环境要求：Rust stable（MSVC 工具链）与 Visual Studio C++ 生成工具。首次构建会拉取并编译 gpui-kit 及其依赖。

```powershell
# 开发构建（带控制台窗口）
cargo run

# 发布构建（windows_subsystem = "windows"，不弹控制台）
cargo build --release
# 产物：target\release\aitranslator.exe
```

`build.rs` 在目标平台为 Windows 时通过 `winresource`（调用 MinGW `windres` 或 MSVC 资源工具）嵌入 `assets/Icon.ico`（16/20/24/32/40/48/64/128/256 多尺寸，图标组 ID 1，资源管理器/任务栏/托盘共用）、PerMonitorV2 DPI manifest 与版本信息（FileVersion / ProductVersion `1.0.0`（从 `Cargo.toml` 读取）、ProductName `AITranslator`）。Windows 暗色界面统一使用 `TextRenderingMode::Grayscale` 抗锯齿，避免 125%/150% 缩放下 ClearType 产生彩边和锯齿。

### 在 WSL 中交叉构建 Windows exe

已安装 `x86_64-w64-mingw32-gcc` / `x86_64-w64-mingw32-windres`（如 `mingw-w64`）与 Rust 目标 `x86_64-pc-windows-gnu` 时，可在 WSL 里直接交叉构建。唯一额外步骤是 `gpui_renderer_d3d11` 的 release 着色器：它默认在 Windows 上调用 `fxc.exe`，Linux 宿主需通过 `GPUI_SHADERS_DIR` 提供预编译的 16 个 `.cso`。

WSL 可通过 WSLInterop 直接调用 Windows SDK 的 `fxc.exe` 生成着色器（以实际 SDK 版本路径为准）：

```bash
set -e
FXC="/mnt/c/Program Files (x86)/Windows Kits/10/bin/10.0.26100.0/x64/fxc.exe"
SRC="$HOME/.cargo/registry/src/$(ls $HOME/.cargo/registry/src | head -1)/gpui_renderer_d3d11-0.3.0/src/shaders.hlsl"
WDIR=/mnt/c/Users/Public/aitr_shaders
mkdir -p "$WDIR" /tmp/gpui_shaders
cp "$SRC" "$WDIR/shaders.hlsl"
for m in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
  for stage in vertex fragment; do
    [ "$stage" = vertex ] && prof=vs_4_1 suf=vs || prof=ps_4_1 suf=ps
    "$FXC" /nologo /T $prof /E "${m}_${stage}" /Fo "C:\Users\Public\aitr_shaders\${m}_${suf}.cso" /O3 "C:\Users\Public\aitr_shaders\shaders.hlsl"
  done
done
cp "$WDIR"/*.cso /tmp/gpui_shaders/

rustup target add x86_64-pc-windows-gnu
GPUI_SHADERS_DIR=/tmp/gpui_shaders cargo build --release --target x86_64-pc-windows-gnu
# 产物：target/x86_64-pc-windows-gnu/release/aitranslator.exe（PE32+ GUI，已嵌入图标与版本资源）
```

若 Windows SDK 不在默认路径，可先 `find /mnt/c -iname fxc.exe` 找到对应 x64 版本。产物依赖的均为 Windows 系统 DLL（KERNEL32、d3d11、dxgi、dwrite 等），无需额外运行库。

### 发布目录

应用是便携式的：**数据根目录 = exe 所在目录**，不依赖当前工作目录。

```powershell
mkdir dist
Copy-Item target\release\aitranslator.exe dist\
Copy-Item assets\模板 dist\模板 -Recurse
Copy-Item assets\加载器 dist\加载器 -Recurse
```

运行时目录：

```text
aitranslator.exe
模板/            # 模板配置与模板目录（提示词/名词替换/清理规则/校验规则）
加载器/          # 通讯器预设（TGW.json 等）与 内置加载器/对话格式/*.csx
Config.json      # 首次启动生成
翻译数据/        # 任务目录（首次新建任务时生成）
内置参数/屏蔽列表.json
```

## 开发与检查

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
```

在 Linux / macOS 上开发调试时，可用环境变量把数据根目录指到测试数据（不传则仍为可执行文件目录）：

```bash
AITRANSLATOR_DATA_DIR=/tmp/aitr-dev cargo run
```

本机未安装 Windows 交叉工具链时，可用已安装的 `x86_64-pc-windows-gnu` 目标做类型检查（不产出可执行文件）：

```bash
cargo check --target x86_64-pc-windows-gnu
cargo clippy --target x86_64-pc-windows-gnu -- -D warnings
```

Linux 上直接运行需要 X11 相关系统库（`libxcb1-dev`、`libxcb-xkb-dev`、`libxkbcommon-x11-dev`、`libx11-dev` 等）与可用的 X Server / XWayland。

## 功能范围

- 七个入口：左侧 56px 窄栏依次为翻译（未完成）、完成（已完成）、手动、模板、日志、模型（底部展开面板）、设置；栏底保留主题切换（暗色/亮色）与软件声明。
- 字体：全界面（含等宽数值与组件库主题）统一使用 MiSans；随 exe 内嵌 Regular / Medium / Semibold / Bold 四个字重，无需本机安装。
- 竖版布局：未完成任务卡文件名独占首行、操作移到下行右侧；已完成单行紧凑卡片；设置/模板/模型面板纵向字段；原文框 → 操作行 → 译文框三段。
- 十个弹窗：消息框、清空已完成确认、软件声明（首次启动倒计时同意/拒绝）、检查更新、任务设置、手动翻译设置、更多 LLama 配置、加载器配置命名、清理规则测试、结果校验测试。
- 翻译管线：KV（MTool json）/ Tpp（T++ csv 文件夹）/ Srt / Txt；批量合并翻译 → 逐句回退 → 规则校验 → 失败重试 → 落盘 → 合并输出；暂停、继续、删除任务。
- 并发翻译：设置页可配置 1–64 线程（默认 8），KV/Tpp/Txt 按批次、Srt 按条目并发请求；结果回主线程串行落盘；DeepSeek / TokenHub 自动限制 4 并发以复用 Prompt Cache；429 退避 1.5s/3s，其他失败指数退避并加抖动，401/403 不重试。
- 自动关闭大模型思考模式：模型面板开关（加载器预设字段 `DisableThinking`，默认开），按模型/服务商自动追加 `thinking.type=disabled`（GLM / MiniMax / DeepSeek V4）、`enable_thinking=false`（Qwen / Kimi）、`chat_template_kwargs.enable_thinking=false`（本地 vLLM/SGLang Qwen）；DeepSeek reasoner/R1 强制思考模型跳过。
- 自动重翻失败（次数 1–10）、全部翻译完成后自动关机（仅 Windows，本次运行生效）。
- 通讯器：OpenAI 兼容 HTTP（ExpendedParams 合并、连接 5 秒/读取 60 秒超时、重试退避）；内置加载器预设管理（新建 / 重命名 / 删除 / 保存 / 设为默认）。
- 翻译速度：按「条/秒」显示，统计最近 3 秒滚动窗口内完成的翻译条目数（批量任务按批内条目数计入）；每 250ms 刷新一次，超过 3 秒无新条目完成时回落为 0。
- 清理规则、结果校验、对话格式（ChatML / Gemma2）为 Rust 内置实现，语义对齐旧版脚本；启动后 1 秒轮询模板与加载器目录并自动刷新。
- 托盘：最小化隐藏到托盘、双击托盘恢复、右键「退出」；标题栏 × 直接退出并清理托盘。
- 检查更新：GitHub Releases `Kun-ov0/AITranslator_Rust` 最新版本比较与更新日志展示。
- 列表虚拟化：未完成 / 已完成任务列表与日志列表按视口渲染。
- 日志页支持一键「复制全部」到系统剪贴板（按 `[时间]内容` 逐行拼接，保留日志内换行）；复制后按钮短暂显示「已复制」。
- 数据兼容：可读取旧版 `Config.json`、`翻译数据/*/配置文件.json`、`模板/`、`加载器/`；写入保持 PascalCase 字段与整数枚举，2 空格缩进 UTF-8 无 BOM。

## 与旧版 WPF 的差异

1. **不含邮件通知**：SMTP 邮件通知与设置页邮件区块已完全移除。`Config.json` 不再读写 `EnableEmail`、`EmailAddress`、`EmailPassword`、`SmtpAddress`、`SmtpPort`、`SmtpUseSSL`（旧配置里的这些字段读取时忽略，保存后不再写出）。
2. **本地 LLama 推理未接入**：模型面板可填写 GGUF 路径、对话格式、GPU 层数、上下文长度等并保存到加载器预设，但当前版本不包含 llama.cpp 运行库；点击「加载」会提示尚未接入本地模型推理运行库。实际翻译请使用 OpenAI 兼容通讯器。
3. **自定义 `.csx` 规则脚本不执行**：清理规则、结果校验、对话格式只支持与旧版脚本等价的内置规则；模板引用无法识别的脚本时，启动任务会报错「规则模板 [名] 暂不支持」，不会静默替换。
4. **任务删除进系统回收站**：使用 `trash`，失败时返回错误，不静默直删。
5. **非 Windows 平台仅作开发调试**：托盘隐藏、资源管理器打开、自动关机、系统文件对话框在 Windows 上生效，其他平台走最小化 / 默认打开等回退路径。
6. **弹窗尺寸**：最小窗口 480 宽下，对话框宽度限制在 320 / 384 / 432 三档；正文超出最大高度时内部滚动，底部操作按钮固定可见。

## 源码结构

```text
src/
  main.rs           入口：窗口 480×760（最小同尺寸，可缩放）、全局快捷键、资源加载
  app.rs            应用状态、命令、后台事件泵、1 秒模板轮询
  theme.rs          设计令牌（颜色、字号、圆角、间距、常量）
  assets.rs         图标资源（gpui-kit 默认图标 + 额外图标）
  platform.rs       Windows 托盘与窗口显隐
  state.rs          各视图的控件状态
  core/             配置、数据目录、任务、模板、任务存储
  engine/           翻译执行器、OpenAI 通讯器、清理/校验/对话格式规则、落盘与文件工具
  ui/               标题栏、侧栏、主壳、通用控件、六个视图、弹窗、模型面板
assets/             Icon.ico 与随 exe 分发的 模板/、加载器/
build.rs            Windows 图标与版本资源
```