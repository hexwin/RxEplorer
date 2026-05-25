//! Encrypted remote connection profiles (SSH / SMB) with Argon2id + AES-256-GCM.

use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

const MAGIC: &[u8; 8] = b"IYERISRC";
const FILE_VERSION: u32 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

fn vault_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e: tauri::Error| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("remote_profiles.v1.enc"))
}

fn derive_key(password: &[u8], salt: &[u8; SALT_LEN]) -> Result<[u8; KEY_LEN], String> {
    let params = Params::new(19_456, 2, 1, Some(KEY_LEN)).map_err(|e| e.to_string())?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; KEY_LEN];
    argon2
        .hash_password_into(password, salt, &mut key)
        .map_err(|e| format!("Argon2: {}", e))?;
    Ok(key)
}

// Wire format: magic | version_le_u32 | salt[16] | nonce[12] | ciphertext

fn write_encrypted_vault(path: &Path, salt: &[u8; SALT_LEN], key: &[u8; KEY_LEN], json: &[u8]) -> Result<(), String> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, json)
        .map_err(|e| format!("encrypt: {}", e))?;
    let mut buf = Vec::with_capacity(8 + 4 + SALT_LEN + NONCE_LEN + ciphertext.len());
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&FILE_VERSION.to_le_bytes());
    buf.extend_from_slice(salt);
    buf.extend_from_slice(nonce.as_slice());
    buf.extend_from_slice(&ciphertext);
    let tmp = crate::make_temp_path(path, "remote_vault");
    fs::write(&tmp, &buf).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

fn read_encrypted_vault(path: &Path, password: &str) -> Result<(Vec<u8>, [u8; SALT_LEN]), String> {
    let buf = fs::read(path).map_err(|e| e.to_string())?;
    if buf.len() < 8 + 4 + SALT_LEN + NONCE_LEN + 1 {
        return Err("Vault file too short or corrupt".to_string());
    }
    if &buf[0..8] != MAGIC {
        return Err("Invalid vault file magic".to_string());
    }
    let ver = u32::from_le_bytes(buf[8..12].try_into().unwrap());
    if ver != FILE_VERSION {
        return Err(format!("Unsupported vault version {}", ver));
    }
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&buf[12..12 + SALT_LEN]);
    let nonce = Nonce::from_slice(&buf[12 + SALT_LEN..12 + SALT_LEN + NONCE_LEN]);
    let ct = &buf[12 + SALT_LEN + NONCE_LEN..];
    let key = derive_key(password.as_bytes(), &salt)?;
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key));
    let plain = cipher
        .decrypt(nonce, ct)
        .map_err(|_| "Decrypt failed (wrong password or corrupt file)".to_string())?;
    Ok((plain, salt))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshProfileStored {
    pub id: String,
    pub alias: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: Option<String>,
    pub private_key_pem: Option<String>,
    pub private_key_passphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmbProfileStored {
    pub id: String,
    pub alias: String,
    pub server: String,
    pub share: String,
    pub username: String,
    pub password: String,
    pub domain: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultData {
    #[serde(default)]
    ssh_profiles: Vec<SshProfileStored>,
    #[serde(default)]
    smb_profiles: Vec<SmbProfileStored>,
}

impl Default for VaultData {
    fn default() -> Self {
        Self {
            ssh_profiles: Vec::new(),
            smb_profiles: Vec::new(),
        }
    }
}

pub struct UnlockedVault {
    pub salt: [u8; SALT_LEN],
    pub key: [u8; KEY_LEN],
    pub data: VaultData,
}

impl Drop for UnlockedVault {
    fn drop(&mut self) {
        self.key.iter_mut().for_each(|b| *b = 0);
    }
}

pub struct RemoteConfigState {
    pub inner: Mutex<Option<UnlockedVault>>,
}

impl Default for RemoteConfigState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }
}

fn gen_salt() -> [u8; SALT_LEN] {
    use rand::RngCore;
    let mut s = [0u8; SALT_LEN];
    rand::thread_rng().fill_bytes(&mut s);
    s
}

