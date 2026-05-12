import { escapeHtml } from './shared.js';
import { LOCAL_ROOT_NAV, SSH_HUB_PATH, SMB_HUB_PATH } from './remotePaths.js';
import type { SshConnectParams } from './types';

export type RemoteHubDeps = {
  navigateTo: (path: string) => void | Promise<void>;
  getHomeDirectory: () => Promise<string>;
  showToast: (message: string, title: string, type: 'success' | 'error' | 'info' | 'warning') => void;
};

let depsRef: RemoteHubDeps | null = null;

export function initRemoteHub(deps: RemoteHubDeps): void {
  depsRef = deps;
  const list = document.getElementById('remote-roots-list');
  if (!list) return;
  list.replaceChildren();

  const mk = (label: string, emoji: string, path: string, title: string) => {
    const el = document.createElement('div');
    el.className = 'nav-item';
    el.title = title;
    el.innerHTML = `
      <span class="nav-icon">${emoji}</span>
      <span class="nav-label">${escapeHtml(label)}</span>
    `;
    el.addEventListener('click', () => void deps.navigateTo(path));
    el.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        void deps.navigateTo(path);
      }
    });
    el.tabIndex = 0;
    el.setAttribute('role', 'button');
    return el;
  };

  list.appendChild(mk('This PC', '🖥️', LOCAL_ROOT_NAV, 'Local disks and folders'));
  list.appendChild(mk('SSH', '🔐', SSH_HUB_PATH, 'SSH / SFTP connections'));
  list.appendChild(mk('Network (SMB)', '🌐', SMB_HUB_PATH, 'Windows shares (SMB)'));
}

const hubKind = { current: null as null | 'ssh' | 'smb' };

export function getActiveRemoteHubKind(): 'ssh' | 'smb' | null {
  return hubKind.current;
}

export function showRemoteHub(kind: 'ssh' | 'smb'): void {
  hubKind.current = kind;
  const hub = document.getElementById('remote-hub-view');
  const home = document.getElementById('home-view');
  const grid = document.getElementById('file-grid');
  const col = document.getElementById('column-view');
  const title = document.getElementById('remote-hub-title');
  const desc = document.getElementById('remote-hub-desc');
  const form = document.getElementById('remote-hub-form');
  const err = document.getElementById('remote-hub-error');
  if (!hub || !form || !depsRef) return;
  if (home) home.style.display = 'none';
  if (grid) grid.style.display = 'none';
  if (col) col.style.display = 'none';
  hub.style.display = 'flex';
  if (title) title.textContent = kind === 'ssh' ? 'SSH' : 'Network (SMB)';
  if (desc) {
    desc.textContent =
      kind === 'ssh'
        ? 'Connect over SSH (SFTP). First connect may require confirming the host key fingerprint.'
        : 'Connect to an SMB share (server, share name, credentials).';
  }
  if (err) {
    err.style.display = 'none';
    err.textContent = '';
  }

  form.replaceChildren();
  if (kind === 'ssh') {
    form.innerHTML = `
      <label class="remote-field">Host<input type="text" id="rh-ssh-host" autocomplete="off" /></label>
      <label class="remote-field">Port<input type="number" id="rh-ssh-port" value="22" /></label>
      <label class="remote-field">Username<input type="text" id="rh-ssh-user" autocomplete="username" /></label>
      <label class="remote-field">Password<input type="password" id="rh-ssh-pass" autocomplete="current-password" /></label>
      <label class="remote-field">Accept host key SHA256 (after first attempt)<input type="text" id="rh-ssh-accept" autocomplete="off" placeholder="optional" /></label>
      <button type="button" class="modal-button primary" id="rh-ssh-go">Connect</button>
    `;
    document.getElementById('rh-ssh-go')?.addEventListener('click', () => void submitSshHub());
  } else {
    form.innerHTML = `
      <label class="remote-field">Server / host<input type="text" id="rh-smb-host" autocomplete="off" /></label>
      <label class="remote-field">Port<input type="number" id="rh-smb-port" value="445" /></label>
      <label class="remote-field">Share<input type="text" id="rh-smb-share" autocomplete="off" placeholder="e.g. share or /share" /></label>
      <label class="remote-field">Username<input type="text" id="rh-smb-user" autocomplete="username" /></label>
      <label class="remote-field">Password<input type="password" id="rh-smb-pass" autocomplete="current-password" /></label>
      <label class="remote-field">Workgroup<input type="text" id="rh-smb-wg" value="WORKGROUP" /></label>
      <button type="button" class="modal-button primary" id="rh-smb-go">Connect</button>
    `;
    document.getElementById('rh-smb-go')?.addEventListener('click', () => void submitSmbHub());
  }
}

