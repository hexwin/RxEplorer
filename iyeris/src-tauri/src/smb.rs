//! SMB2/3 via **pavao** (libsmbclient). All operations are serialized behind `SMB_LIBRARY_LOCK`
//! because the underlying library shares a global context.

use crate::directory::FileItem;
use pavao::{SmbClient, SmbCredentials, SmbDirentType, SmbMode, SmbOpenOptions, SmbOptions};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

static SMB_LIBRARY_LOCK: Mutex<()> = Mutex::new(());
static SMB_CLIENTS: Mutex<HashMap<String, SmbClient>> = Mutex::new(HashMap::new());
static CONN_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbConnectParams {
    pub server: String,
    #[serde(default = "default_smb_port")]
    pub port: u16,
    pub share: String,
    pub username: String,
    pub password: String,
    pub workgroup: Option<String>,
}

fn default_smb_port() -> u16 {
    445
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbConnectResult {
    pub connection_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbListParams {
    pub connection_id: String,
    pub remote_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbRenameParams {
    pub connection_id: String,
    pub from_path: String,
    pub to_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbCreateDirParams {
    pub connection_id: String,
    pub remote_path: String,
    #[serde(default = "default_dir_mode")]
    pub mode: u32,
}

fn default_dir_mode() -> u32 {
    0o755
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbDeleteParams {
    pub connection_id: String,
    pub remote_path: String,
    pub is_directory: bool,
    pub recursive: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbTransferParams {
    pub connection_id: String,
    pub local_path: String,
    pub remote_path: String,
}

fn normalize_share(share: &str) -> String {
    let s = share.trim();
    if s.is_empty() {
        return "/".to_string();
    }
    if s.starts_with('/') {
        s.to_string()
    } else {
        format!("/{}", s)
    }
}

fn resolve_smb_remote_path(connection_id: &str, path: &str) -> String {
    let prefix = format!("iyeris://smb/{}", connection_id);
    if path.starts_with(&prefix) {
        let tail = &path[prefix.len()..];
        if tail.is_empty() || tail == "/" {
            "/".to_string()
        } else if tail.starts_with('/') {
            normalize_share(tail)
        } else {
            normalize_share(&format!("/{}", tail))
        }
    } else {
        normalize_share(path)
    }
}

fn smb_server_url(host: &str, port: u16) -> String {
    let h = host.trim();
    if port == 445 {
        format!("smb://{}", h)
    } else {
        format!("smb://{}:{}", h, port)
    }
}

fn system_time_to_ms(st: std::time::SystemTime) -> f64 {
    st.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

fn join_remote_child(parent: &str, name: &str) -> String {
    let p = parent.trim_end_matches('/');
    if p.is_empty() || p == "/" {
        format!("/{}", name)
    } else {
        format!("{}/{}", p, name)
    }
}

fn virtual_item_path(connection_id: &str, share_rel: &str) -> String {
    format!("iyeris://smb/{}{}", connection_id, share_rel)
}

fn dirent_to_file_item(
    connection_id: &str,
    parent_remote: &str,
    name: &str,
    is_dir: bool,
    is_symlink: bool,
    size: u64,
    modified_ms: f64,
) -> FileItem {
    let rel = join_remote_child(parent_remote, name);
    let path = virtual_item_path(connection_id, &rel);
    let extension = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_string();
    let perm = if is_dir { 0o755 } else { 0o644 };
    FileItem {
        name: name.to_string(),
        path,
        is_directory: is_dir,
        is_symlink,
        is_broken_symlink: false,
        is_app_bundle: false,
        is_shortcut: false,
        is_desktop_entry: false,
        symlink_target: None,
        is_hidden: name.starts_with('.'),
        size,
        modified: modified_ms,
        created: modified_ms,
        extension,
        permissions: perm,
        readonly: false,
    }
}

fn delete_dir_recursive(client: &SmbClient, dir: &str) -> Result<(), String> {
    let entries = client
        .list_dir(dir)
        .map_err(|e| format!("SMB list_dir: {}", e))?;
    for ent in entries {
        let n = ent.name();
        if n.is_empty() || n == "." || n == ".." {
            continue;
        }
        let child = join_remote_child(dir, n);
        match ent.get_type() {
            SmbDirentType::Dir => {
                delete_dir_recursive(client, &child)?;
                client
                    .rmdir(&child)
                    .map_err(|e| format!("SMB rmdir: {}", e))?;
            }
            SmbDirentType::File | SmbDirentType::Link => {
                client
                    .unlink(&child)
                    .map_err(|e| format!("SMB unlink: {}", e))?;
            }
            _ => {}
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn smb_connect(params: SmbConnectParams) -> Result<SmbConnectResult, String> {
    let params = params;
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;

        let host = params.server.trim();
        if host.is_empty() {
            return Err("server is required".into());
        }

        let share = normalize_share(&params.share);
        let server_url = smb_server_url(host, params.port);
        let wg = params
            .workgroup
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("WORKGROUP");

        let client = SmbClient::new(
            SmbCredentials::default()
                .server(&server_url)
                .share(&share)
                .username(params.username.trim())
                .password(&params.password)
                .workgroup(wg),
            SmbOptions::default().one_share_per_server(true),
        )
        .map_err(|e| format!("SMB connect: {}", e))?;

        let id = format!("smb-{}", CONN_SEQ.fetch_add(1, Ordering::Relaxed));
        let mut map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        map.insert(id.clone(), client);
        Ok(SmbConnectResult { connection_id: id })
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn smb_list_dir(params: SmbListParams) -> Result<Vec<FileItem>, String> {
    let connection_id = params.connection_id;
    let remote_path = resolve_smb_remote_path(&connection_id, &params.remote_path);
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
        let map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        let client = map
            .get(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;

        let entries = client
            .list_dir(&remote_path)
            .map_err(|e| format!("SMB list_dir: {}", e))?;

        let mut items = Vec::new();
        for ent in entries {
            let name = ent.name().to_string();
            if name.is_empty() || name == "." || name == ".." {
                continue;
            }
            let child_path = join_remote_child(&remote_path, &name);
            let (is_dir, is_symlink, size, modified_ms) = match ent.get_type() {
                SmbDirentType::Dir => (true, false, 0u64, 0f64),
                SmbDirentType::Link => {
                    if let Ok(st) = client.stat(&child_path) {
                        (
                            st.mode.is_dir(),
                            true,
                            st.size,
                            system_time_to_ms(st.modified),
                        )
                    } else {
                        (false, true, 0, 0.0)
                    }
                }
                SmbDirentType::File => {
                    if let Ok(st) = client.stat(&child_path) {
                        (
                            false,
                            false,
                            st.size,
                            system_time_to_ms(st.modified),
                        )
                    } else {
                        (false, false, 0, 0.0)
                    }
                }
                _ => continue,
            };
            items.push(dirent_to_file_item(
                &connection_id,
                &remote_path,
                &name,
                is_dir,
                is_symlink,
                size,
                modified_ms,
            ));
        }
        items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(items)
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn smb_rename_path(params: SmbRenameParams) -> Result<(), String> {
    let connection_id = params.connection_id;
    let from_path = resolve_smb_remote_path(&connection_id, &params.from_path);
    let to_path = resolve_smb_remote_path(&connection_id, &params.to_path);
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
        let map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        let client = map
            .get(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        client
            .rename(&from_path, &to_path)
            .map_err(|e| format!("SMB rename: {}", e))?;
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn smb_create_dir(params: SmbCreateDirParams) -> Result<(), String> {
    let connection_id = params.connection_id;
    let remote_path = resolve_smb_remote_path(&connection_id, &params.remote_path);
    let mode_bits = params.mode;
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
        let map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        let client = map
            .get(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        let mode = SmbMode::from(mode_bits as libc::mode_t);
        client
            .mkdir(&remote_path, mode)
            .map_err(|e| format!("SMB mkdir: {}", e))?;
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn smb_delete_path(params: SmbDeleteParams) -> Result<(), String> {
    let connection_id = params.connection_id;
    let remote_path = resolve_smb_remote_path(&connection_id, &params.remote_path);
    let is_directory = params.is_directory;
    let recursive = params.recursive.unwrap_or(false);
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
        let map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        let client = map
            .get(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        if is_directory {
            if recursive {
                delete_dir_recursive(client, &remote_path)?;
            }
            client
                .rmdir(&remote_path)
                .map_err(|e| format!("SMB rmdir: {}", e))?;
        } else {
            client
                .unlink(&remote_path)
                .map_err(|e| format!("SMB unlink: {}", e))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn smb_upload_file(params: SmbTransferParams) -> Result<(), String> {
    let connection_id = params.connection_id;
    let local_path = params.local_path;
    let remote_path = resolve_smb_remote_path(&connection_id, &params.remote_path);
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
        let map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        let client = map
            .get(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        let mut local = fs::File::open(&local_path).map_err(|e| format!("open local: {}", e))?;
        let mut remote = client
            .open_with(
                &remote_path,
                SmbOpenOptions::default().create(true).write(true).truncate(true),
            )
            .map_err(|e| format!("SMB open write: {}", e))?;
        std::io::copy(&mut local, &mut remote).map_err(|e| format!("upload copy: {}", e))?;
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn smb_download_file(params: SmbTransferParams) -> Result<(), String> {
    let connection_id = params.connection_id;
    let local_path = params.local_path;
    let remote_path = resolve_smb_remote_path(&connection_id, &params.remote_path);
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
        let map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        let client = map
            .get(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        let mut remote = client
            .open_with(&remote_path, SmbOpenOptions::default().read(true))
            .map_err(|e| format!("SMB open read: {}", e))?;
        let mut local = fs::File::create(&local_path).map_err(|e| format!("create local: {}", e))?;
        std::io::copy(&mut remote, &mut local).map_err(|e| format!("download copy: {}", e))?;
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn smb_disconnect(connection_id: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let _lib = SMB_LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
        let mut map = SMB_CLIENTS.lock().map_err(|e| e.to_string())?;
        map.remove(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}
