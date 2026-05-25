import { describe, expect, it } from 'vitest';
import {
  LOCAL_ROOT_NAV,
  SSH_HUB_PATH,
  SMB_HUB_PATH,
  isRemoteHubPath,
  isRemoteListPath,
  parseRemoteListPath,
  remotePathCacheKey,
  parentRemoteDir,
  remoteTargetFromConnectionPath,
} from '../remotePaths.js';

describe('remotePaths', () => {
  it('detects hub paths', () => {
    expect(isRemoteHubPath(SSH_HUB_PATH)).toBe(true);
    expect(isRemoteHubPath(`${SSH_HUB_PATH}/`)).toBe(true);
    expect(isRemoteHubPath(SMB_HUB_PATH)).toBe(true);
    expect(isRemoteHubPath(LOCAL_ROOT_NAV)).toBe(false);
  });

  it('parses ssh list paths', () => {
    expect(parseRemoteListPath('iyeris://ssh/ssh-1/home')).toEqual({
      rootKind: 'ssh',
      connectionId: 'ssh-1',
      remotePath: '/home',
    });
    expect(parseRemoteListPath('iyeris://ssh/ssh-1')).toEqual({
      rootKind: 'ssh',
      connectionId: 'ssh-1',
      remotePath: '/',
    });
    expect(parseRemoteListPath('iyeris://ssh')).toBe(null);
  });

  it('parses smb list paths', () => {
    expect(parseRemoteListPath('iyeris://smb/smb-2/docs')).toEqual({
      rootKind: 'smb',
      connectionId: 'smb-2',
      remotePath: '/docs',
    });
  });

  it('isRemoteListPath matches parse', () => {
    expect(isRemoteListPath('iyeris://ssh/x/y')).toBe(true);
    expect(isRemoteListPath('/tmp')).toBe(false);
  });

  it('remotePathCacheKey', () => {
    expect(
      remotePathCacheKey({ rootKind: 'smb', connectionId: 'a', remotePath: '/b' })
    ).toBe('smb|a|/b');
  });

  it('parentRemoteDir', () => {
    expect(parentRemoteDir('/a/b/c')).toBe('/a/b');
    expect(parentRemoteDir('/a')).toBe('/');
    expect(parentRemoteDir('/')).toBe('/');
    expect(parentRemoteDir('//a//b//')).toBe('/a');
  });

  it('remoteTargetFromConnectionPath', () => {
    expect(
      remoteTargetFromConnectionPath('ssh', 'x', 'iyeris://ssh/x/home/u')
    ).toEqual({ rootKind: 'ssh', connectionId: 'x', remotePath: '/home/u' });
    expect(remoteTargetFromConnectionPath('smb', 'y', '/docs')).toEqual({
      rootKind: 'smb',
      connectionId: 'y',
      remotePath: '/docs',
    });
    expect(remoteTargetFromConnectionPath('smb', 'y', 'relative')).toEqual({
      rootKind: 'smb',
      connectionId: 'y',
      remotePath: '/relative',
    });
  });
});
