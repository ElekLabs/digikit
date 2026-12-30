// What the compiler store decides (tools/patchkit/compiler-store.mjs), over temp folders and a fake build.
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fetchPrebuilt, publishRelease } from '../../patchkit/compiler-release.mjs';
import {
  carries,
  CompilerStore,
  CONTENTS_FILE,
  ensureCompiler,
  KEY_FILE,
  sourceBuildNeeded,
  usable,
} from '../../patchkit/compiler-store.mjs';

let root, dist, store, builds;
beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'compiler-store-'));
  dist = path.join(root, 'dist');
  store = new CompilerStore(path.join(root, 'store'));
  builds = 0;
});
afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

/** Packs a small toolchain into `folder`, as gcc_wasm_pack.sh does. */
function packInto(folder) {
  fs.mkdirSync(path.join(folder, 'include'), { recursive: true });
  const hash = createHash('sha256');
  for (const tool of ['cc1', 'as', 'ld', 'nm', 'objcopy']) {
    fs.writeFileSync(path.join(folder, `${tool}.wasm`), tool);
    hash.update(tool);
  }
  fs.writeFileSync(path.join(folder, 'libgcc-cf54418.a'), '');
  fs.writeFileSync(path.join(folder, 'toolchain.json'), JSON.stringify({ sha256: hash.digest('hex') }));
}

function pack(key) {
  builds++;
  fs.rmSync(dist, { recursive: true, force: true });
  packInto(dist);
  return key;
}

const ARCHIVE = Buffer.from('the archive');
const PIN = {
  recipeKey: 'a',
  url: 'https://host/a.tar.gz',
  sha256: createHash('sha256').update(ARCHIVE).digest('hex'),
};
/** The download of `pin` for key `a`; the archive unpacks to a toolchain of key `packed`. */
const prebuilt = ({ pin = PIN, download = async () => ARCHIVE, packed = 'a' } = {}) =>
  fetchPrebuilt({
    key: 'a',
    pin,
    store,
    download,
    unpack: (_archive, folder) => {
      packInto(folder);
      fs.writeFileSync(path.join(folder, KEY_FILE), `${packed}\n`);
    },
    log: () => {},
  });
const ensure = (key, from = async () => false, lock = () => true) =>
  ensureCompiler({ key, dist, store, prebuilt: from, build: () => pack(key), lock });
const entry = (key) => path.join(root, 'store', key);

