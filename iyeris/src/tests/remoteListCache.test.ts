import { describe, expect, it, vi } from 'vitest';
import { RemoteListCache } from '../remoteListCache.js';

describe('RemoteListCache', () => {
  it('returns cached value within TTL', async () => {
    const cache = new RemoteListCache({ ttlMs: 60_000 });
    const target = { rootKind: 'ssh' as const, connectionId: 'c1', remotePath: '/a' };
    const fetcher = vi.fn().mockResolvedValue({ success: true as const, contents: [{ name: 'x' }] });
    const a = await cache.load(target, fetcher);
    const b = await cache.load(target, fetcher);
    expect(fetcher).toHaveBeenCalledTimes(1);
    expect(a).toEqual(b);
  });

  it('refetches after TTL', async () => {
    const cache = new RemoteListCache({ ttlMs: 1 });
    const target = { rootKind: 'smb' as const, connectionId: 'c2', remotePath: '/' };
    const fetcher = vi
      .fn()
      .mockResolvedValueOnce({ success: true as const, contents: [] })
      .mockResolvedValueOnce({ success: true as const, contents: [{ name: 'n' }] });
    await cache.load(target, fetcher);
    await new Promise((r) => setTimeout(r, 5));
    await cache.load(target, fetcher);
    expect(fetcher).toHaveBeenCalledTimes(2);
  });

  it('invalidatePath clears entry', async () => {
    const cache = new RemoteListCache({ ttlMs: 60_000 });
    const target = { rootKind: 'ssh' as const, connectionId: 'c3', remotePath: '/b' };
    const fetcher = vi.fn().mockResolvedValue({ success: true as const, contents: [] });
    await cache.load(target, fetcher);
    cache.invalidatePath(target);
    await cache.load(target, fetcher);
    expect(fetcher).toHaveBeenCalledTimes(2);
  });
});
