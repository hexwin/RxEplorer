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

### 将 bundle 发布到本机目录（默认 `~/tool/RxExplorer`）

在完成会生成 `src-tauri/target/release/bundle/` 的构建之后（例如 `npm run tauri:bundle:linux`），可把该目录下的产物（`appimage/`、`deb/` 等）复制到固定位置，便于备份或从统一路径启动：

```bash
cd iyeris
npm run publish:tool
# 等价: bash scripts/publish-tool-dir.sh
# 指定目录: bash scripts/publish-tool-dir.sh /path/to/dir
# 环境变量: RXEXPLORER_TOOL_DIR=/path/to/dir npm run publish:tool
# 复制前先清空目标目录内容: bash scripts/publish-tool-dir.sh --clean
```

默认目标为 **`~/tool/RxExplorer`**（不存在则创建）。仅查看计划不复制：`bash scripts/publish-tool-dir.sh -n`。

### 作为本机「工具」固定使用（Linux）

1. **从源码每次启动（不复制到系统目录）**：装好 Rust 与 Tauri 系统依赖后，在 `iyeris` 下执行 `npm start`（即 `tauri dev`），适合开发或临时使用。
2. **像已安装软件一样用（推荐）**：按上文打出 **AppImage** 后，将文件放到固定位置并赋予执行权限，例如：
   ```bash
   chmod +x /path/to/Iyeris-*.AppImage
   mkdir -p ~/.local/bin
   ln -sf /path/to/Iyeris-*.AppImage ~/.local/bin/iyeris
   ```
   确保 `~/.local/bin` 已在 `PATH` 中，之后在任意终端执行 **`iyeris`** 即可启动。也可在桌面环境为该 AppImage **「固定到收藏夹 / 创建快捷方式」**，当作日常文件管理器打开。
3. **不装 Rust、只要浏览器里试界面**：仅 `npm run dev` 可起 Vite，但完整功能依赖 Tauri，浏览器里会缺 API；日常当工具用请用 1 或 2。更细的说明见 [`ai-dev-docs/README.md`](./ai-dev-docs/README.md)。

正式发版流程（多格式包、许可证汇总、签名等）仍使用项目内 `npm run build:linux:x64` / `tauri:build` 等脚本，并需配置 `.env` 与 `TAURI_SIGNING_PRIVATE_KEY` 等环境变量，详见 `iyeris/package.json` 与 `iyeris/scripts/tauri-build.js`。
