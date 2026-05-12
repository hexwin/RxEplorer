/** Virtual locations for local root + remote hubs (SSH / SMB). */

export const LOCAL_ROOT_NAV = 'iyeris://local';
export const SSH_HUB_PATH = 'iyeris://ssh';
export const SMB_HUB_PATH = 'iyeris://smb';

const LAST_LOCAL_KEY = 'iyeris.lastLocalPath';

export function isRemoteHubPath(path: string | null | undefined): boolean {
  if (!path) return false;
  const p = path.trim();
  return p === SSH_HUB_PATH || p === SMB_HUB_PATH || p === `${SSH_HUB_PATH}/` || p === `${SMB_HUB_PATH}/`;
}

export function isRemoteListPath(path: string | null | undefined): boolean {
  if (!path) return false;
  return parseRemoteListPath(path) !== null;
}

export type RemoteListTarget = {
  rootKind: 'ssh' | 'smb';
  connectionId: string;
  remotePath: string;
};

/** Parse `iyeris://ssh/{id}/...` or `iyeris://smb/{id}/...` into connection + share/remote path. */
export function parseRemoteListPath(path: string): RemoteListTarget | null {
  if (path.startsWith('iyeris://ssh/')) {
    const rest = path.slice('iyeris://ssh/'.length);
    const slash = rest.indexOf('/');
    let connectionId: string;
    let remotePath: string;
    if (slash < 0) {
      connectionId = rest.replace(/\/$/, '');
      if (!connectionId) return null;
      remotePath = '/';
    } else {
      connectionId = rest.slice(0, slash);
      if (!connectionId) return null;
      remotePath = rest.slice(slash);
      if (!remotePath.startsWith('/')) remotePath = `/${remotePath}`;
    }
    return { rootKind: 'ssh', connectionId, remotePath };
  }
  if (path.startsWith('iyeris://smb/')) {
    const rest = path.slice('iyeris://smb/'.length);
    const slash = rest.indexOf('/');
    let connectionId: string;
    let remotePath: string;
    if (slash < 0) {
      connectionId = rest.replace(/\/$/, '');
      if (!connectionId) return null;
      remotePath = '/';
    } else {
      connectionId = rest.slice(0, slash);
      if (!connectionId) return null;
      remotePath = rest.slice(slash);
      if (!remotePath || remotePath === '') remotePath = '/';
      else if (!remotePath.startsWith('/')) remotePath = `/${remotePath}`;
    }
    return { rootKind: 'smb', connectionId, remotePath };
  }
  return null;
}

export function rememberLocalPath(path: string): void {
  if (!path || isRemoteHubPath(path) || isRemoteListPath(path) || path === LOCAL_ROOT_NAV) return;
  try {
    sessionStorage.setItem(LAST_LOCAL_KEY, path);
  } catch {
    /* ignore */
  }
}

export function getRememberedLocalPath(): string | null {
  try {
    return sessionStorage.getItem(LAST_LOCAL_KEY);
  } catch {
    return null;
  }
}

export function remotePathCacheKey(target: RemoteListTarget): string {
  return `${target.rootKind}|${target.connectionId}|${target.remotePath}`;
}

/** Parent directory of a remote path (POSIX-style, leading `/`). */
export function parentRemoteDir(remotePath: string): string {
  const trimmed = remotePath.trim().replace(/\/+/g, '/');
  const p = trimmed.replace(/\/+$/, '') || '/';
  if (p === '/') return '/';
  const i = p.lastIndexOf('/');
  if (i <= 0) return '/';
  return p.slice(0, i) || '/';
}

/**
 * Build a cache/list target from connection id and either a virtual `iyeris://…` path
 * or a plain server path.
 */
export function remoteTargetFromConnectionPath(
  rootKind: 'ssh' | 'smb',
  connectionId: string,
  path: string
): RemoteListTarget {
  const v = path.trim();
  if (v.startsWith('iyeris://')) {
    const parsed = parseRemoteListPath(v);
    if (
      parsed &&
      parsed.connectionId === connectionId &&
      parsed.rootKind === rootKind
    ) {
      return parsed;
    }
  }
  let r = v.replace(/\/+/g, '/');
  if (!r.startsWith('/')) r = `/${r}`;
  return { rootKind, connectionId, remotePath: r };
}