fn save_unlocked(path: &Path, vault: &UnlockedVault) -> Result<(), String> {
    let json = serde_json::to_vec(&vault.data).map_err(|e| e.to_string())?;
    write_encrypted_vault(path, &vault.salt, &vault.key, &json)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteConfigStatus {
    pub initialized: bool,
    pub unlocked: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileListItem {
    pub id: String,
    pub kind: String,
    pub alias: String,
    pub subtitle: String,
}

#[tauri::command]
pub fn remote_config_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
) -> Result<RemoteConfigStatus, String> {
    let path = vault_path(&app)?;
    let initialized = path.exists();
    let unlocked = state
        .inner
        .lock()
        .map_err(|e| e.to_string())?
        .is_some();
    Ok(RemoteConfigStatus {
        initialized,
        unlocked,
    })
}

#[tauri::command]
pub fn remote_config_initialize(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
    master_password: String,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    if path.exists() {
        return Err("Vault already exists".to_string());
    }
    if master_password.len() < 8 {
        return Err("Master password must be at least 8 characters".to_string());
    }
    let salt = gen_salt();
    let key = derive_key(master_password.as_bytes(), &salt)?;
    let data = VaultData::default();
    let vault = UnlockedVault { salt, key, data };
    save_unlocked(&path, &vault)?;
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    *g = Some(vault);
    Ok(())
}

#[tauri::command]
pub fn remote_config_unlock(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
    master_password: String,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    if !path.exists() {
        return Err("Vault not initialized".to_string());
    }
    let (plain, salt) = read_encrypted_vault(&path, &master_password)?;
    let data: VaultData = serde_json::from_slice(&plain).map_err(|e| e.to_string())?;
    let key = derive_key(master_password.as_bytes(), &salt)?;
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    *g = Some(UnlockedVault { salt, key, data });
    Ok(())
}

#[tauri::command]
pub fn remote_config_lock(state: tauri::State<'_, RemoteConfigState>) -> Result<(), String> {
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    *g = None;
    Ok(())
}

#[tauri::command]
pub fn remote_config_change_master_password(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
    old_password: String,
    new_password: String,
) -> Result<(), String> {
    if new_password.len() < 8 {
        return Err("New master password must be at least 8 characters".to_string());
    }
    let path = vault_path(&app)?;
    // Verify current master password against on-disk vault.
    let _ = read_encrypted_vault(&path, &old_password)?;
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    let vault = g
        .as_mut()
        .ok_or_else(|| "Vault is locked".to_string())?;
    let new_salt = gen_salt();
    let new_key = derive_key(new_password.as_bytes(), &new_salt)?;
    vault.salt = new_salt;
    vault.key = new_key;
    save_unlocked(&path, vault)?;
    Ok(())
}

#[tauri::command]
pub fn remote_config_list_profiles(
    state: tauri::State<'_, RemoteConfigState>,
) -> Result<Vec<ProfileListItem>, String> {
    let g = state.inner.lock().map_err(|e| e.to_string())?;
    let v = g.as_ref().ok_or_else(|| "Vault is locked".to_string())?;
    let mut out = Vec::new();
    for p in &v.data.ssh_profiles {
        out.push(ProfileListItem {
            id: p.id.clone(),
            kind: "ssh".into(),
            alias: p.alias.clone(),
            subtitle: format!("{}:{}", p.host, p.port),
        });
    }
    for p in &v.data.smb_profiles {
        out.push(ProfileListItem {
            id: p.id.clone(),
            kind: "smb".into(),
            alias: p.alias.clone(),
            subtitle: format!("{}/{}", p.server, p.share),
        });
    }
    Ok(out)
}

#[tauri::command]
pub fn remote_config_get_profile(
    state: tauri::State<'_, RemoteConfigState>,
    id: String,
    kind: String,
) -> Result<serde_json::Value, String> {
    let g = state.inner.lock().map_err(|e| e.to_string())?;
    let v = g.as_ref().ok_or_else(|| "Vault is locked".to_string())?;
    match kind.as_str() {
        "ssh" => {
            let p = v
                .data
                .ssh_profiles
                .iter()
                .find(|x| x.id == id)
                .ok_or_else(|| "SSH profile not found".to_string())?;
            serde_json::to_value(p).map_err(|e| e.to_string())
        }
        "smb" => {
            let p = v
                .data
                .smb_profiles
                .iter()
                .find(|x| x.id == id)
                .ok_or_else(|| "SMB profile not found".to_string())?;
            serde_json::to_value(p).map_err(|e| e.to_string())
        }
        _ => Err("kind must be ssh or smb".into()),
    }
}

#[tauri::command]
pub fn remote_config_upsert_ssh_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
    profile: SshProfileStored,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    let v = g.as_mut().ok_or_else(|| "Vault is locked".to_string())?;
    if let Some(i) = v.data.ssh_profiles.iter().position(|x| x.id == profile.id) {
        v.data.ssh_profiles[i] = profile;
    } else {
        v.data.ssh_profiles.push(profile);
    }
    save_unlocked(&path, v)?;
    Ok(())
}

