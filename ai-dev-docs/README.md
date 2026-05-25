# AI 开发规范目录

本目录用于沉淀与 AI 协作开发直接相关的文档，确保多 Agent 并行时信息一致、可追踪、可交接。

## 目录结构

| 文件 | 内容 |
|------|------|
| [`01-planning.md`](./01-planning.md) | 规划（范围、里程碑、待确认点、验收标准） |
| [`02-design.md`](./02-design.md) | 设计（架构、模块边界、接口映射、测试策略） |
| [`03-git.md`](./03-git.md) | 仓库结构、与上游同步、分支与提交约定 |

## 使用规范

- 所有关键决策先更新文档，再开始实现。
- 待确认事项应保持最小集合（优先 3-5 项）。
- 每次变更文档后，在提交说明中引用变更文件路径。
- 多 Agent 协作时，以本目录文档作为交接的单一事实来源。

## 与现有计划文件关系

- 历史与完整计划保留在 `.cursor/plans/`。
- 本目录面向项目仓库协作，沉淀可长期维护的规划与设计版本。

## 快速启动程序（IYERIS）

应用源码在仓库根下的 [`iyeris/`](../iyeris)。**Node ≥ 22、npm ≥ 10**（见 `iyeris/package.json` 的 `engines`）。

在 **`iyeris`** 目录执行：

```bash
cd iyeris
npm ci
```

### 方式 A：仅前端（Vite，浏览器调试）

不依赖 Rust / WebKitGTK，适合改 UI、纯前端逻辑或 CI 冒烟：

```bash
npm run dev
```

终端会打印本地 URL（例如 **`http://localhost:5173/`**，以 Vite 输出为准）。**注意**：完整逻辑依赖 Tauri 注入；仅用浏览器打开时，部分入口会在加载阶段调用 `getCurrentWebviewWindow()` 等 API 而报错，**属预期**。要正常启动图形界面请用下方 **方式 B**（`npm start` / `tauri:dev`）。

### 方式 B：桌面应用（Tauri 开发模式）

需要已安装 [Rust](https://rustup.rs/)（工具链见 `iyeris/rust-toolchain.toml`）及 [Tauri Linux 前置依赖](https://v2.tauri.app/start/prerequisites/)（WebKitGTK、GTK 等）。Debian/Ubuntu 可在 `iyeris` 下执行：

```bash
npm run setup:deb   # 需 sudo
npm start           # 等价: npm run tauri:dev -- -- --
# 或直接: npm run tauri:dev
```

首次编译会较慢；成功后弹出桌面窗口。

### 方式 C：使用已打包产物

构建与产物路径见仓库根 [`README.md`](../README.md)（`tauri:bundle:linux`、`big-bundle:linux` 等）。

## 与根 README 的关系

- **日常开发 / 启动 / 打包命令汇总**：[`../README.md`](../README.md)
- **本目录**：协作流程、规划设计与 Git 约定；启动时若遇环境问题，优先对照根 README 的系统依赖与脚本说明。
