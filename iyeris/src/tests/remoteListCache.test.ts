import { describe, expect, it, vi } from 'vitest';
import { RemoteListCache, invalidateRemoteListingsAfterMutation } from '../remoteListCache.js';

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

  it('invalidatePath clears inflight key', async () => {
    const cache = new RemoteListCache({ ttlMs: 60_000 });
    const target = { rootKind: 'ssh' as const, connectionId: 'c', remotePath: '/x' };
    let resolveFn: (v: { success: false; error: string }) => void = () => {};
    const slow = () =>
      new Promise<{ success: false; error: string }>((r) => {
        resolveFn = r;
      });
    const p1 = cache.load(target, slow);
    cache.invalidatePath(target);
    resolveFn({ success: false, error: 'aborted' });
    await p1;
    const fetcher = vi.fn().mockResolvedValue({ success: true as const, contents: [{ name: 'n' }] });
    await cache.load(target, fetcher);
    expect(fetcher).toHaveBeenCalled();
  });

  it('invalidateRemoteListingsAfterMutation clears parent after upload', async () => {
    const cache = new RemoteListCache({ ttlMs: 60_000 });
    const parent = { rootKind: 'ssh' as const, connectionId: 'id', remotePath: '/pub' };
    await cache.load(parent, async () => ({ success: true as const, contents: [] }));
    invalidateRemoteListingsAfterMutation(
      cache,
      'ssh',
      'id',
      '/pub/file.txt',
      'upload'
    );
    const fetcher = vi.fn().mockResolvedValue({ success: true as const, contents: [] });
    await cache.load(parent, fetcher);
    expect(fetcher).toHaveBeenCalled();
  });

  it('invalidateRemoteListingsAfterMutation clears subtree on directory delete', async () => {
    const cache = new RemoteListCache({ ttlMs: 60_000 });
    const child = { rootKind: 'smb' as const, connectionId: 's1', remotePath: '/a/b' };
    await cache.load(child, async () => ({ success: true as const, contents: [] }));
    invalidateRemoteListingsAfterMutation(cache, 'smb', 's1', '/a', 'delete', {
      isDirectory: true,
    });
    const fetcher = vi.fn().mockResolvedValue({ success: true as const, contents: [] });
    await cache.load(child, fetcher);
    expect(fetcher).toHaveBeenCalled();
  });
});