export function hideRemoteHub(): void {
  hubKind.current = null;
  const hub = document.getElementById('remote-hub-view');
  if (hub) hub.style.display = 'none';
}

async function submitSshHub(): Promise<void> {
  const err = document.getElementById('remote-hub-error');
  const showErr = (m: string) => {
    if (err) {
      err.textContent = m;
      err.style.display = 'block';
    }
  };
  if (!depsRef) return;
  const host = (document.getElementById('rh-ssh-host') as HTMLInputElement | null)?.value?.trim();
  const port = Number((document.getElementById('rh-ssh-port') as HTMLInputElement | null)?.value) || 22;
  const username = (document.getElementById('rh-ssh-user') as HTMLInputElement | null)?.value?.trim();
  const password = (document.getElementById('rh-ssh-pass') as HTMLInputElement | null)?.value;
  const accept = (document.getElementById('rh-ssh-accept') as HTMLInputElement | null)?.value?.trim();
  if (!host || !username) {
    showErr('Host and username are required.');
    return;
  }
  const params: SshConnectParams = {
    host,
    port,
    username,
    password: password || undefined,
    acceptHostKeySha256: accept || undefined,
  };
  try {
    const res = await window.tauriAPI.sshConnect(params);
    if (!res.success) {
      showErr(res.error || 'Connection failed');
      return;
    }
    const r = res.result;
    if (r.pendingHostKey) {
      showErr(
        `Host key fingerprint (SHA256): ${r.pendingHostKey.fingerprintSha256}. Paste it into "Accept host key" and connect again.`
      );
      depsRef.showToast('Copy the fingerprint into Accept host key field', 'SSH host key', 'info');
      return;
    }
    if (r.error) {
      showErr(r.error);
      return;
    }
    if (!r.connectionId) {
      showErr('No connection id returned');
      return;
    }
    const target = `iyeris://ssh/${r.connectionId}/`;
    depsRef.showToast('Connected', 'SSH', 'success');
    hideRemoteHub();
    await depsRef.navigateTo(target);
  } catch (e) {
    showErr(String(e));
  }
}

async function submitSmbHub(): Promise<void> {
  const err = document.getElementById('remote-hub-error');
  const showErr = (m: string) => {
    if (err) {
      err.textContent = m;
      err.style.display = 'block';
    }
  };
  if (!depsRef) return;
  const server = (document.getElementById('rh-smb-host') as HTMLInputElement | null)?.value?.trim();
  const port = Number((document.getElementById('rh-smb-port') as HTMLInputElement | null)?.value) || 445;
  const share = (document.getElementById('rh-smb-share') as HTMLInputElement | null)?.value?.trim();
  const username = (document.getElementById('rh-smb-user') as HTMLInputElement | null)?.value?.trim();
  const password = (document.getElementById('rh-smb-pass') as HTMLInputElement | null)?.value ?? '';
  const workgroup =
    (document.getElementById('rh-smb-wg') as HTMLInputElement | null)?.value?.trim() || 'WORKGROUP';
  if (!server || !share || !username) {
    showErr('Server, share, and username are required.');
    return;
  }
  try {
    const res = await window.tauriAPI.smbConnect({
      server,
      port,
      share,
      username,
      password,
      workgroup,
    });
    if (!res.success) {
      showErr(res.error || 'Connection failed');
      return;
    }
    const id = res.result.connectionId;
    const target = `iyeris://smb/${id}/`;
    depsRef.showToast('Connected', 'SMB', 'success');
    hideRemoteHub();
    await depsRef.navigateTo(target);
  } catch (e) {
    showErr(String(e));
  }
}