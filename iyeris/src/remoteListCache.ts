import type { DirectoryResponse } from './types';
import type { RemoteListTarget } from './remotePaths.js';
import { remotePathCacheKey } from './remotePaths.js';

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
  }

  invalidateConnection(connectionId: string): void {
    const prefix = `ssh|${connectionId}|`;
    const prefix2 = `smb|${connectionId}|`;
    for (const k of this.entries.keys()) {
      if (k.startsWith(prefix) || k.startsWith(prefix2)) {
        this.entries.delete(k);
      }
    }
  }

  invalidatePath(target: RemoteListTarget): void {
    this.entries.delete(remotePathCacheKey(target));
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
