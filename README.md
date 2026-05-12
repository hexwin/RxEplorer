# RxExplorer

本仓库在根目录包含 **IYERIS 上游克隆**（[`iyeris/`](./iyeris)），用于在此基础上扩展 SSH / SMB 远程文件能力。

## 文档

- [`ai-dev-docs/`](./ai-dev-docs)：规划与设计、AI 协作约定
- [Git 仓库说明](./ai-dev-docs/03-git.md)：根仓库结构、`iyeris` 与上游同步注意

## 开发与构建

```bash
cd iyeris
npm ci
npm run typecheck
npm test
npm run build
```

Rust / Tauri 后端（需已安装 [Rust](https://rustup.rs/)，工具链见 `iyeris/rust-toolchain.toml`）：

```bash
cd iyeris/src-tauri
cargo check
```

本 CI 环境若未安装 `cargo`，仅运行前端 `typecheck` / `test` / `build` 亦可验证 TS 侧改动。

## 打包为可运行程序（Tauri）

在 **Debian / Ubuntu** 上需先安装 WebKitGTK、GTK、Samba 客户端构建依赖等（与 [Tauri Linux 前置依赖](https://v2.tauri.app/start/prerequisites/) 一致）。本仓库在 `iyeris` 内提供一键安装脚本（需 `sudo`）：

```bash
cd iyeris
npm run setup:deb
```

然后使用 **不强制更新签名密钥** 的本地打包命令，生成 **AppImage**（默认 `x86_64-unknown-linux-gnu`）：

```bash
cd iyeris
npm ci
npm run tauri:bundle:linux
```

或使用 **大包脚本**（`npm ci` → 类型检查 → 单测 → Vite 构建 → 可选 Tauri AppImage）：

```bash
cd iyeris
npm run big-bundle:linux          # 需已安装 Tauri 系统依赖 + cargo
npm run big-bundle:linux:verify   # 仅跑到 Vite，不链 Tauri（用于无 GUI 依赖环境验证脚本）
# 等价: bash scripts/big-bundle-linux.sh [--skip-tauri]
```

成功后常见产物路径：

- `iyeris/src-tauri/target/release/bundle/appimage/` 下的 `.AppImage` 文件（可直接 `chmod +x` 后运行）。

正式发版流程（多格式包、许可证汇总、签名等）仍使用项目内 `npm run build:linux:x64` / `tauri:build` 等脚本，并需配置 `.env` 与 `TAURI_SIGNING_PRIVATE_KEY` 等环境变量，详见 `iyeris/package.json` 与 `iyeris/scripts/tauri-build.js`。
