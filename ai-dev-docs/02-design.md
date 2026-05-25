# IYERIS 远程文件浏览设计文档

## 架构概览

- 前端：`renderer.ts` / `rendererDirectoryLoader.ts` / `folderDir.ts`
- 前端 API 边界：`tauri-api.ts`
- 类型契约：`types.d.ts`
- 后端命令注册：`src-tauri/src/main.rs`
- 后端能力模块：`ssh.rs`、`smb.rs`、`remote_config.rs`

## 顶级导航模型

- `rootKind: local | ssh | smb`
- 三个同级顶级节点：
  - LocalRoot
  - SshRoot
  - SmbRoot
- 所有目录请求按 `rootKind + connectionId + path` 路由。
- **per-root 记住上次路径**（切换顶级根时恢复各自导航状态）。
- **快速连接**：不入配置库；关闭 Tab 或 `disconnect` 后销毁会话与内存凭据。

## SSH 适配层

- 协议：SSH2 + SFTP
- 依赖：`ssh2 + libssh2`
- 主机密钥：**TOFU**（首次连接展示指纹，确认后持久化信任表于应用数据目录）
- 会话管理：`SshSessionPool`（按 `connectionId` 复用）
- 命令映射：
  - `ssh_connect`
  - `ssh_list_dir`
  - `ssh_delete_path`
  - `ssh_upload_file`
  - `ssh_disconnect`

## Samba 适配层

- 协议：SMB2/3
- 依赖（已定）：**`pavao`**（封装 libsmbclient；评估 `vendored` 等 feature 以满足 Linux CI 与打包）；参考 [https://crates.io/crates/pavao](https://crates.io/crates/pavao)、[https://github.com/veeso/pavao](https://github.com/veeso/pavao)
- 安全基线：签名/加密 **按服务端协商**（由库/服务端共同决定）
- 命令映射：
  - `smb_connect`
  - `smb_list_dir`
  - `smb_rename_path`
  - `smb_create_dir`
  - `smb_delete_path`
  - `smb_upload_file`
  - `smb_download_file`
  - `smb_disconnect`

## 配置管理与加密

- 主密码派生密钥（Argon2id）
- 本地库加密存储（AES-256-GCM）
- 导出：明文 JSON（必须二次确认）
- 导入：默认 `merge`

## 缓存与弱网体验

- 默认方案：自研 `RemoteListCache`
- 核心语义：SWR、TTL（可选）、写后失效、请求取消、防抖
- 缓存键：`(rootKind, connectionId, remotePath)`

## 测试设计

- Unit（Vitest）：缓存、路由、路径规范化
- Rust Integration：配置库 + SSH/SMB 协议调用
- UI/E2E：顶级节点、连接、列目录、上传删除、导入导出
- CI：Linux 主线优先，逐步扩展其他平台

## 多 Agent 协作边界

- 设计 Agent：维护规划与设计文档
- 编码 Agent：实现模块与构建脚本
- 验证 Agent：测试、回归、CI 稳定性治理
