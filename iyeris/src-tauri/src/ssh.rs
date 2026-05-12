//! SSH + SFTP adapter using `ssh2` (libssh2).
//!
//! `ssh2` 0.9 `Session` is `Send` + `Sync`; we keep sessions in a process-global map guarded by `Mutex`.

use crate::directory::FileItem;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ssh2::Session;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static SSH_SESSIONS: Mutex<HashMap<String, Session>> = Mutex::new(HashMap::new());
static CONN_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshPendingHostKey {
    pub host: String,
    pub port: u16,
    pub fingerprint_sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshConnectResult {
    pub connection_id: Option<String>,
    pub pending_host_key: Option<SshPendingHostKey>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshConnectParams {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: Option<String>,
    pub private_key_pem: Option<String>,
    pub private_key_passphrase: Option<String>,
    pub accept_host_key_sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshListParams {
    pub connection_id: String,
    pub remote_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshDeleteParams {
    pub connection_id: String,
    pub remote_path: String,
    pub is_directory: bool,
    pub recursive: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshUploadParams {
    pub connection_id: String,
    pub local_path: String,
    pub remote_path: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct TrustedHostRecord {
    host: String,
    port: u16,
    fingerprint_sha256: String,
}

fn trust_store_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e: tauri::Error| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("ssh_trusted_hosts.json"))
}

fn load_trusted(path: &Path) -> Vec<TrustedHostRecord> {
    match fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn save_trusted(path: &Path, records: &[TrustedHostRecord]) -> Result<(), String> {
    let data = serde_json::to_string_pretty(records).map_err(|e| e.to_string())?;
    let tmp = crate::make_temp_path(path, "ssh_trust");
    fs::write(&tmp, data.as_bytes()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

fn host_key_sha256(sess: &Session) -> Result<String, String> {
    let (key, _t) = sess
        .host_key()
        .ok_or_else(|| "Server did not provide host key".to_string())?;
    let mut h = Sha256::new();
    h.update(key);
    Ok(format!("{:x}", h.finalize()))
}

fn find_trusted(records: &[TrustedHostRecord], host: &str, port: u16) -> Option<String> {
    records
        .iter()
        .find(|r| r.host == host && r.port == port)
        .map(|r| r.fingerprint_sha256.clone())
}

fn upsert_trusted(
    path: &Path,
    records: &mut Vec<TrustedHostRecord>,
    host: &str,
    port: u16,
    fp: &str,
) -> Result<(), String> {
    records.retain(|r| !(r.host == host && r.port == port));
    records.push(TrustedHostRecord {
        host: host.to_string(),
        port,
        fingerprint_sha256: fp.to_string(),
    });
    save_trusted(path, records)
}

fn tcp_connect(host: &str, port: u16) -> Result<TcpStream, String> {
    let addr = format!("{}:{}", host, port);
    let tcp = TcpStream::connect(&addr).map_err(|e| format!("TCP connect failed: {}", e))?;
    tcp.set_nodelay(true)
        .map_err(|e| format!("set_nodelay: {}", e))?;
    Ok(tcp)
}

fn session_handshake(tcp: TcpStream) -> Result<Session, String> {
    let mut sess = Session::new().map_err(|e| format!("SSH session: {}", e))?;
    sess.set_tcp_stream(tcp);
    sess.handshake()
        .map_err(|e| format!("SSH handshake: {}", e))?;
    Ok(sess)
}

fn session_userauth(
    sess: &Session,
    username: &str,
    password: Option<&str>,
    private_key_pem: Option<&str>,
    private_key_passphrase: Option<&str>,
) -> Result<(), String> {
    if let Some(pem) = private_key_pem {
        let passphrase = private_key_passphrase.map(|s| s.as_str());
        sess.userauth_pubkey_memory(username, None, pem, passphrase)
            .map_err(|e| format!("SSH pubkey auth: {}", e))?;
    } else if let Some(pw) = password {
        sess.userauth_password(username, pw)
            .map_err(|e| format!("SSH password auth: {}", e))?;
    } else {
        return Err("Either password or privateKeyPem is required".to_string());
    }
    if !sess.authenticated() {
        return Err("SSH authentication failed".to_string());
    }
    Ok(())
}

fn resolve_ssh_remote_path(connection_id: &str, path: &str) -> String {
    let prefix = format!("iyeris://ssh/{}", connection_id);
    if path.starts_with(&prefix) {
        let tail = &path[prefix.len()..];
        if tail.is_empty() || tail == "/" {
            "/".to_string()
        } else if tail.starts_with('/') {
            tail.to_string()
        } else {
            format!("/{}", tail)
        }
    } else {
        path.to_string()
    }
}

fn sftp_attr_to_file_item(connection_id: &str, name: &str, parent: &str, attr: &ssh2::FileStat) -> FileItem {
    let is_dir = attr
        .file_type()
        .map(|t| t.is_dir())
        .unwrap_or(false);
    let is_symlink = attr
        .file_type()
        .map(|t| t.is_symlink())
        .unwrap_or(false);
    let remote_path = if parent.ends_with('/') {
        format!("{}{}", parent, name)
    } else {
        format!("{}/{}", parent, name)
    };
    let path = format!("iyeris://ssh/{}{}", connection_id, remote_path);
    let size = attr.size.unwrap_or(0);
    // Match `directory::metadata_to_file_item`: modified/created are millis since Unix epoch.
    let mtime = (attr.mtime.unwrap_or(0) as f64) * 1000.0;
    let perm = attr.perm.unwrap_or(0o644) as u32;
    let extension = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_string();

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
        modified: mtime,
        created: mtime,
        extension,
        permissions: perm,
        readonly: perm & 0o200 == 0,
    }
}

fn delete_dir_recursive(sftp: &ssh2::Sftp, dir: &Path) -> Result<(), String> {
    let entries = sftp.readdir(dir).map_err(|e| format!("readdir: {}", e))?;
    for (child_path, stat) in entries {
        let name = child_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let is_dir = stat.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            delete_dir_recursive(sftp, &child_path)?;
            sftp.rmdir(&child_path).map_err(|e| format!("rmdir: {}", e))?;
        } else {
            sftp.unlink(&child_path).map_err(|e| format!("unlink: {}", e))?;
        }
    }
    sftp.rmdir(dir).map_err(|e| format!("rmdir: {}", e))
}

#[tauri::command]
pub async fn ssh_connect(
    app: tauri::AppHandle,
    params: SshConnectParams,
) -> Result<SshConnectResult, String> {
    let trust_path = trust_store_path(&app)?;
    tokio::task::spawn_blocking(move || {
        let host = params.host.trim();
        if host.is_empty() {
            return Err("host is required".to_string());
        }
        let mut trusted = load_trusted(&trust_path);
        let tcp = tcp_connect(host, params.port)?;
        let mut sess = session_handshake(tcp)?;
        let fp = host_key_sha256(&sess)?;

        let stored = find_trusted(&trusted, host, params.port);
        if let Some(ref s) = stored {
            if s != &fp {
                return Err(format!(
                    "Host key mismatch (possible MITM). Stored {} server {}",
                    s, fp
                ));
            }
        } else if let Some(ref accept) = params.accept_host_key_sha256 {
            if accept != &fp {
                return Err(format!(
                    "acceptHostKeySha256 does not match server key ({} vs {})",
                    accept, fp
                ));
            }
            upsert_trusted(&trust_path, &mut trusted, host, params.port, accept)?;
        } else {
            drop(sess);
            return Ok(SshConnectResult {
                connection_id: None,
                pending_host_key: Some(SshPendingHostKey {
                    host: host.to_string(),
                    port: params.port,
                    fingerprint_sha256: fp,
                }),
                error: None,
            });
        }

        session_userauth(
            &sess,
            &params.username,
            params.password.as_deref(),
            params.private_key_pem.as_deref(),
            params.private_key_passphrase.as_deref(),
        )?;

        let fp_after = host_key_sha256(&sess)?;
        if fp_after != fp {
            return Err("Host key changed during authentication".to_string());
        }

        let id = format!("ssh-{}", CONN_SEQ.fetch_add(1, Ordering::Relaxed));
        let mut map = SSH_SESSIONS.lock().map_err(|e| e.to_string())?;
        map.insert(id.clone(), sess);
        Ok(SshConnectResult {
            connection_id: Some(id),
            pending_host_key: None,
            error: None,
        })
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn ssh_list_dir(params: SshListParams) -> Result<Vec<FileItem>, String> {
    let connection_id = params.connection_id.clone();
    let remote_path = resolve_ssh_remote_path(&params.connection_id, &params.remote_path);
    tokio::task::spawn_blocking(move || {
        let mut map = SSH_SESSIONS.lock().map_err(|e| e.to_string())?;
        let sess = map
            .get_mut(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        let sftp = sess.sftp().map_err(|e| format!("SFTP: {}", e))?;
        let p = Path::new(&remote_path);
        let entries = sftp.readdir(p).map_err(|e| format!("readdir: {}", e))?;
        let parent = remote_path.trim_end_matches('/');
        let mut items = Vec::new();
        for (path, stat) in entries {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() || name == "." || name == ".." {
                continue;
            }
            items.push(sftp_attr_to_file_item(&connection_id, &name, parent, &stat));
        }
        items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(items)
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn ssh_delete_path(params: SshDeleteParams) -> Result<(), String> {
    let connection_id = params.connection_id.clone();
    let remote_path = resolve_ssh_remote_path(&params.connection_id, &params.remote_path);
    let is_directory = params.is_directory;
    let recursive = params.recursive.unwrap_or(false);
    tokio::task::spawn_blocking(move || {
        let mut map = SSH_SESSIONS.lock().map_err(|e| e.to_string())?;
        let sess = map
            .get_mut(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        let sftp = sess.sftp().map_err(|e| format!("SFTP: {}", e))?;
        let p = Path::new(&remote_path);
        if is_directory {
            if recursive {
                delete_dir_recursive(&sftp, p)?;
            } else {
                sftp.rmdir(p).map_err(|e| format!("rmdir: {}", e))?;
            }
        } else {
            sftp.unlink(p).map_err(|e| format!("unlink: {}", e))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn ssh_upload_file(params: SshUploadParams) -> Result<(), String> {
    let connection_id = params.connection_id.clone();
    let local_path = params.local_path;
    let remote_path = resolve_ssh_remote_path(&params.connection_id, &params.remote_path);
    tokio::task::spawn_blocking(move || {
        let mut map = SSH_SESSIONS.lock().map_err(|e| e.to_string())?;
        let sess = map
            .get_mut(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        let sftp = sess.sftp().map_err(|e| format!("SFTP: {}", e))?;
        let mut local =
            fs::File::open(&local_path).map_err(|e| format!("open local file: {}", e))?;
        let mut remote = sftp
            .create(Path::new(&remote_path))
            .map_err(|e| format!("sftp create: {}", e))?;
        std::io::copy(&mut local, &mut remote).map_err(|e| format!("upload copy: {}", e))?;
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}

#[tauri::command]
pub async fn ssh_disconnect(connection_id: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let mut map = SSH_SESSIONS.lock().map_err(|e| e.to_string())?;
        map.remove(&connection_id)
            .ok_or_else(|| "Unknown connectionId".to_string())?;
        Ok(())
    })
    .await
    .map_err(|e| format!("join: {}", e))?
}