describe('ensureCompiler', () => {
  it('builds once, then reuses the folder or restores from the store', async () => {
    expect(sourceBuildNeeded({ key: 'a', dist, store })).toBe(true);
    expect(await ensure('a')).toBe('built');
    expect(await ensure('a')).toBe('current');
    fs.rmSync(dist, { recursive: true });
    expect(sourceBuildNeeded({ key: 'a', dist, store })).toBe(false);
    expect(await ensure('a')).toBe('restored');
    expect(carries(dist, 'a')).toBe(true);
    expect(builds).toBe(1);
    expect(sourceBuildNeeded({ key: 'b', dist, store })).toBe(true);
  });

  it('takes a half-copied folder for none and keeps it out of the store', async () => {
    await ensure('a');
    fs.writeFileSync(path.join(dist, 'cc1.wasm'), 'c');
    expect(carries(dist, 'a')).toBe(false);
    expect(await ensure('a')).toBe('restored');
  });

  it('downloads the pinned toolchain before it would build from source', async () => {
    expect(await ensure('a', prebuilt)).toBe('downloaded');
    expect(carries(dist, 'a')).toBe(true);
    fs.rmSync(dist, { recursive: true });
    expect(await ensure('a', () => expect.fail('the store has it'))).toBe('restored');
    expect(builds).toBe(0);
  });

  it('publishes an entry once, and no part of a copy that fails', () => {
    pack('a');
    fs.writeFileSync(path.join(dist, KEY_FILE), 'a\n');
    expect(() => store.publish('a', path.join(root, 'absent'))).toThrow();
    expect(store.has('a')).toBe(false);
    store.publish('a', dist);
    store.publish('a', dist);
    expect(fs.readdirSync(path.join(root, 'store'))).toEqual(['a']);
  });

  it('discards a damaged entry, takes the next source and lets it be published again', async () => {
    await ensure('a');
    fs.rmSync(dist, { recursive: true });
    fs.writeFileSync(path.join(entry('a'), 'cc1.wasm'), 'damaged');
    expect(sourceBuildNeeded({ key: 'a', dist, store })).toBe(true);
    expect(fs.existsSync(entry('a'))).toBe(false);
    expect(await ensure('a')).toBe('built');
    fs.writeFileSync(path.join(entry('a'), 'include', 'stddef.h'), 'damaged');
    store.publish('a', dist);
    expect(carries(entry('a'), 'a')).toBe(true);
  });

  it('covers libgcc and the headers, and records them for a toolchain that has no record', async () => {
    await ensure('a');
    fs.writeFileSync(path.join(dist, 'libgcc-cf54418.a'), 'damaged');
    expect(carries(dist, 'a')).toBe(false);
    // packed before the record: it passes, and gets one at its next use
    fs.rmSync(path.join(entry('a'), CONTENTS_FILE));
    fs.rmSync(dist, { recursive: true });
    expect(await ensure('a')).toBe('restored');
    for (const folder of [dist, entry('a')]) expect(fs.existsSync(path.join(folder, CONTENTS_FILE))).toBe(true);
  });

  it('keeps the old compiler when a restore fails', () => {
    pack('old');
    expect(() => store.restore('a', dist)).toThrow();
    expect(usable(dist)).toBe(true);
    expect(fs.readdirSync(root)).toEqual(['dist']);
  });

  it('builds from source only while it holds the lock, and takes what was built meanwhile', async () => {
    await expect(ensure('a', undefined, () => false)).rejects.toThrow('another build');
    expect(builds).toBe(0);
    const meanwhile = () => {
      pack('a');
      fs.writeFileSync(path.join(dist, KEY_FILE), 'a\n');
      store.publish('a', dist);
      fs.rmSync(dist, { recursive: true });
      return true;
    };
    expect(await ensure('a', undefined, meanwhile)).toBe('restored');
    expect(builds).toBe(1);
  });
});

describe('fetchPrebuilt', () => {
  it('leaves the store as it was without a matching pin or offline', async () => {
    expect(await prebuilt({ pin: {} })).toBe(false);
    expect(await prebuilt({ pin: { ...PIN, recipeKey: 'b' } })).toBe(false);
    expect(await prebuilt({ download: async () => Promise.reject(new Error('offline')) })).toBe(false);
    expect(store.has('a')).toBe(false);
  });

  it('refuses a wrong hash and an archive of another recipe', async () => {
    await expect(prebuilt({ download: async () => Buffer.from('other') })).rejects.toThrow('refused');
    await expect(prebuilt({ packed: 'b' })).rejects.toThrow('refused');
    expect(store.has('a')).toBe(false);
  });
});

describe('publishRelease', () => {
  const run = (found) => {
    const done = [];
    const releases = {
      find: () => found,
      remove: (id) => done.push(`remove ${id}`),
      createDraft: () => done.push('draft'),
      publish: () => done.push('publish'),
      read: () => 'sum  name\n',
      url: () => 'url',
    };
    publishRelease({ key: 'a', releases, assets: () => [] });
    return done;
  };

  it('publishes a key once, and starts again after a publish that stopped', () => {
    expect(run([])).toEqual(['draft', 'publish']);
    expect(run([{ id: '7', draft: true }])).toEqual(['remove 7', 'draft', 'publish']);
    expect(run([{ id: '7', draft: false }])).toEqual([]);
  });
});
