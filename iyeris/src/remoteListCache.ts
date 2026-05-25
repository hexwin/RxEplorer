import type { DirectoryResponse } from './types';
import type { RemoteListTarget } from './remotePaths.js';
import {
  parentRemoteDir,
  remotePathCacheKey,
  remoteTargetFromConnectionPath,
} from './remotePaths.js';

type Entry = {
  data: DirectoryResponse;
  fetchedAt: number;
};

export type RemoteListCacheOptions = {
  ttlMs: number;
};

const DEFAULT_TTL_MS = 30_000;

/**
 * TTL cache for remote directory listings (TanStack-style naming: stale list cache).
 * Key: {@link remotePathCacheKey}
 */
export class RemoteListCache {
  private readonly entries = new Map<string, Entry>();
  private readonly inflight = new Map<string, Promise<DirectoryResponse>>();
  private readonly ttlMs: number;

  constructor(options?: Partial<RemoteListCacheOptions>) {
    this.ttlMs = options?.ttlMs ?? DEFAULT_TTL_MS;
  }

  invalidateAll(): void {
    this.entries.clear();
    this.inflight.clear();
  }

  invalidateConnection(connectionId: string): void {
    const prefix = `ssh|${connectionId}|`;
    const prefix2 = `smb|${connectionId}|`;
    for (const k of [...this.entries.keys()]) {
      if (k.startsWith(prefix) || k.startsWith(prefix2)) {
        this.entries.delete(k);
        this.inflight.delete(k);
      }
    }
  }

  invalidatePath(target: RemoteListTarget): void {
    const key = remotePathCacheKey(target);
    this.entries.delete(key);
    this.inflight.delete(key);
  }

  /** Drop cached listings for this directory and any path under it (e.g. after recursive delete). */
  invalidateSubtree(rootKind: 'ssh' | 'smb', connectionId: string, dirRemotePath: string): void {
    const dir = dirRemotePath.replace(/\/+$/, '') || '/';
    const prefix = `${rootKind}|${connectionId}|${dir}`;
    for (const k of [...this.entries.keys()]) {
      if (k === prefix || k.startsWith(`${prefix}/`)) {
        this.entries.delete(k);
      }
    }
    for (const k of [...this.inflight.keys()]) {
      if (k === prefix || k.startsWith(`${prefix}/`)) {
        this.inflight.delete(k);
      }
    }
  }

  async load(
    target: RemoteListTarget,
    fetcher: () => Promise<DirectoryResponse>
  ): Promise<DirectoryResponse> {
    const key = remotePathCacheKey(target);
    const now = Date.now();
    const hit = this.entries.get(key);
    if (hit && now - hit.fetchedAt < this.ttlMs) {
      return hit.data;
    }

    const pending = this.inflight.get(key);
    if (pending) {
      return pending;
    }

    const p = (async () => {
      try {
        const data = await fetcher();
        if (data.success) {
          this.entries.set(key, { data, fetchedAt: Date.now() });
        }
        return data;
      } finally {
        this.inflight.delete(key);
      }
    })();

    this.inflight.set(key, p);
    return p;
  }
}

export const globalRemoteListCache = new RemoteListCache();

/**
 * After a successful remote delete or upload, drop stale directory listing cache entries.
 * - Always invalidates the parent directory listing of `remotePath`.
 * - On directory delete, also invalidates that directory and any cached subtree.
 */
export function invalidateRemoteListingsAfterMutation(
  cache: RemoteListCache,
  rootKind: 'ssh' | 'smb',
  connectionId: string,
  remotePath: string,
  op: 'upload' | 'delete',
  opts?: { isDirectory?: boolean }
): void {
  const self = remoteTargetFromConnectionPath(rootKind, connectionId, remotePath);
  const parentPath = parentRemoteDir(self.remotePath);
  cache.invalidatePath({ rootKind, connectionId, remotePath: parentPath });
  if (op === 'delete' && opts?.isDirectory) {
    cache.invalidatePath(self);
    cache.invalidateSubtree(rootKind, connectionId, self.remotePath);
  }
}
