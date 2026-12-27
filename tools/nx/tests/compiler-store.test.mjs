// What the compiler store decides (tools/patchkit/compiler-store.mjs), over temp folders and a fake build.
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { carries, CompilerStore, ensureCompiler, KEY_FILE, sourceBuildNeeded } from '../../patchkit/compiler-store.mjs';

let root, dist, store, builds;
beforeEach(() => {
  root = fs.mkdtempSync(path.join(os.tmpdir(), 'compiler-store-'));
  dist = path.join(root, 'dist');
  store = new CompilerStore(path.join(root, 'store'));
  builds = 0;
});
afterEach(() => fs.rmSync(root, { recursive: true, force: true }));

/** Packs a small toolchain into `dist`, as gcc_wasm_pack.sh does. */
function pack(key) {
  builds++;
  fs.rmSync(dist, { recursive: true, force: true });
  fs.mkdirSync(path.join(dist, 'include'), { recursive: true });
  const hash = createHash('sha256');
  for (const tool of ['cc1', 'as', 'ld', 'nm', 'objcopy']) {
    fs.writeFileSync(path.join(dist, `${tool}.wasm`), tool);
    hash.update(tool);
  }
  fs.writeFileSync(path.join(dist, 'libgcc-cf54418.a'), '');
  fs.writeFileSync(path.join(dist, 'toolchain.json'), JSON.stringify({ sha256: hash.digest('hex') }));
  return key;
}
const ensure = (key) => ensureCompiler({ key, dist, store, build: () => pack(key) });

describe('ensureCompiler', () => {
  it('builds once, then reuses the folder or restores from the store', () => {
    expect(sourceBuildNeeded({ key: 'a', dist, store })).toBe(true);
    expect(ensure('a')).toBe('built');
    expect(ensure('a')).toBe('current');
    fs.rmSync(dist, { recursive: true });
    expect(sourceBuildNeeded({ key: 'a', dist, store })).toBe(false);
    expect(ensure('a')).toBe('restored');
    expect(carries(dist, 'a')).toBe(true);
    expect(builds).toBe(1);
    expect(sourceBuildNeeded({ key: 'b', dist, store })).toBe(true);
  });

  it('takes a half-copied folder for none and keeps it out of the store', () => {
    ensure('a');
    fs.writeFileSync(path.join(dist, 'cc1.wasm'), 'c');
    expect(carries(dist, 'a')).toBe(false);
    expect(ensure('a')).toBe('restored');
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
});
