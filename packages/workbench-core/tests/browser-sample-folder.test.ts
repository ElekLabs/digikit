import { expect, test } from 'vitest';
import type { ValueStore } from '../src/blob-store.ts';
import { baseName } from '../src/transfer/samples-core.ts';
import { createBrowserSampleFolder, type SampleDirectory, type SampleFile } from '../src/host/browser-sample-folder.ts';

type Permission = 'granted' | 'denied' | 'prompt';

function file(name: string, bytes: number[]): SampleFile {
  const data = Uint8Array.from(bytes);
  const blob = new Blob([data]);
  return { kind: 'file', name, getFile: async () => blob };
}

function dir(
  name: string,
  children: (SampleFile | SampleDirectory)[],
  permission: { state: Permission; asks?: number; after?: Permission } = { state: 'granted' },
): SampleDirectory {
  const by = new Map(children.map((c) => [c.name, c]));
  return {
    kind: 'directory',
    name,
    async *entries() {
      for (const [n, c] of by) yield [n, c] as [string, SampleFile | SampleDirectory];
    },
    getDirectoryHandle: async (n) => {
      const c = by.get(n);
      if (c?.kind !== 'directory') throw new Error(`no folder ${n}`);
      return c;
    },
    getFileHandle: async (n) => {
      const c = by.get(n);
      if (c?.kind !== 'file') throw new Error(`no file ${n}`);
      return c;
    },
    queryPermission: async () => permission.state,
    requestPermission: async () => {
      permission.asks = (permission.asks ?? 0) + 1;
      permission.state = permission.after ?? 'granted';
      return permission.state;
    },
  };
}

function store() {
  const m = new Map<string, SampleDirectory>();
  const handles: ValueStore<SampleDirectory> = {
    get: async (k) => m.get(k),
    put: async (k, v) => void m.set(k, v),
  };
  return { m, handles };
}

const tree = () =>
  dir('Samples', [file('kick.wav', [1, 2, 3, 4]), dir('drums', [dir('hats', [file('hat.wav', [9, 8, 7])])])]);

test('list gives kinds and sizes and walks nested folders', async () => {
  const { m, handles } = store();
  m.set('dir:a', tree());
  const fs = createBrowserSampleFolder({ handles, pickDirectory: async () => tree() });
  expect(await fs.list('dir:a', '')).toEqual([
    { name: 'kick.wav', kind: 'file', size: 4 },
    { name: 'drums', kind: 'folder', size: 0 },
  ]);
  expect(await fs.list('dir:a', 'drums/hats')).toEqual([{ name: 'hat.wav', kind: 'file', size: 3 }]);
});

test('read gives the head slice or the whole file', async () => {
  const { m, handles } = store();
  m.set('dir:a', tree());
  const fs = createBrowserSampleFolder({ handles, pickDirectory: async () => tree() });
  expect([...new Uint8Array(await fs.read('dir:a', 'kick.wav', 2))]).toEqual([1, 2]);
  expect([...new Uint8Array(await fs.read('dir:a', 'drums/hats/hat.wav', null))]).toEqual([9, 8, 7]);
});

test('a folder without permission, or an unknown root, asks the user to choose again without a prompt', async () => {
  const { m, handles } = store();
  const permission = { state: 'prompt' as Permission };
  m.set('dir:a', dir('Samples', [], permission));
  const fs = createBrowserSampleFolder({ handles, pickDirectory: async () => tree() });
  await expect(fs.list('dir:a', '')).rejects.toThrow(/Choose the folder again/);
  await expect(fs.read('dir:a', 'x.wav', null)).rejects.toThrow(/Choose the folder again/);
  await expect(fs.list('dir:none', '')).rejects.toThrow(/Choose the folder again/);
  expect((permission as { asks?: number }).asks).toBeUndefined();
});

test('choosing with a remembered folder that needs permission asks for it without the dialog', async () => {
  const { m, handles } = store();
  const permission: { state: Permission; asks?: number } = { state: 'prompt' };
  m.set('dir:a', dir('Samples', [], permission));
  let dialogs = 0;
  const fs = createBrowserSampleFolder({
    handles,
    pickDirectory: async () => (dialogs++, tree()),
  });
  expect(await fs.pickFolder({ start: 'dir:a' })).toBe('dir:a');
  expect(permission.asks).toBe(1);
  expect(dialogs).toBe(0);
});

test('choosing otherwise opens the dialog at the old folder and stores a new root', async () => {
  const { m, handles } = store();
  const old = dir('Old', [], { state: 'prompt', after: 'denied' });
  m.set('dir:a', old);
  const chosen = tree();
  const starts: (SampleDirectory | undefined)[] = [];
  const fs = createBrowserSampleFolder({
    handles,
    pickDirectory: async (o) => (starts.push(o.startIn), chosen),
  });
  const root = await fs.pickFolder({ start: 'dir:a' });
  expect(root).not.toBeNull();
  expect(root).not.toBe('dir:a');
  expect(baseName(root!)).toBe(chosen.name);
  expect(starts).toEqual([old]);
  expect(m.get(root!)).toBe(chosen);
  expect(await fs.list(root!, '')).toHaveLength(2);
});

test('cancelling the dialog gives null and stores nothing', async () => {
  const { m, handles } = store();
  const fs = createBrowserSampleFolder({
    handles,
    pickDirectory: async () => {
      throw new DOMException('cancelled', 'AbortError');
    },
  });
  expect(await fs.pickFolder({ start: null })).toBeNull();
  expect(m.size).toBe(0);
});
