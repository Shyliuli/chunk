# Chunk

Chunk 是一个面向大众的 AI 自动化桌面工具，基于 Rust + egui 构建。用户可以输入任务目标并上传相关文件，自动完成任务拆解与 Codex 执行，并查看最终结果。

## 功能概览

- 规划模型与执行模型配置（支持 API 或 ChatGPT 登录）
- 拖拽/选择文件或文件夹上传
- 自动规划任务与可编辑的子任务列表
- 调用 Codex 执行并实时展示输出
- 结果判定与任务历史记录

## 前置要求

1. 安装 Node.js 和 npm：https://www.runoob.com/nodejs/nodejs-install-setup.html
2. 安装 Codex CLI：`npm i -g @openai/codex@latest`
3. 确保 `codex` 命令在 PATH 中

## 运行

```bash
cargo run --release
```
