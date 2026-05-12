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
