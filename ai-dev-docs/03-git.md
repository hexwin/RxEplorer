# Git 仓库管理（RxExplorer）

## 仓库结构

- **根仓库**路径：`RxExplorer/`（本目录），统一跟踪 `README.md`、`ai-dev-docs/`、`iyeris/` 全部源码与配置。
- 原先 `iyeris/` 内若存在独立 `.git`（上游克隆遗留），已移至 **`iyeris/.git-embedded-backup/`**，避免根仓库把 `iyeris` 误记为「嵌入式子仓库」（否则克隆根仓库拿不到 `iyeris` 文件内容）。
- 该备份目录已写入根 **`.gitignore`**，不会提交到远端。

### 若仍需与上游 IYERIS 仓库同步

1. 在单独目录克隆上游，用 `diff` / `patch` 或 cherry-pick 合并；或  
2. 临时将 `iyeris/.git-embedded-backup` 改回 `iyeris/.git`，在 `iyeris` 内执行 `git pull`，再迁回备份并继续在根仓库提交。

## 分支与提交约定

- 默认分支名：**`main`**（初始化后已 `git branch -m main` 时使用）。
- 提交说明使用**完整句子**，英文或中文均可；在说明中引用相关路径或 Issue。
- 大功能建议分支名：`feat/…`、`fix/…`、`chore/…`。

## 常用命令

```bash
cd /path/to/RxExplorer
git status
git add -A
git commit -m "Describe the change in a full sentence."
```

前端与单测（在 `iyeris/` 下）：

```bash
cd iyeris && npm ci && npm run typecheck && npm test
```

Rust / Tauri：

```bash
cd iyeris/src-tauri && cargo check
```

（Linux 需安装 WebKitGTK 等 Tauri 系统依赖，见项目 README。）
