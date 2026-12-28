# AITranslator

本地 / OpenAI 兼容接口的大语言模型批量翻译工具，支持 MTool 导出的 JSON（KV）、Translator++ 导出的 CSV 文件夹（Tpp）、SRT 字幕和 TXT 文本。

当前版本为 Rust + [gpui-kit](https://github.com/longbridge/gpui-kit)（GPUI）重构的 Windows 桌面应用，目标平台为 Windows 10/11 x64。

## 仓库结构

- `aitranslator-rs/`：Rust + GPUI 源码、资源与详细构建/运行说明
- `UI.md`：重构规格与验收清单
- `Release/`：本地构建的 Windows 便携发布目录（已忽略，不纳入 Git）

## 构建

支持 Windows 原生构建，也支持在 Windows 下的 WSL 中交叉构建 Windows exe。完整步骤、资源说明和功能范围见 [aitranslator-rs/README.md](aitranslator-rs/README.md)。

## License

本项目基于 [GPL-3.0 License](LICENSE) 发布。