#[tauri::command]
pub fn remote_config_upsert_smb_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
    profile: SmbProfileStored,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    let v = g.as_mut().ok_or_else(|| "Vault is locked".to_string())?;
    if let Some(i) = v.data.smb_profiles.iter().position(|x| x.id == profile.id) {
        v.data.smb_profiles[i] = profile;
    } else {
        v.data.smb_profiles.push(profile);
    }
    save_unlocked(&path, v)?;
    Ok(())
}

#[tauri::command]
pub fn remote_config_delete_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
    id: String,
    kind: String,
) -> Result<(), String> {
    let path = vault_path(&app)?;
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    let v = g.as_mut().ok_or_else(|| "Vault is locked".to_string())?;
    match kind.as_str() {
        "ssh" => v.data.ssh_profiles.retain(|x| x.id != id),
        "smb" => v.data.smb_profiles.retain(|x| x.id != id),
        _ => return Err("kind must be ssh or smb".into()),
    }
    save_unlocked(&path, v)?;
    Ok(())
}

#[tauri::command]
pub fn remote_config_export_plain(
    state: tauri::State<'_, RemoteConfigState>,
    target_path: String,
    confirm_ack: bool,
) -> Result<(), String> {
    if !confirm_ack {
        return Err("Export refused: confirmAck must be true".into());
    }
    let g = state.inner.lock().map_err(|e| e.to_string())?;
    let v = g.as_ref().ok_or_else(|| "Vault is locked".to_string())?;
    let json = serde_json::to_string_pretty(&v.data).map_err(|e| e.to_string())?;
    let path = PathBuf::from(&target_path);
    let tmp = crate::make_temp_path(&path, "remote_export");
    fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn remote_config_import_plain(
    app: tauri::AppHandle,
    state: tauri::State<'_, RemoteConfigState>,
    source_path: String,
) -> Result<(), String> {
    let disk_path = vault_path(&app)?;
    let raw = fs::read_to_string(&source_path).map_err(|e| e.to_string())?;
    let incoming: VaultData = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let mut g = state.inner.lock().map_err(|e| e.to_string())?;
    let v = g.as_mut().ok_or_else(|| "Vault is locked".to_string())?;

    for p in incoming.ssh_profiles {
        if let Some(i) = v.data.ssh_profiles.iter().position(|x| x.id == p.id) {
            v.data.ssh_profiles[i] = p;
        } else {
            v.data.ssh_profiles.push(p);
        }
    }
    for p in incoming.smb_profiles {
        if let Some(i) = v.data.smb_profiles.iter().position(|x| x.id == p.id) {
            v.data.smb_profiles[i] = p;
        } else {
            v.data.smb_profiles.push(p);
        }
    }
    save_unlocked(&disk_path, v)?;
    Ok(())
}
